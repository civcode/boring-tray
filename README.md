# Boring Tray

**Boring by design.**

A planned lightweight, native Windows system tray frontend for [boring](https://github.com/alebeck/boring) SSH tunnels, inspired by [Tunnel Launcher (fyne-tunnels)](https://github.com/mevdschee/fyne-tunnels).

> Project status: design and specification phase. No executable, installation package or CI workflow yet.

## Goals

- Familiar one-click tray controls and clear per-tunnel status.
- Small native Win32 interface, written in Rust.
- Established SSH backend, used unchanged and independently of the GUI.
- Low memory/CPU consumption and reliable long-running operation.
- Free, open source and portable for Windows 10/11 x64.
- No Qt, Slint, Fyne, Electron, Tauri, WebView or other GUI runtime.

## Planned experience

Start Boring Tray, click its notification-area icon and toggle configured tunnels. Open the management window to view tunnel details and diagnostics, or edit the existing boring configuration. Closing the frontend should leave independently running tunnels alone, subject to Windows backend validation.

The backend reads its own TOML configuration (by default ~/.boring.toml on Windows, with BORING_CONFIG override). SSH handling and reconnection belong to boring, not the tray frontend. A later increment aims to add native graphical configuration editing; the initial MVP prioritizes safe, dependable tray controls.

## Architecture

```text
boring-tray.exe (Rust / Win32)
          |
          | documented CLI
          v
boring.exe / upstream daemon
          |
          v
       SSH servers
```

## Documentation

| Document | Contents |
|---|---|
| [Project specification](docs/SPECIFICATION.md) | Requirements, UX, backend contract, architecture, acceptance criteria |
| [Build and release](docs/BUILD-RELEASE.md) | Compiler, dependencies, Windows packaging, CI policy |
| [Test plan](docs/TEST-PLAN.md) | Automated tests, Windows acceptance, memory and reliability soak |

## Development and distribution

Rust stable with the MSVC Windows x64 target and Microsoft's windows crate is the selected design baseline. GitHub Actions on main-branch pushes, release-tag pushes and manual dispatch is authorized for this repository; no workflow is installed yet. Prefer local validation where practical.

Future downloadable releases: [GitHub Releases](https://github.com/civcode/boring-tray/releases). The planned ZIP contains the frontend, pinned boring backend, documentation, build information and license notices, with a SHA-256 checksum. No developer toolchain should be required to use it.

## License and attribution

MIT is the intended frontend license; the formal license file and copyright notice will be finalized before software distribution. Boring Tray is independent of upstream boring and Tunnel Launcher. The upstream backend retains its own MIT license and third-party notices. Tunnel Launcher serves as UX inspiration, not a bundled GUI implementation.
