# Fast Windows dev build + sign + hot-swap deploy script.
# Examples:
#   .\scripts\windows\deploy.ps1                        # fast debug build, sign & install lekhani_tsf.dll
#   .\scripts\windows\deploy.ps1 -Profile release       # optimized release TSF build
#   .\scripts\windows\deploy.ps1 -Target all -RestartGui

param(
    [ValidateSet('debug', 'release')][string]$Profile = 'debug',
    [ValidateSet('tsf', 'gui', 'all')][string]$Target = 'tsf',
    [switch]$NoSign,
    [switch]$RestartGui,
    [switch]$CleanOld
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'common.ps1')

Push-Location $script:LekhaniRepoRoot
try {
    $cargoArgs = @('build')
    if ($Profile -eq 'release') { $cargoArgs += '--release' }

    $packages = @()
    switch ($Target) {
        'tsf' { $packages = @('lekhani-tsf') }
        'gui' { $packages = @('lekhani-gui') }
        'all' { $packages = @('lekhani-tsf', 'lekhani-gui', 'lekhani-settings-app', 'lekhani-cli') }
    }
    foreach ($p in $packages) {
        $cargoArgs += @('-p', $p)
    }

    Write-Host "[build] cargo $($cargoArgs -join ' ')"
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)" }

    $outDir = Join-Path $script:LekhaniRepoRoot "target\$Profile"

    if ($Target -eq 'tsf' -or $Target -eq 'all') {
        $dll = Join-Path $outDir 'lekhani_tsf.dll'
        if (-not $NoSign) { Sign-LekhaniFile -Path $dll }
        Install-LockedDll -Source $dll -Destination (Join-Path $script:LekhaniInstallDir 'lekhani_tsf.dll')
    }

    if ($Target -eq 'gui' -or $Target -eq 'all') {
        $guiExe = Join-Path $outDir 'lekhani-gui.exe'
        if (-not $NoSign) { Sign-LekhaniFile -Path $guiExe }
        Get-Process -Name 'lekhani-gui' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 300
        Copy-Item -Path $guiExe -Destination (Join-Path $script:LekhaniInstallDir 'lekhani-gui.exe') -Force
        Write-Host "[install] Updated lekhani-gui.exe"
    }

    if ($Target -eq 'all') {
        foreach ($exeName in @('lekhani-settings.exe', 'lekhani.exe')) {
            $exePath = Join-Path $outDir $exeName
            if (-not $NoSign) { Sign-LekhaniFile -Path $exePath }
            Copy-Item -Path $exePath -Destination (Join-Path $script:LekhaniInstallDir $exeName) -Force
            Write-Host "[install] Updated $exeName"
        }
    }

    if ($CleanOld) { Remove-StaleOldDlls }

    if ($RestartGui) {
        Get-Process -Name 'lekhani-gui' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 300
        $installedGui = Join-Path $script:LekhaniInstallDir 'lekhani-gui.exe'
        $proc = Start-Process -FilePath $installedGui -PassThru
        Write-Host "[run] Started lekhani-gui.exe (PID $($proc.Id))"
    }

    Warn-ConflictingImes
    Write-Host "[done] Note: reopen target apps (e.g. Word) so they load the updated lekhani_tsf.dll."
} finally {
    Pop-Location
}
