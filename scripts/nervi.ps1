<#
.SYNOPSIS
    Nervi dev launcher for Windows — the counterpart to scripts/nervi.sh.

.DESCRIPTION
    Explicit flags only, like the bash one: nothing here runs unless it was
    asked for by name. Written for Windows PowerShell 5.1, which every
    Windows 10 and 11 ships — requiring pwsh 7 would mean a second install
    before the first run.

    scripts/nervi.sh stays the launcher on macOS and Linux; it is bash,
    xcodebuild and tmux, none of which apply here.
#>
[CmdletBinding()]
param(
    [switch]$Help,
    [switch]$Build,
    [switch]$Run,
    [switch]$Install,
    [switch]$Uninstall,
    [switch]$Demo,
    [switch]$VerifyLoop,
    [switch]$VerifySurface,
    [switch]$Test,
    [string]$BinaryDirectory
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Root = Split-Path -Parent $PSScriptRoot
$Release = Join-Path $Root 'target\windows'
$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\Nervi'
$StartMenu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
$Aumid = 'Nervi.Surface'
$Ingest = 'http://127.0.0.1:17890'
$BinariesReady = $false

# The portable crates. nervi-tmux-surface is unix-only by design — tmux has no
# Windows port — so it is never named here.
$Crates = @('-p', 'nervi-platform', '-p', 'nervi-hub',
            '-p', 'nervi-surface-core', '-p', 'nervi-windows-surface')

function Show-Help {
    @'
Nervi (Windows)

  -Build           build the Rust hub and GPUI Windows tray application
  -Run             start the tray surface (build only when no binaries supplied)
  -Install         copy to %LOCALAPPDATA%\Programs\Nervi, Start Menu shortcut
  -Uninstall       remove all of the above, including the Run key
  -Demo            POST the demo fixture (the hub must already be up)
  -VerifyLoop      ingest contract end to end
  -VerifySurface   headless surface self-test against a real hub
  -BinaryDirectory use existing binaries from this folder (no Rust required)
  -Test            Rust hub and Windows surface tests
  -Help            this

Nothing runs without a flag.
'@ | Write-Host
}

function Invoke-Cargo {
    param([string[]]$Arguments)
    Push-Location $Root
    try {
        & cargo @Arguments
        if ($LASTEXITCODE -ne 0) { throw "cargo $($Arguments -join ' ') failed" }
    } finally {
        Pop-Location
    }
}

function Build-All {
    # Rust 1.98.1 can crash with ThinLTO when linking the MSVC desktop core.
    Invoke-Cargo @('--config', 'profile.release.lto=false', 'build', '--release', '--locked',
        '-p', 'nervi-hub', '-p', 'nervi-windows-surface', '--bin', 'nervi-hub', '--bin', 'nervi-windows-surface')
    $script:Release = Join-Path $Root 'target\windows'
    New-Item -ItemType Directory -Force -Path $Release | Out-Null
    $target = (& cargo metadata --format-version 1 --no-deps --manifest-path (Join-Path $Root 'Cargo.toml') | ConvertFrom-Json).target_directory
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
    foreach ($exe in @('nervi-hub.exe', 'nervi-windows-surface.exe')) {
        Copy-Item -LiteralPath (Join-Path (Join-Path $target 'release') $exe) -Destination $Release -Force
    }
    foreach ($file in @('scripts/nervi.ps1', 'fixtures/demo_snapshot.json')) {
        $dest = Join-Path $Release $file
        New-Item -ItemType Directory -Force -Path (Split-Path $dest) | Out-Null
        Copy-Item -LiteralPath (Join-Path $Root $file) -Destination $dest -Force
    }
    $script:BinariesReady = $true
}

function Prepare-Binaries {
    if ($script:BinariesReady) { return }
    if ($BinaryDirectory) {
        $script:Release = (Resolve-Path -LiteralPath $BinaryDirectory).Path
    } elseif ((Test-Path (Join-Path $Root 'nervi-hub.exe')) -and
              (Test-Path (Join-Path $Root 'nervi-windows-surface.exe'))) {
        # The CI download contains binaries beside the scripts folder.
        $script:Release = $Root
    } else {
        Build-All
        return
    }
    foreach ($exe in @('nervi-hub.exe', 'nervi-windows-surface.exe')) {
        if (-not (Test-Path -LiteralPath (Join-Path $Release $exe) -PathType Leaf)) {
            throw "Missing $exe in $Release. Download and extract the complete Nervi Windows package."
        }
    }
    $script:BinariesReady = $true
}

function Assert-InstallStopped {
    foreach ($name in @('nervi-hub', 'nervi-windows-surface')) {
        foreach ($process in @(Get-Process -Name $name -ErrorAction SilentlyContinue)) {
            if ($process.Path -and
                ([IO.Path]::GetDirectoryName($process.Path) -eq $InstallDir)) {
                throw 'Quit Nervi and other Nervi surfaces, stop the installed hub, then retry.'
            }
        }
    }
}

function Assert-VerifyIsolated {
    $client = New-Object System.Net.Sockets.TcpClient
    try {
        if ($client.ConnectAsync('127.0.0.1', 17890).Wait(500)) {
            throw 'Port 17890 is already in use. Use a machine with no running hub for verification.'
        }
    } catch [System.AggregateException] {
        # Connection refused: no existing hub to modify with the fixture.
    } finally {
        $client.Dispose()
    }
}

function Wait-Hub {
    param([int]$Seconds = 10)
    for ($i = 0; $i -lt ($Seconds * 10); $i++) {
        try {
            Invoke-RestMethod -Uri "$Ingest/v1/health" -TimeoutSec 1 | Out-Null
            return $true
        } catch {
            Start-Sleep -Milliseconds 100
        }
    }
    return $false
}

function Copy-NativePayload {
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    if ([IO.Path]::GetFullPath($Release) -ne [IO.Path]::GetFullPath($InstallDir)) {
        foreach ($exe in @('nervi-hub.exe', 'nervi-windows-surface.exe')) {
            Copy-Item -LiteralPath (Join-Path $Release $exe) -Destination $InstallDir -Force
        }
    }
}

function Install-Nervi {
    Prepare-Binaries
    Assert-InstallStopped
    Copy-NativePayload

    # A Start Menu entry for launching the installed surface. Notification
    # identity is registered separately below; WScript does not set an AUMID.
    New-Item -ItemType Directory -Force -Path $StartMenu | Out-Null
    $link = Join-Path $StartMenu 'Nervi.lnk'
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut($link)
    $shortcut.TargetPath = Join-Path $InstallDir 'nervi-windows-surface.exe'
    $shortcut.WorkingDirectory = $InstallDir
    $shortcut.Description = 'Nervi'
    $shortcut.Save()

    # DisplayName for the toast; the surface writes this too, idempotently.
    $key = "HKCU:\Software\Classes\AppUserModelId\$Aumid"
    New-Item -Path $key -Force | Out-Null
    Set-ItemProperty -Path $key -Name 'DisplayName' -Value 'Nervi'

    $protocol = 'HKCU:\Software\Classes\nervi'
    $command = '"{0}" "%1"' -f $shortcut.TargetPath
    New-Item -Path "$protocol\shell\open\command" -Force | Out-Null
    Set-Item -LiteralPath $protocol -Value 'URL:Nervi'
    Set-ItemProperty -LiteralPath $protocol -Name 'URL Protocol' -Value ''
    Set-Item -LiteralPath "$protocol\shell\open\command" -Value $command
    $companion = @{
        plugin = 'app.nervi.cordis'
        executable = 'nervi-hub.exe'
        settingsFields = @('statusColors','panelColumns','ribbonLengthScale','ribbonThickness','hideWhenIdle',
            'animationsEnabled','respectSystemReduceMotion','ribbonMotionStyle','ribbonRootsOnly','panelGroupMode',
            'panelMemberVisibility','notifyRequired','notifyUrgent','notifyFailure','notifyUnresponsive',
            'notifyLongSuccess','notifyTurnComplete','notificationsPaused','notificationsPausedUntil',
            'notificationSoundEnabled','longTaskSuccessThresholdSeconds','dndEnabled','dndStartMinutes',
            'dndEndMinutes','mutedProducerIds','mutedProjectIds')
    }
    [IO.File]::WriteAllText([IO.Path]::ChangeExtension($shortcut.TargetPath, 'cordis.json'),
        ($companion | ConvertTo-Json), (New-Object Text.UTF8Encoding($false)))

    Write-Host "Installed to $InstallDir"
    Write-Host "Shortcut: $link"
    Write-Host ''
    Write-Host 'Windows 11 hides new tray icons in the overflow by default —'
    Write-Host 'drag it out of the chevron to keep it visible.'
}

function Uninstall-Nervi {
    Assert-InstallStopped
    $protocol = 'HKCU:\Software\Classes\nervi'
    $handler = Get-Item -LiteralPath "$protocol\shell\open\command" -ErrorAction SilentlyContinue
    $expected = '"{0}" "%1"' -f (Join-Path $InstallDir 'nervi-windows-surface.exe')
    if ($handler -and $handler.GetValue('') -eq $expected) {
        Remove-Item -LiteralPath $protocol -Recurse -Force
    }
    foreach ($path in @((Join-Path $StartMenu 'Nervi.lnk'),
                        "HKCU:\Software\Classes\AppUserModelId\$Aumid",
                        $InstallDir)) {
        if (Test-Path -LiteralPath $path) {
            Remove-Item -LiteralPath $path -Recurse -Force
        }
    }
    $runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    if (Get-ItemProperty -Path $runKey -Name 'Nervi' -ErrorAction SilentlyContinue) {
        Remove-ItemProperty -Path $runKey -Name 'Nervi' -Force
    }
    Write-Host 'Removed the binaries, the shortcut, the AUMID and the Run key. Preferences were kept.'
}

function Invoke-Demo {
    $fixture = Join-Path $Root 'fixtures\demo_snapshot.json'
    $body = Get-Content $fixture -Raw
    Invoke-RestMethod -Uri "$Ingest/v1/snapshot" -Method Post `
        -ContentType 'application/json' -Body $body | ConvertTo-Json -Depth 6
}

function Invoke-VerifyLoop {
    Prepare-Binaries
    Assert-VerifyIsolated
    $hub = Start-Process (Join-Path $Release 'nervi-hub.exe') -ArgumentList 'serve' `
        -PassThru -WindowStyle Hidden
    try {
        if (-not (Wait-Hub)) { throw 'the hub never answered /v1/health' }

        $fixture = Join-Path $Root 'fixtures\demo_snapshot.json'
        Invoke-RestMethod -Uri "$Ingest/v1/snapshot" -Method Post `
            -ContentType 'application/json' -Body (Get-Content $fixture -Raw) | Out-Null

        $jobs = Invoke-RestMethod -Uri "$Ingest/v1/jobs"
        $jobs = @($jobs)
        if ($jobs.Count -lt 1) { throw 'the hub accepted a snapshot and listed no jobs' }

        # An unknown route must be a 404, not a body — the same thing the
        # surface's own transport test asserts.
        try {
            Invoke-RestMethod -Uri "$Ingest/v1/nope" -TimeoutSec 2 | Out-Null
            throw 'an unknown route answered instead of 404'
        } catch {
            if (-not $_.Exception.Response) { throw }
            $code = [int]$_.Exception.Response.StatusCode
            if ($code -ne 404) { throw "unknown route answered $code" }
        }

        Write-Host "ALL OK — $($jobs.Count) job(s) through the loop"
    } finally {
        Stop-Process -Id $hub.Id -Force -ErrorAction SilentlyContinue
    }
}

function Start-Surface {
    param([string]$Directory, [string]$Argument = '')
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = Join-Path $Directory 'nervi-windows-surface.exe'
    $info.WorkingDirectory = $Directory
    $info.Arguments = $Argument
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    return [System.Diagnostics.Process]::Start($info)
}

function Invoke-VerifySurface {
    Prepare-Binaries
    Assert-VerifyIsolated
    $surface = $null
    $second = $null
    $hub = Start-Process (Join-Path $Release 'nervi-hub.exe') -ArgumentList 'serve' `
        -PassThru -WindowStyle Hidden
    try {
        if (-not (Wait-Hub)) { throw 'the hub never answered /v1/health' }
        Invoke-RestMethod -Uri "$Ingest/v1/snapshot" -Method Post `
            -ContentType 'application/json' `
            -Body (Get-Content (Join-Path $Root 'fixtures\demo_snapshot.json') -Raw) | Out-Null

        # The surface's own tests already cover the icon and the tooltip; what
        # only a real Windows box can add is that the binary starts, takes its
        # lock, and holds a stream against a live hub.
        $surface = Start-Surface $Release
        $deadline = [DateTime]::UtcNow.AddSeconds(20)
        do {
            $surface.Refresh()
            if ($surface.HasExited) { throw "the surface exited with $($surface.ExitCode)" }
            $health = Invoke-RestMethod -Uri "$Ingest/v1/health"
            if ($surface.MainWindowTitle -eq 'Nervi' -and $health.watchers -eq 1) { break }
            Start-Sleep -Milliseconds 100
        } while ([DateTime]::UtcNow -lt $deadline)
        if ($surface.MainWindowTitle -ne 'Nervi' -or $health.watchers -ne 1) {
            throw 'The GPUI panel did not open with a single hub subscription.'
        }
        if (-not $surface.CloseMainWindow()) { throw 'Could not close the GPUI panel.' }
        $deadline = [DateTime]::UtcNow.AddSeconds(5)
        do {
            Start-Sleep -Milliseconds 100
            $surface.Refresh()
        } while (-not $surface.HasExited -and $surface.MainWindowTitle -eq 'Nervi' -and [DateTime]::UtcNow -lt $deadline)
        if ($surface.HasExited -or $surface.MainWindowTitle -eq 'Nervi') { throw 'Closing the panel did not leave the tray running.' }

        # A second copy must stand down rather than take a second stream.
        $second = Start-Surface $Release
        if (-not $second.WaitForExit(10000)) { throw 'the second instance did not stand down within 10 seconds' }
        if ($second.ExitCode -ne 0) { throw "the second instance exited $($second.ExitCode)" }
        $deadline = [DateTime]::UtcNow.AddSeconds(10)
        do {
            $surface.Refresh()
            if ($surface.HasExited) { throw 'the second instance killed the first' }
            if ($surface.MainWindowTitle -eq 'Nervi') { break }
            Start-Sleep -Milliseconds 100
        } while ([DateTime]::UtcNow -lt $deadline)
        if ($surface.MainWindowTitle -ne 'Nervi') { throw 'The second launch did not reopen the GPUI panel.' }
        $health = Invoke-RestMethod -Uri "$Ingest/v1/health"
        if ($health.watchers -ne 1) { throw 'the second instance opened an extra stream' }

        $settings = Start-Surface $Release 'nervi://settings'
        if (-not $settings.WaitForExit(10000) -or $settings.ExitCode -ne 0) { throw 'The settings link did not reach the running surface.' }
        $deadline = [DateTime]::UtcNow.AddSeconds(10)
        do {
            $surface.Refresh()
            if ($surface.MainWindowTitle -eq 'Nervi Settings') { break }
            Start-Sleep -Milliseconds 100
        } while ([DateTime]::UtcNow -lt $deadline)
        if ($surface.MainWindowTitle -ne 'Nervi Settings') { throw 'The settings link did not open GPUI Settings.' }

        Stop-Process -Id $surface.Id -Force
        Write-Host 'ALL OK — GPUI panel closes to tray and reopens on second launch with one hub subscription'
    } finally {
        foreach ($process in @($second, $surface)) {
            if ($null -ne $process -and -not $process.HasExited) {
                Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
            }
        }
        Stop-Process -Id $hub.Id -Force -ErrorAction SilentlyContinue
    }
}

if ($Help -or -not ($Build -or $Run -or $Install -or $Uninstall -or $Demo -or
                    $VerifyLoop -or $VerifySurface -or $Test)) {
    Show-Help
    return
}

if ($Uninstall -and ($Install -or $Run -or $Build -or $VerifyLoop -or $VerifySurface)) {
    throw '-Uninstall must run separately from installation, launch and verification.'
}

if ($Build)         { Build-All }
if ($Test) {
    Invoke-Cargo (@('test') + $Crates)
}
if ($Install)       { Install-Nervi }
if ($Uninstall)     { Uninstall-Nervi }
if ($Demo)          { Invoke-Demo }
if ($VerifyLoop)    { Invoke-VerifyLoop }
if ($VerifySurface) { Invoke-VerifySurface }
if ($Run) {
    Prepare-Binaries
    $runDirectory = if ($Install) { $InstallDir } else { $Release }
    (Start-Surface $runDirectory).Dispose()
}
