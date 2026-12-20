<#
.SYNOPSIS
Build Spotirust and the Windows installer with an optional public PKCE registration.
.DESCRIPTION
Use -PublicClientId only for an app registered for this distribution.
The value ships in the executable. Never pass a Client Secret or an access token.
Register http://127.0.0.1:8989/login. An existing personal Client ID takes priority.
Without this parameter new users see the setup assistant. This script never reads
user settings, signs in, installs software, or changes Windows associations.
#>
[CmdletBinding()]
param(
    [ValidatePattern('^[0-9A-Fa-f]{32}\z')]
    [string] $PublicClientId,
    [string] $OutputDirectory,
    [string] $Compiler = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
)

$ErrorActionPreference = 'Stop'

# Run only against the installer just compiled from this checkout. Its
# verification mode extracts the payload to Inno's temporary folder and
# cancels before the wizard can install files or change user settings.
function Test-SpotirustInstaller {
    param([string] $Setup, [hashtable] $Expected)

    $log = [IO.Path]::GetTempFileName()
    try {
        $arguments = @('/SPOTIRUSTVERIFY=1', '/SP-', '/LANG=english',
                       '/NOCLOSEAPPLICATIONS', '/NORESTART', ('/LOG="' + $log + '"'))
        $process = Start-Process -FilePath $Setup -ArgumentList $arguments -WindowStyle Hidden -PassThru
        if (!$process.WaitForExit(90000)) { throw 'Setup payload verification timed out.' }
        # InitializeSetup returns False, so success requires both Inno's
        # initialization cancellation code and a complete set of digests.
        if ($process.ExitCode -ne 1) { throw "Unexpected Setup exit code $($process.ExitCode)." }
        $lines = @(Get-Content -LiteralPath $log -Encoding UTF8)
        foreach ($name in $Expected.Keys) {
            $marker = [regex]::Escape("Spotirust payload $name $($Expected[$name])")
            if (@($lines -match ("\s" + $marker + '$')).Count -ne 1) {
                throw "Incorrect or missing installer payload for $name."
            }
        }
    } finally {
        Remove-Item -LiteralPath $log -Force
    }
}

function Test-SpotirustArchive {
    param([string] $Archive, [hashtable] $Expected)

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($Archive)
    try {
        $remaining = $Expected.Clone()
        foreach ($entry in $zip.Entries) {
            $name = $entry.FullName
            if ($remaining.Keys -cnotcontains $name) {
                throw "Unexpected or duplicate ZIP entry $name."
            }
            $stream = $entry.Open()
            try {
                $actual = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash
                if ($actual -ne $remaining[$name]) { throw "ZIP payload differs for $name." }
            } finally {
                $stream.Dispose()
            }
            $remaining.Remove($name)
        }
        if ($remaining.Count) { throw "Missing ZIP entries: $($remaining.Keys -join ', ')" }
    } finally {
        $zip.Dispose()
    }
}

$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path
if (!$OutputDirectory) { $OutputDirectory = Join-Path $root 'dist' }
$destination = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory)
if (!(Test-Path -LiteralPath $Compiler -PathType Leaf)) {
    throw 'Set -Compiler to your Inno Setup 6 ISCC.exe path.'
}
$Compiler = (Resolve-Path -LiteralPath $Compiler).Path
$previousId = $env:SPOTIRUST_CLIENT_ID
Push-Location -LiteralPath $root
try {
    if ($PublicClientId) {
        $env:SPOTIRUST_CLIENT_ID = $PublicClientId
        Write-Output 'Using the supplied public Spotify app registration.'
    } else {
        $env:SPOTIRUST_CLIENT_ID = $null
        Write-Output 'Using per-user registration.'
    }
    # Populate the offline notice check's cache on fresh Windows runners.
    # Reject stale notices before compiling the optimized player.
    & cargo metadata --format-version 1 --no-default-features --locked --filter-platform x86_64-pc-windows-msvc > $null
    if ($LASTEXITCODE) { throw 'Cargo metadata failed.' }
    # Changes to asset licenses and attribution can leave Cargo.lock untouched.
    $notices = Join-Path $root 'THIRD-PARTY-NOTICES.txt'
    & python -X utf8 (Join-Path $PSScriptRoot 'notices.py') --check
    if ($LASTEXITCODE) { throw 'Third-party notice verification failed. Packaging stopped.' }
    $verifiedNotices = (Get-FileHash -LiteralPath $notices).Hash
    $verifiedLock = (Get-FileHash -LiteralPath 'Cargo.lock').Hash
    # The Inno script reads this exact Cargo output. Override alternate
    # target directories explicitly so Setup cannot pick up a stale binary.
    & cargo build --release --no-default-features --locked --target-dir (Join-Path $root 'target')
    if ($LASTEXITCODE) { throw 'Cargo build failed.' }
    if ((Get-FileHash -LiteralPath $notices).Hash -ne $verifiedNotices -or
        (Get-FileHash -LiteralPath 'Cargo.lock').Hash -ne $verifiedLock) {
        throw 'Notices or dependency lock changed during compilation. Run packaging again.'
    }
    $binary = Join-Path $root 'target\release\spotifast.exe'
    $null = New-Item -ItemType Directory -Force -Path $destination
    & $Compiler '/Qp' "/O$destination" (Join-Path $PSScriptRoot 'spotirust.iss')
    if ($LASTEXITCODE) { throw 'Installer build failed.' }
    $portable = Join-Path $destination 'Spotirust.exe'
    Copy-Item -LiteralPath $binary -Destination $portable
    if ((Get-FileHash -LiteralPath $portable).Hash -ne (Get-FileHash -LiteralPath $binary).Hash) {
        throw 'Portable copy failed verification.'
    }
    $license = Join-Path $destination 'LICENSE.txt'
    $credits = Join-Path $destination 'THIRD-PARTY-NOTICES.txt'
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination $license
    Copy-Item -LiteralPath $notices -Destination $credits
    $archive = Join-Path $destination 'Spotirust-Portable.zip'
    Compress-Archive -LiteralPath @($portable, $license, $credits) -DestinationPath $archive -Force
    $setup = Join-Path $destination 'Spotirust-Setup.exe'
    $expected = @{
        'Spotirust.exe' = (Get-FileHash -LiteralPath $binary).Hash
        'LICENSE.txt' = (Get-FileHash -LiteralPath (Join-Path $root 'LICENSE')).Hash
        'THIRD-PARTY-NOTICES.txt' = (Get-FileHash -LiteralPath $notices).Hash
    }
    Test-SpotirustArchive -Archive $archive -Expected $expected
    $expected['spotirust-installer.txt'] = (Get-FileHash -LiteralPath (Join-Path $PSScriptRoot 'spotirust-installer.txt')).Hash
    $expected['spotifast.ico'] = (Get-FileHash -LiteralPath (Join-Path $PSScriptRoot 'spotifast.ico')).Hash
    Test-SpotirustInstaller -Setup $setup -Expected $expected
    Write-Output 'Verified installer and ZIP contents against the build.'
    $files = @($portable, $archive, $setup)
    $checksums = foreach ($file in $files) {
        $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $([IO.Path]::GetFileName($file))"
    }
    [IO.File]::WriteAllLines((Join-Path $destination 'Spotirust-SHA256.txt'), [string[]]$checksums, [Text.UTF8Encoding]::new($false))
    $checksums
} finally {
    $env:SPOTIRUST_CLIENT_ID = $previousId
    Pop-Location
}
