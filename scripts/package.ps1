$ErrorActionPreference = 'Stop'
$root = (Get-Location).Path
$stage = Join-Path $root 'dist/package'
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item 'target/x86_64-pc-windows-msvc/release/boring-tray.exe' $stage
Copy-Item 'upstream/dist/boring.exe' $stage
Copy-Item 'README.md','LICENSE','backend-pin.toml' $stage
Copy-Item 'docs/BACKEND-CONTRACT.md' $stage
$notices = Join-Path $stage 'THIRD-PARTY-LICENSES.txt'
"Upstream boring license and dependency notices" | Set-Content -Encoding utf8 $notices

function Add-Notices([string]$name, [string]$directory) {
    if (!(Test-Path $directory -PathType Container)) { throw "Missing source directory: $name" }
    $licenseFiles = @(Get-ChildItem -LiteralPath $directory -File -Recurse |
        Where-Object { $_.Name -match '^(LICENSE|LICENCE|COPYING|NOTICE|COPYRIGHT)([._-].*)?$' -and $_.FullName -notmatch '[\\/]\.git[\\/]' })
    if ($licenseFiles.Count -eq 0) { throw "No license found for $name" }
    foreach ($file in $licenseFiles) {
        $relative = [IO.Path]::GetRelativePath($directory, $file.FullName)
        Add-Content -Encoding utf8 $notices "`n===== $name : $relative =====`n"
        Get-Content -LiteralPath $file.FullName -Raw | Add-Content -Encoding utf8 $notices
    }
}
Add-Notices 'boring v0.18.2' (Join-Path $root 'upstream')
Push-Location upstream
try {
    $modules = @(go list -mod=readonly -m -f '{{if not .Main}}{{.Path}}|{{.Dir}}{{end}}' all)
    if ($LASTEXITCODE) { throw 'Cannot enumerate Go modules' }
    foreach ($line in $modules) {
        if (!$line.Trim()) { continue }
        $parts = $line.Split('|', 2)
        if (!$parts[1]) {
            # Some modules appear in the graph but are not downloaded yet.
            $download = go mod download -json $parts[0] | ConvertFrom-Json
            if ($LASTEXITCODE -or !$download.Dir) { throw "Cannot fetch module $($parts[0])" }
            $parts[1] = $download.Dir
        }
        Add-Notices $parts[0] $parts[1]
    }
    $goRoot = (go env GOROOT).Trim()
    Add-Content -Encoding utf8 $notices "`n===== Go standard library =====`n"
    Get-Content -LiteralPath (Join-Path $goRoot 'LICENSE') -Raw | Add-Content -Encoding utf8 $notices
} finally { Pop-Location }

$metadata = cargo +stable metadata --locked --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Cannot enumerate Cargo dependencies' }
foreach ($pkg in $metadata.packages) {
    if ($pkg.name -eq 'boring-tray') { continue }
    Add-Notices "$($pkg.name) $($pkg.version)" (Split-Path -Parent $pkg.manifest_path)
}
$rustRoot = (rustc +stable --print sysroot).Trim()
foreach ($license in @('LICENSE-MIT','LICENSE-APACHE','COPYRIGHT')) {
    $path = Join-Path $rustRoot $license
    if (Test-Path $path) {
        Add-Content -Encoding utf8 $notices "`n===== Rust toolchain $license =====`n"
        Get-Content -LiteralPath $path -Raw | Add-Content -Encoding utf8 $notices
    }
}
@(
    "Frontend commit: $env:GITHUB_SHA"
    "Backend: v0.18.2 / 1aaf34319f159d5a3dd8b4f6ddf98ed7589abe89"
    (rustc +stable --version)
    (go version)
    'Target: x86_64-pc-windows-msvc'
    'Experimental development artifact, not a validated stable release.'
) | Set-Content -Encoding utf8 (Join-Path $stage 'BUILD-INFO.txt')
$zip = Join-Path $root 'dist/boring-tray-v0.0.3-windows-x64.zip'
Compress-Archive -Path "$stage/*" -DestinationPath $zip -Force
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $([IO.Path]::GetFileName($zip))" | Set-Content -Encoding ascii "$zip.sha256"
