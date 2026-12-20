# Run on a disposable GitHub-hosted Windows image only. This exercises the
# unmodified installers and the real per-user installation registration.
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:RUNNER_OS -ne 'Windows' -or !$env:RUNNER_TEMP -or
    $env:GITHUB_REPOSITORY -ne 'rstarway/Spotirust') {
    throw 'This check requires a fresh GitHub-hosted Windows runner.'
}

$root = Join-Path $env:RUNNER_TEMP 'Spotirust QA'
$app = Join-Path $root 'Music Player'
$exe = Join-Path $app 'Spotirust.exe'
$beta = Join-Path $env:RUNNER_TEMP 'beta21.exe'
$dist = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../dist')).Path
$setup = Join-Path $dist 'Spotirust-Setup.exe'
$settings = Join-Path $env:APPDATA 'paolino\spotifast\config\settings.json'
$uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{8F6D7B3C-2E94-4A11-9D3E-6B9F2E4A10C9}_is1'
$scheme = 'Software\Classes\spotify'
$command = "$scheme\shell\open\command"
$progId = 'Software\Classes\Spotirust.spotify'
$apps = 'Software\RegisteredApplications'
$hive = [Microsoft.Win32.Registry]::CurrentUser
function Read-Registration([string] $Key, [string] $Name = '') {
    $sub = $hive.OpenSubKey($Key)
    if ($null -eq $sub) { return $null }
    try { return $sub.GetValue($Name, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) }
    finally { $sub.Dispose() }
}
if ($null -ne (Read-Registration $apps 'Spotirust')) { throw 'Existing player registration' }
foreach ($existing in @($uninstall, $root, "HKCU:\$scheme", "HKCU:\$progId", "$env:LOCALAPPDATA\Programs\Spotirust",
                         "$env:LOCALAPPDATA\paolino\spotifast", "$env:APPDATA\paolino\spotifast",
                         'HKCU:\Software\Spotirust')) {
    if (Test-Path -LiteralPath $existing) { throw 'Refusing to modify an existing profile' }
}
if (Get-Process -Name Spotirust,spotifast -ErrorAction SilentlyContinue) {
    throw 'Refusing to test alongside an existing player'
}

function Invoke-SetupCheck([string] $File, [string] $Step, [string[]] $Options) {
    $log = Join-Path $env:RUNNER_TEMP "spotirust-$Step.log"
    $arguments = @('/SP-', '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART',
                   ('/LOG="' + $log + '"')) + $Options
    $process = Start-Process -FilePath $File -ArgumentList $arguments -WindowStyle Hidden -PassThru
    if (!$process.WaitForExit(90000)) { throw "$Step timed out" }
    if ($process.ExitCode) {
        Get-Content -LiteralPath $log -Tail 30
        throw "$Step failed ($($process.ExitCode))"
    }
    Write-Host "PASS $Step"
}

