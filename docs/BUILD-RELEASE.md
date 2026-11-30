# Build and release

Status: experimental development CI is implemented in [build.yml](../.github/workflows/build.yml). The first Windows build succeeded; stable version-tag publishing, full acceptance testing and final release automation remain planned. See [implementation status](IMPLEMENTATION-STATUS.md).

## Toolchain

| Component | Purpose |
|---|---|
| Rust stable / Cargo | Compile and test frontend |
| MSVC x64 build tools, Windows SDK | Link native Windows application |
| Microsoft windows crate | Win32 bindings; enable only necessary features |
| Go (version required by pinned upstream go.mod) | Build boring on Windows if verified upstream Windows assets are unavailable |
| Git | Source and version management |

The pinned upstream v0.18.2 release has no Windows asset; CI builds its exact source commit with Go 1.25.0 or the version required by the pinned dependency graph. Do not assume a Windows binary exists for a given release. Verify assets, architecture, provenance and license before choosing reuse versus source build.

Developer setup: install Rust using [rustup](https://rustup.rs/) and [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with Desktop development with C++, MSVC x64 and a Windows SDK. The full IDE is unnecessary. Use target x86_64-pc-windows-msvc. Pin a tested Rust toolchain for reproducible release builds and commit Cargo.lock. Configure static CRT linking and check imported DLLs; a clean Windows VM must confirm no separate redistributable is needed.

After implementation, expected local commands (PowerShell):

```powershell
rustup target add x86_64-pc-windows-msvc
cargo fmt --all -- --check
cargo clippy --locked --all-targets --target x86_64-pc-windows-msvc -- -D warnings
cargo test --locked --target x86_64-pc-windows-msvc
cargo build --locked --release --target x86_64-pc-windows-msvc
```

Local linting, tests and cross-compilation should be used wherever practical. GNU cross-compilation can be explored for local checks but is not the supported release toolchain.

## Backend supply chain

Record an exact upstream release tag and commit, toolchain version and source/asset checksum in a tracked manifest before implementation. Prefer a verified upstream Windows x64 release asset if available. Otherwise checkout the pinned commit (not moving main), verify its identity, and build using the upstream script from a Windows runner:

```powershell
.\build_win.bat
```

Expected output: dist\boring.exe. Verify output exists, is x64, and reports the intended version; script details may differ at the pinned revision. Honor upstream go.mod and go.sum, preserve notices, verify hashes of obtained artifacts, and fail on discrepancies. Do not download executable code from arbitrary URLs during app startup.

## GitHub Actions policy

The owner explicitly permits automatic execution on push for **civcode/boring-tray only**. This exception does not apply to other repositories. Proposed events:

```yaml
on:
  push:
    branches:
      - main
    tags:
      - 'v*'
  workflow_dispatch:
```

- Main branch push: validate, build and package Windows x64; upload a downloadable Actions artifact. Documentation-only pushes may be excluded via path filters after workflow design; ensure build configuration changes still trigger validation.
- Version tag push: validate, build, package, verify checksums, publish a versioned GitHub Release only when all required automated checks pass. Tag must agree with Cargo.toml version and refer to reviewed source; complete Windows acceptance testing before creating a stable release tag.
- Manual dispatch: on-demand build and artifact; publishing requires an explicit release intent and validated version tag.
- No schedule or pull-request trigger unless explicitly authorized later. The experimental workflow currently implements main-branch push (source/build path filters) and manual dispatch, not version-tag publishing. The proposed tag release workflow is intentionally deferred.

Prefer pinned runner image/toolchains, pin third-party actions to reviewed full commit SHAs, cache Cargo using toolchain/target/lockfile keys, cancel superseded main-branch runs (not tagged releases), and grant contents: read by default, contents: write only to the release publishing job. Do not expose secrets to untrusted code. Avoid redundant CI runs and keep build logs free of credentials. Artifact retention: proposed 14 days for development builds.

## Packaging and publishing

Expected archive:

```text
boring-tray-v0.1.0-windows-x64.zip
  boring-tray.exe
  boring.exe
  README.md
  LICENSE
  THIRD-PARTY-LICENSES.txt
  BUILD-INFO.txt
```

Record frontend version/commit, backend version/commit, build toolchain and target. Include actual complete upstream license and all required frontend/backend dependency notices; don't assume upstream LICENSE alone covers the full pinned dependency tree. Publish SHA-256 for the ZIP as a separate checksum file. Verify archive contents and extract/run on a clean Windows x64 machine without developer tools. Example checksum verification:

```powershell
Get-FileHash .\boring-tray-v0.1.0-windows-x64.zip -Algorithm SHA256
```

Compare against the checksum attached to the corresponding GitHub Release. A hash protects against accidental corruption, not a compromised publisher. Code signing is an open decision; document potential SmartScreen warnings for unsigned builds without recommending disabling Windows protection.

Release notes should name the pinned backend, supported forwarding/authentication features, migration instructions, known limitations and test results. Never claim successful GUI or long-run tests based solely on CI compilation.

Release page: https://github.com/civcode/boring-tray/releases

## References

- https://github.com/alebeck/boring/blob/main/build_win.bat
- https://github.com/alebeck/boring/blob/main/go.mod
- https://github.com/alebeck/boring/blob/main/LICENSE
- https://github.com/microsoft/windows-rs
- [Project specification](SPECIFICATION.md)
- [Test plan](TEST-PLAN.md)
