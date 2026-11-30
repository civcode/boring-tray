//! Native Win32 tray prototype. UI owns all HWND/HMENU state; one worker owns CLI work.
use crate::backend::{self, Request, ResultSnapshot};
use crate::icon::Icon;
use crate::model::{menu_label, Status, Tunnel};
use std::cell::{Cell, RefCell};
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TRAY: u32 = WM_APP + 1;
const TICK: usize = 1;
const FIRST_TUNNEL: usize = 100;
const REFRESH: usize = 1;
const OPEN_ALL: usize = 2;
const CLOSE_ALL: usize = 3;
const EDIT: usize = 4;
const DIAGNOSTICS: usize = 5;
const EXIT: usize = 6;

struct State {
    tx: SyncSender<Request>,
    rx: Receiver<ResultSnapshot>,
    busy: bool,
    rows: Option<Vec<Tunnel>>,
    error: String,
    next_poll: Instant,
}
thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    static MENU_OPEN: Cell<bool> = const { Cell::new(false) };
    static TRAY_ICON: Cell<HICON> = const { Cell::new(null_mut()) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn info(hwnd: HWND, message: &str) {
    // SAFETY: arguments are valid, null-terminated UTF-16 for this synchronous call.
    unsafe { MessageBoxW(hwnd, wide(message).as_ptr(), wide("Boring Tray").as_ptr(), MB_OK | MB_ICONINFORMATION); }
}

fn submit(request: Request) {
    STATE.with(|slot| {
        if let Some(s) = slot.borrow_mut().as_mut() {
            if !s.busy && s.tx.try_send(request).is_ok() {
                s.busy = true;
            }
        }
    });
}

fn update() {
    let poll = STATE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(s) = slot.as_mut() else { return false; };
        match s.rx.try_recv() {
            Ok(snapshot) => {
                s.busy = false;
                let list_ok = snapshot.tunnels.is_ok();
                match snapshot.tunnels {
                    Ok(rows) => {
                        s.rows = Some(rows);
                        s.error = snapshot.action_error.unwrap_or_default();
                    }
                    Err(error) => {
                        s.rows = None;
                        s.error = error;
                    }
                }
                s.next_poll = Instant::now() + Duration::from_secs(if list_ok { 10 } else { 60 });
            }
            Err(TryRecvError::Disconnected) => {
                s.busy = false;
                s.rows = None;
                s.error = "Backend worker stopped. Restart Boring Tray.".into();
                return false;
            }
            Err(TryRecvError::Empty) => {}
        }
        !s.busy && Instant::now() >= s.next_poll
    });
    if poll && !MENU_OPEN.with(Cell::get) { submit(Request::Refresh); }
}

unsafe fn notify(hwnd: HWND, action: NOTIFY_ICON_MESSAGE) -> bool {
    let mut data: NOTIFYICONDATAW = zeroed();
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = TRAY;
    data.hIcon = TRAY_ICON.with(Cell::get);
    if action != NIM_DELETE && data.hIcon.is_null() { return false; }
    for (dest, src) in data.szTip.iter_mut().zip(wide("Boring Tray")) { *dest = src; }
    Shell_NotifyIconW(action, &data) != 0
}

unsafe fn item(menu: HMENU, id: usize, label: &str, disabled: bool, checked: bool) {
    let flags = MF_STRING | if disabled { MF_GRAYED } else { 0 } | if checked { MF_CHECKED } else { 0 };
    AppendMenuW(menu, flags, id, wide(&menu_label(label)).as_ptr());
}
unsafe fn sep(menu: HMENU) {
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
}

