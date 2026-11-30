//! Windows subprocess adapter. No shell, no SSH implementation.
use crate::model::{bulk_targets, parse_list, safe_name, Tunnel};
use std::io::Read;
use std::os::windows::{io::AsRawHandle, process::CommandExt};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_BROKEN_PIPE, HANDLE};
use windows_sys::Win32::System::Pipes::PeekNamedPipe;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

const EXPECTED_VERSION: &str = "boring 0.18.2";
const MAX_OUTPUT: usize = 128 * 1024;
const SOCKET: &str = "boring-tray-1aaf343.sock";
const LOG: &str = "boring-tray-1aaf343.log";

#[derive(Clone, Debug)]
pub enum Request {
    Refresh,
    Open(String),
    Close(String),
    OpenAll,
    CloseAll,
}

pub struct ResultSnapshot {
    pub tunnels: Result<Vec<Tunnel>, String>,
    pub action_error: Option<String>,
}

fn executable() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|_| "Cannot locate Boring Tray.")?;
    Ok(exe.with_file_name("boring.exe"))
}

pub fn log_path() -> PathBuf {
    std::env::temp_dir().join(LOG)
}

pub fn config_path() -> Result<PathBuf, String> {
    let home = || std::env::var_os("USERPROFILE").map(PathBuf::from)
        .ok_or_else(|| "USERPROFILE is not set.".to_string());
    if let Some(path) = std::env::var_os("BORING_CONFIG").filter(|p| !p.is_empty()) {
        let path = PathBuf::from(path);
        if path == PathBuf::from("~") {
            return home();
        }
        if let Ok(rest) = path.strip_prefix("~") {
            return Ok(home()?.join(rest));
        }
        return Ok(path);
    }
    Ok(home()?.join(".boring.toml"))
}

fn run_cli(args: &[&str], timeout: Duration) -> Result<String, String> {
    let exe = executable()?;
    let socket = std::env::temp_dir().join(SOCKET);
    // Windows AF_UNIX address limit; do not silently fall back to a shared daemon.
    if socket.to_str().map_or(true, |s| s.len() > 100) {
        return Err("Private backend socket path is too long or not Unicode.".into());
    }
    let mut child = Command::new(exe)
        .args(args)
        .env("BORING_SOCK", socket)
        .env("BORING_LOG_FILE", log_path())
        .env_remove("BORING_FORCE_INTERACTIVE")
        .env_remove("DEBUG")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Cannot start adjacent boring.exe: {e}"))?;
    let mut pipe = child.stdout.take().expect("piped stdout");
    let handle = pipe.as_raw_handle() as HANDLE;
    let start = Instant::now();
    let mut output = Vec::new();
    let mut buf = [0_u8; 4096];
    let result = (|| {
        loop {
            if start.elapsed() >= timeout {
                return Err("Backend command timed out; state may have changed.".to_string());
            }
            // Check process exit before checking the pipe: otherwise a child could
            // write its final bytes and exit between an empty peek and try_wait.
            let status = child.try_wait().map_err(|_| "Cannot query backend process.")?;
            let mut available = 0_u32;
            // SAFETY: pipe owns a valid anonymous-pipe handle for the duration of this loop.
            let ok = unsafe {
                PeekNamedPipe(handle, std::ptr::null_mut(), 0, std::ptr::null_mut(),
                    &mut available, std::ptr::null_mut())
            };
            if ok == 0 && unsafe { GetLastError() } != ERROR_BROKEN_PIPE {
                return Err("Cannot read backend output.".into());
            }
            if ok != 0 && available > 0 {
                let n = (available as usize).min(buf.len());
                let read = pipe.read(&mut buf[..n]).map_err(|_| "Cannot read backend output.")?;
                if output.len() + read > MAX_OUTPUT {
                    return Err("Backend output exceeded 128 KiB.".into());
                }
                output.extend_from_slice(&buf[..read]);
                continue;
            }
            if let Some(status) = status {
                if !status.success() {
                    return Err(format!("Backend command failed ({status}). See daemon log."));
                }
                return String::from_utf8(output).map_err(|_| "Backend output is not UTF-8.".into());
            }
            thread::sleep(Duration::from_millis(25));
        }
    })();
    if result.is_err() {
        // Only the CLI child we own, never its independently detached daemon.
        if child.kill().is_ok() {
            let _ = child.wait();
        } else {
            let _ = child.try_wait();
        }
    }
    result
}

fn verify_version() -> Result<(), String> {
    if run_cli(&["version"], Duration::from_secs(5))?.trim() == EXPECTED_VERSION {
        Ok(())
    } else {
        Err("Expected boring 0.18.2 next to boring-tray.exe.".into())
    }
}

fn list() -> Result<Vec<Tunnel>, String> {
    parse_list(&run_cli(&["list"], Duration::from_secs(15))?)
}

fn change(request: &Request) -> Result<(), String> {
    let args = match request {
        Request::Refresh => return Ok(()),
        Request::Open(name) if safe_name(name) => ["open", name.as_str()],
        Request::Close(name) if safe_name(name) => ["close", name.as_str()],
        Request::OpenAll | Request::CloseAll => {
            let open = matches!(request, Request::OpenAll);
            let rows = list()?;
            let names = bulk_targets(&rows, open);
            if names.is_empty() {
                return Ok(());
            }
            // All names were validated by the parser; use exact patterns.
            let mut args = vec![if open { "open" } else { "close" }];
            args.extend(names);
            return run_cli(&args, Duration::from_secs(35)).map(|_| ());
        }
        _ => return Err("Unsafe tunnel name; refused.".into()),
    };
    run_cli(&args, Duration::from_secs(35)).map(|_| ())
}

pub fn execute(request: Request) -> ResultSnapshot {
    if let Err(error) = verify_version() {
        return ResultSnapshot { tunnels: Err(error), action_error: None };
    }
    let action_error = change(&request).err();
    // Refresh even after an uncertain command outcome. Never retry mutations.
    ResultSnapshot { tunnels: list(), action_error }
}
