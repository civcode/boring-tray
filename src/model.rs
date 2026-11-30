//! Conservative parser for the redirected, uncolored boring v0.18.2 list table.
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    Closed,
    Open,
    Reconnecting,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tunnel {
    pub name: String,
    pub status: Status,
    pub group: Option<String>,
}

/// Upstream v0.18.2 requires an ASCII alphanumeric first character and
/// forbids ASCII spaces and glob operators. Windows filepath.Match treats
/// backslash literally, not as an escape. Reject control characters too:
/// the line-oriented CLI and Win32 menu cannot represent them safely.
pub fn safe_name(name: &str) -> bool {
    name.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && !name.chars().any(|c| c.is_control() || matches!(c, ' ' | '*' | '?' | '['))
}

/// Win32 interprets '&' as a menu accelerator. Keep presentation separate
/// from the original, exact name passed to the backend.
pub fn menu_label(label: &str) -> String {
    label.replace('&', "&&")
}

/// -a is implemented upstream as a wildcard that skips names containing
/// the Windows path separator. Use literal patterns for bulk actions too.
pub fn bulk_targets(rows: &[Tunnel], open: bool) -> Vec<&str> {
    rows.iter()
        .filter(|row| (row.status == Status::Closed) == open)
        .map(|row| row.name.as_str())
        .collect()
}

