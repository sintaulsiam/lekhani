# Automated live Windows TSF smoke test across WinForms RichTextBox, Notepad, and Microsoft Word.
# Examples:
#   .\scripts\windows\test-tsf.ps1
#   .\scripts\windows\test-tsf.ps1 -Apps rtb,notepad

param(
    [string[]]$Apps = @('rtb', 'notepad', 'word')
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'common.ps1')
Ensure-LekhaniWinTestType
Warn-ConflictingImes

$keys = @(0x41, 0x4D, 0x49, 0x20, 0x42, 0x41, 0x4E, 0x47, 0x4C, 0x41, 0x20) # "ami bangla "
$results = @()

function Test-BengaliResult {
    param([string]$App, [string]$Text)
    $clean = $Text -replace "`r|`n", ''
    $hasBn = $clean -match '[\u0980-\u09FF]'
    $hasRawAscii = $clean -match '[a-z]'
    $ok = $hasBn -and (-not $hasRawAscii)
    $status = if ($ok) { 'PASS' } else { 'FAIL' }
    Write-Host ("[{0}] {1,-8} -> '{2}'" -f $status, $App, $clean)
    return [pscustomobject]@{ App = $App; Status = $status; Text = $clean }
}

function Invoke-RtbTest {
    $f = New-Object System.Windows.Forms.Form
    $f.Text = 'Lekhani TSF Smoke Test'
    $f.Width = 420
    $f.Height = 200
    $f.StartPosition = 'CenterScreen'
    $f.TopMost = $true
    $rtb = New-Object System.Windows.Forms.RichTextBox
    $rtb.Dock = 'Fill'
    $rtb.Font = New-Object System.Drawing.Font('Segoe UI', 16)
    $f.Controls.Add($rtb)

    $script:rtbText = ''
    $script:rtbStep = 0
    $timer = New-Object System.Windows.Forms.Timer
    $timer.Interval = 250
    $timer.Add_Tick({
        $script:rtbStep++
        if ($script:rtbStep -eq 1) {
            $pt = $rtb.PointToScreen((New-Object System.Drawing.Point(50, 50)))
            [LekhaniWinTest]::ClickAt($pt.X, $pt.Y)
            [System.Windows.Forms.Application]::DoEvents()
            [LekhaniWinTest]::ActivateLekhani($true) | Out-Null
        } elseif ($script:rtbStep -eq 2) {
            $timer.Stop()
            foreach ($vk in $keys) {
                [LekhaniWinTest]::TapKey([uint16]$vk) | Out-Null
                [System.Windows.Forms.Application]::DoEvents()
                Start-Sleep -Milliseconds 60
                [System.Windows.Forms.Application]::DoEvents()
            }
            Start-Sleep -Milliseconds 150
            [System.Windows.Forms.Application]::DoEvents()
            $script:rtbText = $rtb.Text
            [LekhaniWinTest]::ActivateLekhani($false) | Out-Null
            $f.Close()
        }
    })
    $timer.Start()
    [System.Windows.Forms.Application]::Run($f) | Out-Null
    return (Test-BengaliResult -App 'rtb' -Text $script:rtbText)
}

