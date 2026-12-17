# Keep the preview executable separate from ordinary cargo test builds.
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '../..')
try {
    cargo build --locked --no-default-features --features demo-memory --bin spotifast
    if ($LASTEXITCODE) { throw 'Demo build failed' }
    New-Item -ItemType Directory -Force target/spotirust-qa | Out-Null
    Copy-Item target/debug/spotifast.exe target/spotirust-qa/spotirust-demo.exe
    cargo build --locked --no-default-features --example windows_setup_probe
    if ($LASTEXITCODE) { throw 'Setup fixture build failed' }
} finally {
    Pop-Location
}