fn edit_config(hwnd: HWND) {
    let result = (|| -> Result<(), String> {
        let path = backend::config_path()?;
        if !path.exists() {
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent).map_err(|_| "Cannot create configuration directory.")?;
            }
            use std::io::Write;
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => file.write_all(b"# boring configuration\n# https://github.com/alebeck/boring\n")
                    .map_err(|_| "Cannot initialize configuration.")?,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(_) => return Err("Cannot create configuration.".into()),
            }
        }
        let root = std::env::var_os("SystemRoot").ok_or("SystemRoot is missing.")?;
        let editor = std::path::PathBuf::from(root).join("System32").join("notepad.exe");
        let absolute = std::path::absolute(path).map_err(|_| "Cannot resolve configuration path.")?;
        std::process::Command::new(editor).arg(absolute).spawn()
            .map_err(|_| "Cannot launch Notepad.")?;
        Ok(())
    })();
    if let Err(error) = result { info(hwnd, &error); }
}

unsafe fn show_menu(hwnd: HWND) {
    if MENU_OPEN.with(|open| open.replace(true)) { return; }
    // Never hold RefCell borrows across a Win32 call which can dispatch messages.
    let (busy, rows) = STATE.with(|slot| {
        let slot = slot.borrow();
        slot.as_ref().map(|s| (s.busy, s.rows.clone())).unwrap_or((true, None))
    });
    let menu = CreatePopupMenu();
    if menu.is_null() {
        MENU_OPEN.with(|open| open.set(false));
        return;
    }
    if let Some(ref rows) = rows {
        if rows.is_empty() { item(menu, 0, "No tunnels configured", true, false); }
        for (i, row) in rows.iter().enumerate() {
            let status = match row.status {
                Status::Closed => "Closed",
                Status::Open => "Open",
                Status::Reconnecting => "Reconnecting",
            };
            let name = row.group.as_ref().map(|g| format!("{g} / {}", row.name))
                .unwrap_or_else(|| row.name.clone());
            item(menu, FIRST_TUNNEL+i, &format!("{name}  -  {status}"), busy, row.status != Status::Closed);
        }
    } else {
        item(menu, 0, if busy { "Loading tunnels..." } else { "Status unavailable" }, true, false);
    }
    sep(menu);
    let no_rows = rows.as_ref().map_or(true, Vec::is_empty);
    item(menu, OPEN_ALL, "Open all", busy || no_rows, false);
    item(menu, CLOSE_ALL, "Close all", busy || no_rows, false);
    sep(menu);
    item(menu, REFRESH, "Refresh", busy, false);
    item(menu, EDIT, "Edit configuration...", busy, false);
    item(menu, DIAGNOSTICS, "Diagnostics...", false, false);
    sep(menu);
    item(menu, EXIT, "Exit (leave tunnels running)", busy, false);
    let mut point: POINT = zeroed();
    GetCursorPos(&mut point);
    SetForegroundWindow(hwnd);
    let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, point.x, point.y, 0, hwnd, null()) as usize;
    DestroyMenu(menu);
    PostMessageW(hwnd, WM_NULL, 0, 0);
    // Keep automatic polling paused during menu handling and confirmation dialogs.
    // Menu may have been open while a pending result arrived.
    let still_current = STATE.with(|slot| slot.borrow().as_ref()
        .is_some_and(|s| !s.busy && s.rows == rows));
    match id {
        REFRESH => submit(Request::Refresh),
        OPEN_ALL if still_current => submit(Request::OpenAll),
        CLOSE_ALL if still_current => {
            if MessageBoxW(hwnd, wide("Close all tunnels managed by this Boring Tray backend?").as_ptr(),
                wide("Boring Tray").as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
                submit(Request::CloseAll);
            }
        }
        EDIT if still_current => edit_config(hwnd),
        DIAGNOSTICS => {
            let status = STATE.with(|slot| slot.borrow().as_ref()
                .map(|s| if s.error.is_empty() { "No recorded error.".into() } else { s.error.clone() })
                .unwrap_or_default());
            info(hwnd, &format!("Experimental build {}\n{status}\n\nBackend log: {}\n\nThis build uses a separate version-specific backend daemon.",
                env!("CARGO_PKG_VERSION"), backend::log_path().display()));
        }
        EXIT if still_current => { DestroyWindow(hwnd); }
        n if n >= FIRST_TUNNEL && still_current => {
            if let Some(row) = rows.as_ref().and_then(|r| r.get(n-FIRST_TUNNEL)) {
                submit(if row.status == Status::Closed { Request::Open(row.name.clone()) }
                    else { Request::Close(row.name.clone()) });
            }
        }
        _ => {}
    }
    MENU_OPEN.with(|open| open.set(false));
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg != 0 && TASKBAR_CREATED.with(|m| m.get() == msg) {
        notify(hwnd, NIM_ADD);
        return 0;
    }
    match msg {
        TRAY if matches!(lp as u32, WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU) => {
            show_menu(hwnd);
            0
        }
        WM_TIMER if wp == TICK => { update(); 0 }
        WM_DESTROY => {
            KillTimer(hwnd, TICK);
            notify(hwnd, NIM_DELETE);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub fn run() {
    // SAFETY: Win32 window/menu handles are used on this UI thread; the worker
    // receives only owned Rust data. No pointer to a Rust object is stored in HWND.
    unsafe {
        let mutex = CreateMutexW(null(), 0, wide("Local\\BoringTray-Instance").as_ptr());
        let already_exists = GetLastError() == ERROR_ALREADY_EXISTS;
        if mutex.is_null() {
            info(null_mut(), "Cannot create single-instance mutex.");
            return;
        }
        if already_exists {
            CloseHandle(mutex);
            info(null_mut(), "Boring Tray is already running. Check the notification area.");
            return;
        }
        let Some(icon) = Icon::new() else {
            info(null_mut(), "Cannot create Boring Tray's native icon.");
            CloseHandle(mutex);
            return;
        };
        TRAY_ICON.with(|slot| slot.set(icon.handle()));
        let (tx, requests) = mpsc::sync_channel(1);
        let (results, rx) = mpsc::sync_channel(1);
        let worker = thread::spawn(move || {
            while let Ok(request) = requests.recv() {
                if results.send(backend::execute(request)).is_err() { break; }
            }
        });
        STATE.with(|slot| *slot.borrow_mut() = Some(State {
            tx, rx, busy: false, rows: None, error: String::new(), next_poll: Instant::now(),
        }));
        let class = wide("BoringTrayWindow");
        let instance = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = zeroed();
        wc.hInstance = instance;
        wc.hIcon = icon.handle();
        wc.lpfnWndProc = Some(window_proc);
        wc.lpszClassName = class.as_ptr();
        TASKBAR_CREATED.with(|m| m.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr())));
        if RegisterClassW(&wc) == 0 {
            info(null_mut(), "Cannot register tray window.");
        } else {
            let hwnd = CreateWindowExW(0, class.as_ptr(), wide("Boring Tray").as_ptr(), 0,
                0, 0, 0, 0, null_mut(), null_mut(), instance, null());
            if hwnd.is_null() {
                info(null_mut(), "Cannot create tray window.");
            } else if !notify(hwnd, NIM_ADD) || SetTimer(hwnd, TICK, 1000, None) == 0 {
                info(hwnd, "Cannot register tray icon or timer.");
                DestroyWindow(hwnd);
            } else {
                submit(Request::Refresh);
                let mut message: MSG = zeroed();
                loop {
                    let result = GetMessageW(&mut message, null_mut(), 0, 0);
                    if result <= 0 { break; }
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
                // Also clean up if the message loop exits unexpectedly.
                if IsWindow(hwnd) != 0 { DestroyWindow(hwnd); }
            }
            UnregisterClassW(class.as_ptr(), instance);
        }
        // Dropping the channels wakes an idle worker and prevents a blocked send.
        STATE.with(|slot| { slot.borrow_mut().take(); });
        let _ = worker.join();
        TRAY_ICON.with(|slot| slot.set(null_mut()));
        drop(icon);
        CloseHandle(mutex);
    }
}