function Assert-Installation([string] $Version, [string] $Digest) {
    if ((Get-FileHash -LiteralPath $exe).Hash -ne $Digest) { throw 'Wrong installed executable' }
    $entry = Get-ItemProperty -LiteralPath $uninstall
    if ($entry.DisplayVersion -ne $Version -or
        $entry.InstallLocation.TrimEnd('\') -ne $app) { throw 'Unexpected Windows installation entry' }
    if (!(Test-Path -LiteralPath "$app\spotirust-installer.txt")) { throw 'Missing installation marker' }
}

$base = 'https://github.com/rstarway/Spotirust/releases/download/v0.1.0-beta.2.1'
Invoke-WebRequest "$base/spotirust-v0.1.0-beta.2.1-x86_64-pc-windows-msvc-setup.exe" -OutFile $beta
if ((Get-FileHash -LiteralPath $beta).Hash -ne '60f92adedfdfe09d202fac9ec52b9cb47125864d80334cab2c5c848087874e94') {
    throw 'Unexpected Beta 2.1 installer digest'
}
# A disposable, non-executable handler. Exercise both the value and its registry
# type through a legacy install, explicit opt-in, reinstall and removal.
$previous = '"%LOCALAPPDATA%\QA Previous\player.exe" "%1"'
$fixtureKey = $hive.CreateSubKey($command)
try { $fixtureKey.SetValue('', $previous, [Microsoft.Win32.RegistryValueKind]::ExpandString) }
finally { $fixtureKey.Dispose() }

function Assert-PreviousHandler {
    $key = $hive.OpenSubKey($command)
    if (!$key) { throw 'Missing original handler' }
    try {
        if ($key.GetValueKind('') -ne [Microsoft.Win32.RegistryValueKind]::ExpandString -or
            (Read-Registration $command) -cne $previous -or
            $null -ne (Read-Registration $scheme) -or
            $null -ne (Read-Registration $scheme 'URL Protocol') -or
            $null -ne (Read-Registration "$scheme\DefaultIcon") -or
            $null -ne (Read-Registration $progId) -or
            $null -ne (Read-Registration $progId 'URL Protocol') -or
            $null -ne (Read-Registration 'Software\Spotirust\Capabilities\URLAssociations' 'spotify') -or
            $null -ne (Read-Registration 'Software\Spotirust\Capabilities' 'ApplicationName') -or
            $null -ne (Read-Registration 'Software\Spotirust\Capabilities' 'ApplicationDescription') -or
            $null -ne (Read-Registration $apps 'Spotirust') -or
            $null -ne (Read-Registration "$progId\shell\open\command")) {
            throw 'Unexpected change to the original handler'
        }
    } finally { $key.Dispose() }
}

function Assert-PlayerHandler {
    $expected = '"' + $exe + '" "%1"'
    if ((Read-Registration $command) -ne $expected -or
        (Read-Registration "$progId\shell\open\command") -ne $expected -or
        (Read-Registration $scheme 'URL Protocol') -cne '' -or
        (Read-Registration $progId 'URL Protocol') -cne '' -or
        (Read-Registration "$scheme\DefaultIcon") -ne ('"' + $exe + '",0') -or
        (Read-Registration $apps 'Spotirust') -ne 'Software\Spotirust\Capabilities' -or
        (Read-Registration 'Software\Spotirust\Capabilities\URLAssociations' 'spotify') -ne 'Spotirust.spotify') {
        throw 'Missing or inconsistent URI registration'
    }
}

$keep = @('/TASKS=keepintegration')
Invoke-SetupCheck $beta 'install' ($keep + ('/DIR="' + $app + '"'))
Assert-Installation '0.1.0-beta.2.1' 'e878c4681a7bd4cc5bbb12e45e3102d574470f164c162808b6816b025b80cccc'

Assert-PreviousHandler
$null = New-Item -ItemType Directory -Path (Split-Path -Parent $settings) -Force
$fixture = '{"device_name":"QA Player","spotirust_update_automatically":false,"keep_playing_in_background":true}'
[IO.File]::WriteAllText($settings, $fixture)
$personal = Join-Path $app 'unrelated.txt'
[IO.File]::WriteAllText($personal, 'preserve')
$binary = Join-Path $dist 'Spotirust.exe'
$version = (Get-Item -LiteralPath $binary).VersionInfo.ProductVersion
$digest = (Get-FileHash -LiteralPath $binary).Hash
Invoke-SetupCheck $setup 'upgrade' @('/TASKS=spotifyproto')
Assert-PlayerHandler
Assert-Installation $version $digest
if ([IO.File]::ReadAllText($settings) -cne $fixture) { throw 'Setup changed settings' }
Write-Host "PASS upgraded Beta 2.1 to $version in the registered directory"

# Test the two unmodified packages before a player owns the normal session.
$extracted = Join-Path $root 'Extracted ZIP'
Expand-Archive -LiteralPath (Join-Path $dist 'Spotirust-Portable.zip') -DestinationPath $extracted
$zipExe = Join-Path $extracted 'Spotirust.exe'
if ((Get-FileHash -LiteralPath $zipExe).Hash -ne $digest) { throw 'Wrong extracted executable' }
$env:SPOTIRUST_QA_INSTALLED = $exe
$env:SPOTIRUST_QA_EXTRACTED = $zipExe
try {
    Push-Location -LiteralPath (Join-Path $PSScriptRoot '../..')
    try {
        $result = & cargo test --locked --no-default-features --test windows_handoff -- --ignored --exact shared_install_and_zip
        $result | Write-Host
        if ($LASTEXITCODE -or !($result -match 'test result: ok\. 1 passed')) {
            throw 'The installed player and the ZIP did not share the receiver'
        }
    } finally { Pop-Location }
} finally {
    Remove-Item Env:\SPOTIRUST_QA_INSTALLED, Env:\SPOTIRUST_QA_EXTRACTED
}
if ([IO.File]::ReadAllText($settings) -cne $fixture) { throw 'Forwarding changed settings' }

# A hosted runner may have no Explorer tray. Check the actual resident process
# and quit event without assuming that a tray icon is visible.
$player = Start-Process -FilePath $exe -ArgumentList '--start-hidden' -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 5
if ($player.HasExited) { throw 'The resident player did not stay running' }
Invoke-SetupCheck $setup 'reinstall' $keep
if (!$player.WaitForExit(15000) -or $player.ExitCode -ne 0) { throw 'Resident player failed to exit' }
if (!(Select-String -LiteralPath "$env:RUNNER_TEMP\spotirust-reinstall.log" -SimpleMatch 'Spotirust requested a normal exit for replacement')) {
    throw 'No acknowledgement of the normal exit request'
}
Assert-Installation $version $digest
Assert-PlayerHandler
$after = Get-Content -LiteralPath $settings -Raw | ConvertFrom-Json
if ($after.device_name -ne 'QA Player' -or $after.spotirust_update_automatically -ne $false) {
    throw 'A preference was lost across the restart'
}
Write-Host 'PASS resident quit and preference retention'

$removers = @(Get-ChildItem -LiteralPath $app -Filter 'unins*.exe' -File)
if ($removers.Count -ne 1) { throw 'Expected a single uninstaller' }
Invoke-SetupCheck $removers[0].FullName 'uninstall' @()
if ((Test-Path -LiteralPath $exe) -or (Test-Path -LiteralPath $uninstall) -or
    [IO.File]::ReadAllText($personal) -cne 'preserve') {
    throw 'Unexpected removal result'
}
Assert-PreviousHandler
Write-Host 'PASS restored the typed handler, removed the player and preserved unrelated files'
