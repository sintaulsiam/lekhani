# Builds, signs, and verifies the Lekhani Windows Inno Setup installer.
# Examples:
#   .\scripts\windows\package.ps1
#   .\scripts\windows\package.ps1 -SkipBuild

param(
    [switch]$SkipBuild,
    [switch]$NoSign
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'common.ps1')

Push-Location $script:LekhaniRepoRoot
try {
    if (-not (Test-Path $script:LekhaniIsccPath)) {
        throw "Inno Setup compiler not found at '$($script:LekhaniIsccPath)'."
    }

    if (-not $SkipBuild) {
        Write-Host "[build] Building release Windows binaries..."
        & cargo build --release -p lekhani-gui -p lekhani-settings-app -p lekhani-cli -p lekhani-tsf
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)" }
    }

    $shipped = @(
        'target\release\lekhani-gui.exe',
        'target\release\lekhani-settings.exe',
        'target\release\lekhani.exe',
        'target\release\lekhani_tsf.dll'
    )

    foreach ($rel in $shipped) {
        if (-not (Test-Path $rel)) { throw "Missing artifact: $rel" }
        if (-not $NoSign) { Sign-LekhaniFile -Path $rel }
    }

    Write-Host "[package] Running ISCC on $($script:LekhaniIssPath)..."
    & $script:LekhaniIsccPath $script:LekhaniIssPath
    if ($LASTEXITCODE -ne 0) { throw "ISCC failed (exit $LASTEXITCODE)" }

    if (-not $NoSign) { Sign-LekhaniFile -Path $script:LekhaniInstaller }

    Write-Host "`n=== Shipped Signatures ==="
    foreach ($file in ($shipped + @($script:LekhaniInstaller))) {
        $s = Get-AuthenticodeSignature $file
        $fi = Get-Item $file
        Write-Host ("{0,-38} | {1,-8} | {2,12:N0} bytes" -f $file, $s.Status, $fi.Length)
    }
    $instItem = Get-Item $script:LekhaniInstaller
    Write-Host ("`nInstaller: {0} ({1:N2} MB)" -f $instItem.FullName, ($instItem.Length / 1MB))
} finally {
    Pop-Location
}
