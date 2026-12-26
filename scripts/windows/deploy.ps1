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
    $installDir = if ($Profile -eq 'debug') {
        Join-Path $env:LOCALAPPDATA 'Programs\Lekhani-Dev'
    } else {
        $script:LekhaniInstallDir
    }
    New-Item -ItemType Directory -Path $installDir -Force | Out-Null
    Write-Host "[dir] Install target ($Profile): $installDir"

    if ($Target -eq 'tsf' -or $Target -eq 'all') {
        $dll = Join-Path $outDir 'lekhani_tsf.dll'
        if (-not $NoSign) { Sign-LekhaniFile -Path $dll }
        $destDll = Join-Path $installDir 'lekhani_tsf.dll'
        Install-LockedDll -Source $dll -Destination $destDll
        if ($Profile -eq 'debug') {
            $reg = Start-Process -FilePath 'regsvr32.exe' -ArgumentList @('/s', "`"$destDll`"") -Wait -PassThru
            Write-Host "[register] regsvr32 /s $destDll (exit $($reg.ExitCode))"
        }
    }

    if ($Target -eq 'gui' -or $Target -eq 'all') {
        $guiExe = Join-Path $outDir 'lekhani-gui.exe'
        if (-not $NoSign) { Sign-LekhaniFile -Path $guiExe }
        Get-Process -Name 'lekhani-gui' -ErrorAction SilentlyContinue |
            Where-Object { $_.Path -and $_.Path.StartsWith($installDir, [System.StringComparison]::OrdinalIgnoreCase) } |
            Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 300
        Copy-Item -Path $guiExe -Destination (Join-Path $installDir 'lekhani-gui.exe') -Force
        Write-Host "[install] Updated lekhani-gui.exe"
    }

    if ($Target -eq 'all') {
        foreach ($exeName in @('lekhani-settings.exe', 'lekhani.exe')) {
            $exePath = Join-Path $outDir $exeName
            if (-not $NoSign) { Sign-LekhaniFile -Path $exePath }
            Copy-Item -Path $exePath -Destination (Join-Path $installDir $exeName) -Force
            Write-Host "[install] Updated $exeName"
        }

        $srcDict = Join-Path $script:LekhaniRepoRoot 'data\dictionaries'
        $dstDict = Join-Path $installDir 'data\dictionaries'
        if (Test-Path $srcDict) {
            New-Item -ItemType Directory -Force -Path $dstDict | Out-Null
            $copied = 0
            $skipped = 0
            $locked = @()
            Get-ChildItem -File $srcDict | Where-Object {
                $_.Name -notin @('dictionary.json', 'phonetic_overrides.json')
            } | ForEach-Object {
                $targetPath = Join-Path $dstDict $_.Name
                if ((Test-Path $targetPath) -and ((Get-FileHash $_.FullName -Algorithm SHA256).Hash -eq (Get-FileHash $targetPath -Algorithm SHA256).Hash)) {
                    $skipped++
                    return
                }
                try {
                    Copy-Item -Path $_.FullName -Destination $targetPath -Force -ErrorAction Stop
                    $copied++
                } catch {
                    $locked += $_.Name
                }
            }
            Write-Host "[install] Synced runtime models to $dstDict (updated=$copied, unchanged=$skipped)"
            if ($locked.Count -gt 0) {
                Write-Warning "[install] Skipped mmap-locked model files (close host apps & rerun): $($locked -join ', ')"
            }
        }
    }

    if ($CleanOld) { Remove-StaleOldDlls }

    if ($RestartGui) {
        Get-Process -Name 'lekhani-gui' -ErrorAction SilentlyContinue |
            Where-Object { $_.Path -and $_.Path.StartsWith($installDir, [System.StringComparison]::OrdinalIgnoreCase) } |
            Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 300
        $installedGui = Join-Path $installDir 'lekhani-gui.exe'
        $proc = Start-Process -FilePath $installedGui -PassThru
        Write-Host "[run] Started lekhani-gui.exe (PID $($proc.Id))"
    }

    Warn-ConflictingImes
    Write-Host "[done] Note: reopen target apps (e.g. Word) so they load the updated lekhani_tsf.dll."
} finally {
    Pop-Location
}
