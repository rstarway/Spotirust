# Run the same checks locally and on the Windows runner.
[CmdletBinding()]
param([switch] $SkipAudioDeviceTests)

$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..\..')
try {
    $testArgs = @()
    if ($SkipAudioDeviceTests) {
        Write-Host 'Skipping the two tests that open the default audio device in both suites.'
        $testArgs = @(
            '--',
            '--skip', 'sink::tests::starting_without_a_device_is_an_error_not_a_panic',
            '--skip', 'sink::tests::pause_stops_the_device_and_play_starts_it_again'
        )
    }

    # Include feature-gated modules and new files before they are staged.
    $sources = Get-ChildItem -Path src, tests, examples -Filter '*.rs' -File -Recurse |
        Resolve-Path -Relative
    & rustfmt --edition 2024 --config skip_children=true --check build.rs @sources
    if ($LASTEXITCODE) { throw 'Rust formatting failed.' }

    & cargo check --locked --no-default-features
    if ($LASTEXITCODE) { throw 'Cargo check failed.' }
    & cargo clippy --locked --no-default-features --all-targets -- -D warnings
    if ($LASTEXITCODE) { throw 'Clippy failed.' }
    & cargo test --locked --no-default-features --all-targets --no-fail-fast @testArgs
    if ($LASTEXITCODE) { throw 'Windows tests failed.' }

    # demo-memory includes the demo UI, CLI and the optional allocation meter.
    & cargo clippy --locked --no-default-features --features demo-memory --all-targets -- -D warnings
    if ($LASTEXITCODE) { throw 'Demo Clippy failed.' }
    & cargo test --locked --no-default-features --features demo-memory --lib --bin spotifast @testArgs
    if ($LASTEXITCODE) { throw 'Demo tests failed.' }
} finally {
    Pop-Location
}