fn uptime(s: &str) -> bool {
    // Upstream emits days/hours, hours/minutes, or minutes/seconds.
    for (a, b) in [('d', 'h'), ('h', 'm'), ('m', 's')] {
        if let Some((first, rest)) = s.split_once(a) {
            if let Some(second) = rest.strip_suffix(b) {
                if first.len() >= 2 && first.bytes().all(|c| c.is_ascii_digit())
                    && second.len() == 2 && second.bytes().all(|c| c.is_ascii_digit()) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn parse_list(raw: &str) -> Result<Vec<Tunnel>, String> {
    let bad = || "Unrecognized or unsafe boring list output; controls disabled.".to_string();
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    let mut header = false;
    let mut group = None;
    let mut section_rows = 0;
    for line in raw.lines() {
        if line.chars().any(|c| c.is_control()) {
            return Err(bad());
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(g) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if !safe_name(g) {
                return Err("Unsupported group name in boring list output.".into());
            }
            if (header && section_rows == 0) || (!header && group.is_some()) {
                return Err(bad());
            }
            group = Some(g.to_owned());
            header = false;
            section_rows = 0;
            continue;
        }
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        if fields == ["Status", "Name", "Local", "Remote", "Via"] {
            if header {
                return Err(bad());
            }
            header = true;
            continue;
        }
        if !header || fields.len() != 6
            || !matches!(fields[3], "->" | "<-")
            || !seen.insert(fields[1].to_owned()) || result.len() >= 200 {
            return Err(bad());
        }
        if !safe_name(fields[1]) {
            return Err("Unsupported tunnel name: start with an ASCII letter or digit; spaces, control characters and glob characters (* ? [) are not supported.".into());
        }
        let status = match fields[0] {
            "closed" => Status::Closed,
            "reconn" => Status::Reconnecting,
            value if uptime(value) => Status::Open,
            _ => return Err(bad()),
        };
        result.push(Tunnel {
            name: fields[1].to_owned(),
            status,
            group: group.clone(),
        });
        section_rows += 1;
    }
    if (header && section_rows == 0) || (!header && group.is_some()) {
        return Err(bad());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_groups_status_and_crlf() {
        let input = "[default]\r\nStatus  Name  Local    Remote  Via  \r\nclosed  dev   9000  ->  localhost:9000  server  \r\n\r\n[prod]\r\nStatus  Name  Local    Remote  Via\r\n00m01s  db  5432  ->  localhost:5432  server\r\nreconn  web  8000  <-  localhost:8000  server\r\n";
        let rows = parse_list(input).unwrap();
        assert_eq!(rows[0].status, Status::Closed);
        assert_eq!(rows[1].status, Status::Open);
        assert_eq!(rows[1].group.as_deref(), Some("prod"));
        assert_eq!(rows[2].status, Status::Reconnecting);
    }

    #[test]
    fn socks_and_long_uptime() {
        let rows = parse_list("Status  Name  Local    Remote  Via\n123d01h  proxy  1080  ->  [SOCKS]  host\n01h02m  reverse  [SOCKS]  <-  1080  host\n").unwrap();
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn empty_is_valid() {
        assert!(parse_list("").unwrap().is_empty());
    }

    #[test]
    fn fails_closed() {
        for input in [
            "unknown output",
            "Status Name Local Remote Via\nclosed * 1 -> 2 host",
            "Status Name Local Remote Via\nclosed -a 1 -> 2 host",
            "Status Name Local Remote Via\nclosed good 1 -> 2 host\nclosed good 1 -> 2 host",
            "Status Name Local Remote Via\nmaybe good 1 -> 2 host",
            "Status Name Local Remote Via\nclosed good 1 -> 2 host with spaces",
            "Status Name Local Remote Via\nclosed good 1 -> 2 host\n[prod]",
            "Status Name Local Remote Via\nclosed good 1 -> 2 host\t",
        ] {
            assert!(parse_list(input).is_err(), "{input}");
        }
    }

    #[test]
    fn actual_windows_fixture_when_supplied() {
        let Some(exe) = std::env::var_os("BORING_TRAY_LIST_EXE") else { return; };
        let output = std::process::Command::new(exe).arg("list").output()
            .expect("run actual Windows backend list");
        assert!(output.status.success(), "backend list failed");
        let raw = String::from_utf8(output.stdout).expect("UTF-8 CLI output");
        let rows = parse_list(&raw).expect("parse real CLI fixture");
        assert_eq!(rows.len(), 7);
        assert!(rows.iter().all(|row| row.status == Status::Closed));
        for (name, group) in [
            ("example.local:8081", "default"),
            ("prod", "work"),
            ("proxy", "work"),
            ("dev/数据库", "team&ops"),
            (r"dev\backup", "team&ops"),
            ("dev&QA@v2+50%]", "team&ops"),
            ("dev\"quoted'!", "team&ops"),
        ] {
            assert!(rows.iter().any(|row| row.name == name && row.group.as_deref() == Some(group)), "missing {name}");
        }
    }

    #[test]
    fn host_port_name_regression() {
        let rows = parse_list("Status  Name  Local    Remote  Via\nclosed  oberon.local:8081  8081  ->  localhost:8081  oberon.local\n").unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "oberon.local:8081");
        assert_eq!(rows[0].status, Status::Closed);
    }

    #[test]
    fn upstream_literal_names() {
        for name in [
            "dev", "Prod-1", "database.local", "a_b", "example.local:8081",
            "dev/数据库", r"dev\backup", r"dev\", "dev&QA@v2+50%]", "dev\"quoted'!",
            "x=$test;|<>^~#{}", "a-äöü", "a🚀",
        ] {
            assert!(safe_name(name), "{name}");
            let raw = format!("Status Name Local Remote Via\nclosed {name} 8081 -> localhost:8081 example.local\n");
            assert_eq!(parse_list(&raw).unwrap()[0].name, name);
        }
        assert!(safe_name(&"a".repeat(1024)));
        for name in ["", "-a", "foo*", "foo?", "foo[", "a b", "a\n", "a\t", "a\0", "é"] {
            assert!(!safe_name(name), "{name:?}");
        }
    }

    #[test]
    fn menu_escapes_ampersands_without_changing_original() {
        let name = "dev&QA && test";
        assert_eq!(menu_label(name), "dev&&QA &&&& test");
        assert_eq!(menu_label("dev/数据库"), "dev/数据库");
    }

    #[test]
    fn bulk_targets_include_literal_backslashes_and_correct_states() {
        let rows = [
            Tunnel { name: r"dev\backup".into(), status: Status::Closed, group: None },
            Tunnel { name: "dev&QA".into(), status: Status::Open, group: None },
            Tunnel { name: "dev/数据库".into(), status: Status::Reconnecting, group: None },
        ];
        assert_eq!(bulk_targets(&rows, true), vec![r"dev\backup"]);
        assert_eq!(bulk_targets(&rows, false), vec!["dev&QA", "dev/数据库"]);
    }
}
