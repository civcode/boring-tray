# Boring Tray

**Boring by design.**

A lightweight native Windows system tray frontend for [boring](https://github.com/alebeck/boring), inspired by [Tunnel Launcher (fyne-tunnels)](https://github.com/mevdschee/fyne-tunnels).

> Experimental v0.0.3. Initial Windows CI compilation succeeded; live Windows tray and SSH validation are still pending. Do not use for critical tunnels yet.

## Development builds

See [GitHub Actions](https://github.com/civcode/boring-tray/actions/workflows/build.yml). When a build succeeds, download the boring-tray-windows-x64 artifact, extract the inner ZIP, and keep boring-tray.exe and boring.exe together. GitHub may require login for Actions artifacts. No stable GitHub Release yet.

## Prototype behavior

- Click the native Windows tray icon to see configured tunnels and toggle each safe tunnel name.
- Open/close all, refresh, edit existing backend configuration in Notepad, view diagnostic status, exit without intentionally stopping the backend.
- Uses boring's default config at ~/.boring.toml or BORING_CONFIG override.
- **Isolated backend:** this version uses a dedicated version-specific daemon socket and log in the user's temporary directory, not the default boring CLI daemon. This prevents a different CLI version from being restarted. Close the prior version's tunnels before upgrading. Existing default-CLI tunnels remain separate and may conflict on local ports.
- A missing configuration is shown as an empty list; edit configuration creates a commented file if missing. See [boring configuration docs](https://github.com/alebeck/boring).
- Experimental restrictions: upstream-compatible literal tunnel names (including Unicode after the first character and punctuation); no spaces, control characters or glob operators, conservative list parser, dedicated native tray icon, no management window or GUI config editor, no verified host/agent or soak testing yet.

## Documentation

- [Project specification](docs/SPECIFICATION.md)
- [Backend contract and known prototype limitations](docs/BACKEND-CONTRACT.md)
- [Build and release design](docs/BUILD-RELEASE.md)
- [Validation and reliability plan](docs/TEST-PLAN.md)
- [Implementation status](docs/IMPLEMENTATION-STATUS.md)
- [First Windows test and configuration examples](docs/FIRST-TEST.md)

The prototype uses Rust and Microsoft's low-level windows-sys bindings, not a GUI framework. Windows 10/11 x64 is the design target. Current CI builds development artifacts on main pushes and manual dispatch; stable tag releases are deferred until acceptance testing. Cargo.lock is committed and CI uses locked Cargo dependencies.

MIT licensed; upstream boring and its dependencies retain their own licenses. Boring Tray is independent of both upstream projects.
