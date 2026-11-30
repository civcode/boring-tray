# Boring Tray — project specification

**Revision:** 0.1 (design baseline) · **Date:** 2026-11-30 · **Status:** intended v0.1 design baseline; experimental implementation exists

The v0.0.1 prototype has narrower scope and explicit deviations described in [implementation status](IMPLEMENTATION-STATUS.md) and [backend contract](BACKEND-CONTRACT.md). These do not imply that the complete v0.1 requirements have been met.

## 1. Purpose

Boring Tray is a free, open-source, Windows-native system tray frontend for [boring](https://github.com/alebeck/boring). Its interaction model is inspired by [Tunnel Launcher / fyne-tunnels](https://github.com/mevdschee/fyne-tunnels): one click to open or close a tunnel, clear status, and a compact management window. It is an independent project, not an official upstream product.

The primary motivation is reliable, unattended use with a small resource footprint. A user observed roughly 2 GB of RAM use in Tunnel Launcher; the cause has not been established. Boring Tray must avoid unbounded resource growth and be measured separately from its SSH backend.

**Tagline:** Boring by design.

## 2. Scope and constraints

- Windows 10/11 x64 first; Windows ARM64 and other operating systems are outside v0.1.
- Rust stable, target `x86_64-pc-windows-msvc`, native Win32 API through Microsoft's `windows` crate. Use the Windows subsystem to avoid a console window in release builds.
- No Qt, Slint, Fyne, Electron, Tauri, WebView, .NET, OpenGL dependency or custom GUI framework.
- Unmodified, separately running upstream `boring.exe` owns SSH protocol, authentication, connection state, forwarding, keep-alive and reconnection. Do not fork or reimplement SSH.
- Portable ZIP including backend and required license notices; no installer, admin elevation or separate runtime installation for normal use.
- MIT licensing intended for the frontend; record the actual copyright holder and add the license before distributing software. Preserve upstream and dependency notices.
- No telemetry, mandatory online service, automatic updates, or credential storage in the frontend.

## 3. User experience

### 3.1 Tray — primary interface (MVP)

On startup, create one notification-area icon and load the backend's tunnel inventory asynchronously. Do not connect any tunnels simply because the UI starts. A tray click opens a compact native menu; right-click also exposes the menu. Use conventional native icons, checkmarks and labels; ensure status is understandable without color.

Illustrative menu (not a screenshot):

```text
Boring Tray
---------------------------------
[✓] Production DB    Open
[ ] Development DB   Closed
[!] Internal Web     Unknown
---------------------------------
Open all
Close all
---------------------------------
Manage tunnels…
Edit configuration…
Refresh
View diagnostics…
---------------------------------
Exit
```

- A click on a known open/closed tunnel requests its inverse. Each item remains non-blocking and indicates pending work until a fresh backend snapshot confirms the result.
- Unknown or stale state must not be interpreted as closed; refresh first. Explicit error feedback must be available.
- Show a compact aggregate icon/tooltip indicating open tunnels or backend errors. Exact icon artwork is an implementation choice.
- Support groups when reported by the backend, without making navigation cumbersome. Preserve stable menu ordering; handle long names and large lists gracefully.
- Open/close all require explicit clicks; confirm bulk close if tunnels are active. Never close unrelated tunnels implicitly.
- Exit closes the GUI only; active backend tunnels continue if the backend supports independent lifetime (verify on Windows). Closing tunnels is a separate explicit command.
- Restore icon after Explorer restarts. Single instance per user session; launching again opens the management window instead of starting another monitor.

### 3.2 Native management window

A small native window offers a list of name, group, SSH host, mode, local/remote endpoint and observed status where available. MVP includes refresh, connect/disconnect and opening the existing backend configuration in the user's preferred editor. Closing the window hides it to the tray; it does not stop tunnels.

For feature parity, a subsequent increment should add native Add/Edit/Remove dialogs, validation and safe configuration updates; preserve unknown TOML keys/comments and avoid overwriting concurrent edits. Removal of an active tunnel requires an explicit close and confirmation. If robust round-trip editing cannot be guaranteed, retain the text-editor workflow instead of risking data loss.

Bounded diagnostics are part of MVP; graphical log filtering, launch-an-app-on-connect/close-on-app-exit and a migration wizard are later candidates, not promises for v0.1. No terminal emulator or file transfer client.

## 4. Backend integration contract

Use documented CLI invocations via direct process spawning, never shell-concatenated commands:

| Intent | Upstream interface |
|---|---|
| Inventory/status | `boring list` |
| Open selected | `boring open <pattern>` |
| Close selected | `boring close <pattern>` |
| Bulk open/close | `boring open -a` / `boring close -a` |
| Group operations | `boring open -g <group>` / `boring close -g <group>` |
| Edit configuration | `boring edit` (interactive editor; validate GUI launch behavior) |
| Compatibility | `boring version` |

The commands accept **glob patterns**, not necessarily literal names. Verify exact escaping and option termination against the pinned source. Until tested, refuse unsafe names/patterns rather than risking opening/closing other tunnels. Do not treat a successful command exit code as proof of end-to-end tunnel health.

CLI contract discovery is the first implementation milestone: inspect the pinned backend's list output in redirected Windows processes (ANSI, terminal width, Unicode, group columns, exit codes, empty/malformed configuration, daemon startup and status semantics). Prefer a stable machine-readable interface if the pinned version provides one; the upstream README does not document JSON output. Otherwise use a version-specific, fixture-tested parser that fails closed on unknown format. Do not invent a private daemon protocol. Display only states the backend actually exposes; distinguish requested/open from verified connectivity if those differ.

Resolve the executable relative to the frontend executable, not the current working directory; use an explicit configured path only if that feature is later needed. Validate backend version at startup. Missing or unsupported backend produces actionable diagnostics. Do not download or execute arbitrary binaries at runtime. Preserve relevant environment (including BORING_CONFIG and SSH_AUTH_SOCK) and user profile; avoid silently changing daemon/socket/log settings.

## 5. Configuration and migration

The backend is the source of truth. On Windows the documented default is `%USERPROFILE%\.boring.toml`, overridden by `BORING_CONFIG`. Resolve the actual path using upstream semantics; don't maintain a second tunnel database. SSH aliases, identities and agents remain backend-managed. Support only upstream-supported forwarding and SSH config options; ProxyJump, encrypted-key prompts, remote SOCKS and other advanced cases must be checked against the pinned Windows backend before being advertised.

Example (illustrative, user must supply real host and identity):

```toml
[[tunnels]]
name = "dev"
host = "dev-server"
local = "127.0.0.1:9000"
remote = "localhost:9000"
mode = "local"
group = "Development"
```

Tunnel Launcher uses a different TOML schema, including an SSH-style forward string. Migration should be opt-in: backup the source and destination, map simple -L/-R/-D entries to boring's local/remote/mode fields, preserve explicitly selected user/port/identity/keep_alive/group where applicable, flag unsupported fields such as app rather than dropping them, preview, validate, and never overwrite an existing config without consent. Document manual migration in the first release.

## 6. Internal architecture

```text
Win32 UI (message loop, tray, native window)
        |
        | typed requests / bounded results
        v
Controller + state model (one bounded worker, serialized mutations)
        |
        | process arguments, captured output, timeouts
        v
boring.exe CLI -> upstream daemon -> SSH servers
```

Suggested modules: `main`, `win32` (tray/window/message dispatch), `controller` (state/actions), `backend` (process/version/list parser), `diagnostics` (bounded ring buffer). Keep business logic testable independently of Win32. UI updates only on the owning thread, delivered through a safe message or queue mechanism. Use RAII for Windows handles, menu/icon ownership, child process handles and cleanup. Minimize unsafe code and document invariants around Win32 calls.

Refresh on startup, menu open, successful action and resume/network recovery where available; if no public event stream exists, use a single modest background poll (proposed 10 seconds, backoff to at most 60 seconds on failures). Never spawn a new poll while one is in flight. Coalesce refresh requests. Serializing mutations must not prevent UI responsiveness; bound queued requests and output sizes, and apply finite command deadlines (proposed 5 seconds for list/version, 30 seconds for mutations; verify against real behavior). Timeout cleanup must not terminate the independent daemon or unrelated processes. Refresh after ambiguous command outcomes instead of blindly repeating mutations.

## 7. Reliability and security requirements

- Handle missing/malformed configuration, missing backend, incompatible version, SSH auth/host key errors, port conflicts, daemon exit, interrupted network, sleep/resume, VPN changes and Explorer restart without crashing.
- Rely on upstream reconnection; frontend must not create parallel connections or retry open commands indefinitely.
- Keep output, logs, caches, UI objects and worker counts bounded. Suggested diagnostic cap: 500 entries AND 256 KiB; redact key material, credentials and sensitive arguments. Diagnostics local only; no automatic upload.
- Never weaken upstream host-key checks or change bind addresses silently. Validate host-key handling and agent compatibility before release; make unsafe configurations visible. Default sample listens on loopback.
- No plaintext passwords, private key contents, shell injection or unsolicited changes to SSH config. Avoid logging full sensitive config; escape/control-filter untrusted display strings.
- Test startup and shutdown repeatedly. Don't terminate a daemon owned by another client. No automatic startup registration; optional explicit user-controlled startup can follow.

## 8. Performance targets (not measured)

| Measure | v0.1 engineering target |
|---|---|
| Frontend idle working set | < 10 MiB on reference Windows x64; report private bytes as well |
| Frontend idle CPU | Approximately 0%; average < 0.1% of total machine CPU over 10 min idle |
| Frontend EXE | < 2 MiB optimized, stripped; investigate if exceeded |
| Tray visible | < 1 second after process start on reference PC, excluding backend readiness |
| Long-running memory | No sustained growth; proposed <= 5 MiB private-byte increase after warm-up over 24 h with no growth trend; inspect outliers and repeat at 72 h |
| Reliability | No unbounded growth of handles, threads, children, logs or queued work |

Measure frontend and all backend processes separately, documenting Windows version, hardware, sample intervals, workload and baseline. These are targets, not published benchmark results.

## 9. Development and release

Use Rust stable + Cargo + MSVC Build Tools + Windows SDK; use the minimal Win32 features of `windows`. Additional crates only with justification (e.g. TOML editing for later forms). Commit Cargo.lock. Windows CI uses a pinned upstream backend tag/commit and records exact toolchain and backend versions. See [Build and release](BUILD-RELEASE.md) for policy and packaging. Prefer local validation where possible. GitHub Actions on push is explicitly permitted for this repository only.

## 10. Milestones and acceptance

1. **Contract spike:** pin backend version, build Windows backend, capture CLI fixtures and test safe per-name selection, daemon lifecycle and noninteractive auth/error handling.
2. **Native shell:** tray, menu, single instance, hide/show window, Explorer recreation; no SSH logic.
3. **MVP integration:** inventory, individual/group/bulk actions, refresh, config edit, bounded diagnostics and state/error handling.
4. **Reliability:** scripted tests, real SSH test, sleep/resume/network interruptions and 24/72 h resource soak; see [test plan](TEST-PLAN.md).
5. **Distribution:** portable x64 release ZIP, checksums, license notices, user instructions and known limitations.
6. **Later:** graphical config editor and migration assistance; optional app launching and startup setting only after reliability goals.

Release acceptance: pass build/lint/unit tests, verify safe status mapping and name matching, install-free operation on a clean Windows x64 machine without developer tools, real local/remote/SOCKS forwarding and recovery tests (or explicitly document unsupported modes), and complete the resource soak. No performance claim until measured.

## 11. Open decisions

- Exact backend version/commit, available release assets and CLI output contract.
- Whether backend can remain active after UI exit and how it behaves on Windows login/logout.
- Whether all desired forwarding/authentication behaviors work on Windows.
- Final icon, menu details, polling/timeout budgets, editor and optional UI settings.
- Full graphical configuration editing scope, copyright holder and code-signing policy.

## 12. References

- [boring README and CLI/configuration contract](https://github.com/alebeck/boring/blob/main/README.md)
- [boring Windows build script](https://github.com/alebeck/boring/blob/main/build_win.bat)
- [boring Go dependencies](https://github.com/alebeck/boring/blob/main/go.mod)
- [boring license and notices](https://github.com/alebeck/boring/blob/main/LICENSE)
- [Tunnel Launcher README and UX screenshots](https://github.com/mevdschee/fyne-tunnels)
- [Microsoft windows-rs](https://github.com/microsoft/windows-rs)

Upstream README/build files reviewed on 2026-11-30; pin and verify exact versions during implementation.
