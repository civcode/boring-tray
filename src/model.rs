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

pub fn safe_name(name: &str) -> bool {
    name.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && name.len() <= 128
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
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
            if !safe_name(g) || (header && section_rows == 0) || (!header && group.is_some()) {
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
            return Err("Unsupported tunnel name. Use ASCII letters, digits, dot, colon, underscore or hyphen, starting with a letter or digit (max 128 bytes).".into());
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
        let Some(path) = std::env::var_os("BORING_TRAY_LIST_FIXTURE") else { return; };
        let raw = std::fs::read_to_string(path).expect("read real CLI fixture");
        let rows = parse_list(&raw).expect("parse real CLI fixture");
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|row| row.status == Status::Closed));
        assert!(rows.iter().any(|row| row.name == "oberon.local:8081" && row.group.as_deref() == Some("default")));
        assert!(rows.iter().any(|row| row.name == "prod" && row.group.as_deref() == Some("work")));
        assert!(rows.iter().any(|row| row.name == "proxy" && row.group.as_deref() == Some("work")));
    }

    #[test]
    fn host_port_name_regression() {
        let rows = parse_list("Status  Name  Local    Remote  Via\nclosed  oberon.local:8081  8081  ->  localhost:8081  oberon.local\n").unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "oberon.local:8081");
        assert_eq!(rows[0].status, Status::Closed);
    }

    #[test]
    fn literal_name_allowlist() {
        for name in ["dev", "Prod-1", "database.local", "a_b", "oberon.local:8081"] {
            assert!(safe_name(name));
        }
        for name in ["", "-a", "foo*", "foo?", "foo[", "foo\\bar", "a b", "a\n", "é"] {
            assert!(!safe_name(name));
        }
    }
}