function Invoke-NotepadTest {
    $tmpFile = Join-Path $env:TEMP ('lekhani_np_test_' + [guid]::NewGuid().ToString('N').Substring(0, 8) + '.txt')
    [IO.File]::WriteAllText($tmpFile, '')
    Start-Process notepad.exe -ArgumentList "`"$tmpFile`""
    Start-Sleep -Milliseconds 1600
    $p = Get-Process -Name Notepad -ErrorAction SilentlyContinue |
        Where-Object { $_.MainWindowHandle -ne 0 } |
        Sort-Object StartTime -Descending |
        Select-Object -First 1
    if (-not $p) {
        Remove-Item $tmpFile -Force -ErrorAction SilentlyContinue
        return [pscustomobject]@{ App = 'notepad'; Status = 'FAIL'; Text = '(window not found)' }
    }
    $hwnd = $p.MainWindowHandle
    [LekhaniWinTest]::AltFocus($hwnd)
    Start-Sleep -Milliseconds 250
    $edit = [LekhaniWinTest]::FindChildByClass($hwnd, [string[]]@('RichEditD2DPT', 'Edit'))
    if ($edit -eq [IntPtr]::Zero) {
        Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
        Remove-Item $tmpFile -Force -ErrorAction SilentlyContinue
        return [pscustomobject]@{ App = 'notepad'; Status = 'FAIL'; Text = '(edit control not found)' }
    }
    $rc = New-Object LekhaniWinTest+RECT
    [LekhaniWinTest]::GetWindowRect($edit, [ref]$rc) | Out-Null
    [LekhaniWinTest]::ClickAt($rc.Left + 80, $rc.Top + 80)
    Start-Sleep -Milliseconds 150
    [LekhaniWinTest]::TapKey(0x1B) | Out-Null # dismiss any Alt KeyTip
    Start-Sleep -Milliseconds 150

    [LekhaniWinTest]::ActivateLekhani($true) | Out-Null
    Start-Sleep -Milliseconds 350
    foreach ($vk in $keys) {
        [LekhaniWinTest]::TapKey([uint16]$vk) | Out-Null
        Start-Sleep -Milliseconds 100
    }
    Start-Sleep -Milliseconds 250
    [LekhaniWinTest]::ActivateLekhani($false) | Out-Null
    Start-Sleep -Milliseconds 300

    # Save with Ctrl+S and read exact UTF-8 text from the temp file.
    [LekhaniWinTest]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero)
    [LekhaniWinTest]::TapKey(0x53) | Out-Null
    [LekhaniWinTest]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 500
    $tail = [IO.File]::ReadAllText($tmpFile, [Text.Encoding]::UTF8)

    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 150
    Remove-Item $tmpFile -Force -ErrorAction SilentlyContinue
    return (Test-BengaliResult -App 'notepad' -Text $tail)
}

function Invoke-WordTest {
    $wordApp = New-Object -ComObject Word.Application
    $wordApp.Visible = $true
    $doc = $wordApp.Documents.Add()
    $wordApp.Activate()
    Start-Sleep -Milliseconds 900
    $wordProc = Get-Process -Name WINWORD | Sort-Object StartTime -Descending | Select-Object -First 1
    $hwnd = $wordProc.MainWindowHandle
    $wwg = [LekhaniWinTest]::FindChildByClass($hwnd, [string[]]@('_WwG'))

    [LekhaniWinTest]::AltFocus($hwnd)
    Start-Sleep -Milliseconds 300
    $rc = New-Object LekhaniWinTest+RECT
    [LekhaniWinTest]::GetWindowRect($wwg, [ref]$rc) | Out-Null
    [LekhaniWinTest]::ClickAt([int](($rc.Left + $rc.Right) / 2), [int](($rc.Top + $rc.Bottom) / 2))
    Start-Sleep -Milliseconds 250
    [LekhaniWinTest]::TapKey(0x1B) | Out-Null # dismiss Alt KeyTips
    Start-Sleep -Milliseconds 150

    # 1. Bengali typing
    [LekhaniWinTest]::ActivateLekhani($true) | Out-Null
    Start-Sleep -Milliseconds 350
    foreach ($vk in $keys) {
        [LekhaniWinTest]::TapKey([uint16]$vk) | Out-Null
        Start-Sleep -Milliseconds 110
    }
    Start-Sleep -Milliseconds 250
    $bnText = $doc.Content.Text
    $resBn = Test-BengaliResult -App 'word' -Text $bnText

    # 2. Switch back to English and verify ASCII 'ok'
    [LekhaniWinTest]::ActivateLekhani($false) | Out-Null
    [LekhaniWinTest]::PostMessageW($wwg, 0x0050, [IntPtr]::Zero, [IntPtr]0x04090409) | Out-Null
    Start-Sleep -Milliseconds 350
    [uint32]$wproc = 0
    $wtid = [LekhaniWinTest]::GetWindowThreadProcessId($wwg, [ref]$wproc)
    Write-Host ("[info] word-en HKL=0x{0:X}" -f [LekhaniWinTest]::GetKeyboardLayout($wtid).ToInt64())
    foreach ($vk in @(0x4F, 0x4B)) {
        [LekhaniWinTest]::TapKey([uint16]$vk) | Out-Null
        Start-Sleep -Milliseconds 90
    }
    Start-Sleep -Milliseconds 250
    $afterEn = ($doc.Content.Text -replace "`r|`n", '')
    $enOk = $afterEn.EndsWith('ok')
    $enStatus = if ($enOk) { 'PASS' } else { 'FAIL' }
    Write-Host ("[{0}] {1,-8} -> '{2}'" -f $enStatus, 'word-en', $afterEn)
    $resEn = [pscustomobject]@{ App = 'word-en'; Status = $enStatus; Text = $afterEn }

    $save = 0
    $doc.Close([ref]$save)
    if ($wordApp.Documents.Count -eq 0) { $wordApp.Quit([ref]$save) }
    return @($resBn, $resEn)
}

foreach ($raw in ($Apps -join ',' -split ',')) {
    $app = $raw.Trim().ToLowerInvariant()
    if (-not $app) { continue }
    switch ($app) {
        'rtb'     { $results += Invoke-RtbTest }
        'notepad' { $results += Invoke-NotepadTest }
        'word'    { $results += Invoke-WordTest }
        default   { throw "Unknown app '$app'. Valid values: rtb, notepad, word" }
    }
}

Write-Host "`n=== TSF Smoke Test Summary ==="
$results | Format-Table -AutoSize
$failed = $results | Where-Object { $_.Status -ne 'PASS' }
if ($failed) { exit 1 }
