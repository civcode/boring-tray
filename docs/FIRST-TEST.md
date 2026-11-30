# First Windows test

Use an experimental development build from [Actions](https://github.com/civcode/boring-tray/actions/workflows/build.yml), not on critical SSH connections. CI compiles and packages the executables and tests the parser; it does not exercise a real desktop, SSH authentication, or forwarding traffic.

1. Download the successful build's boring-tray-windows-x64 artifact and extract the inner ZIP. Keep boring-tray.exe and boring.exe in the same folder. Verify the SHA-256 checksum against the accompanying file (PowerShell Get-FileHash).
2. Close any existing Tunnel Launcher or other SSH forwards using the same listening ports. Boring Tray uses a separate version-specific boring daemon and will not close tunnels on the normal boring CLI daemon.
3. Launch boring-tray.exe as a normal user. The system icon should appear in the Windows notification area (possibly under the hidden-icons chevron). Click it, then choose Edit configuration if you have no existing boring configuration.
4. Save a simple tunnel in the TOML file. Start with one test server and an unused loopback port. Use a known host alias and a key already loaded into your SSH agent, or an identity supported by boring. Ensure the server host key is already trusted in your SSH known_hosts; verify fingerprints through a trusted channel. The pinned backend does not automatically add host keys and treats accept-new as strict checking. Do not disable host-key verification to work around an error.
5. Refresh, click the tunnel, verify the expected service through the local port, and click again to close. Check Diagnostics for generic CLI errors and the location of the backend's local log.
6. Reopen, exit the tray (after the current operation finishes), verify the forwarded service still works, then relaunch and explicitly close the tunnel. This lifecycle is expected from source analysis but still needs real Windows confirmation.
7. For initial testing, record any console flash, freeze, missing icon, wrong status, unexpected closure, or memory increase. See [TEST-PLAN](TEST-PLAN.md) for controlled long-running tests.

## Configuration example

Default Windows configuration: %USERPROFILE%\.boring.toml. BORING_CONFIG may override it. Tunnel Launcher uses a different config file/schema; it is not automatically imported.

```toml
[[tunnels]]
name = "dev"
host = "dev-server"
local = "127.0.0.1:9000"
remote = "localhost:9000"
mode = "local"
```

This corresponds to an SSH local forwarding rule (-L 127.0.0.1:9000:localhost:9000) via dev-server. Replace the sample host and endpoints with your actual test configuration. From v0.0.3, the frontend accepts upstream-compatible names starting with an ASCII letter/digit and containing any subsequent Unicode or punctuation except ASCII spaces, control characters and the glob characters * ? [. Windows command-line size and bounded list-output limits still apply. Ampersands are displayed literally in the native menu. An unexpected table format disables controls.

For a SOCKS proxy, use mode = "socks" and the desired loopback local address; no remote address is required. Review the [pinned upstream README](https://github.com/alebeck/boring/blob/1aaf34319f159d5a3dd8b4f6ddf98ed7589abe89/README.md) for all modes.

Do not overwrite existing configuration during migration. Back it up first. Close the prior version's isolated tunnels before replacing the backend with a different version.

## Report issues

Include Windows version, frontend and backend versions, a description of the action and observed result, and relevant sanitized error lines. Do not share private keys, passwords, sensitive hostnames, or the complete configuration. Report memory for boring-tray.exe and boring.exe separately.
