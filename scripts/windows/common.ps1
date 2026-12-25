# Shared helpers for Lekhani Windows development, packaging, and testing scripts.
# Compatible with Windows PowerShell 5.1+.

$script:LekhaniRepoRoot   = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$script:LekhaniInstallDir = Join-Path $env:LOCALAPPDATA 'Programs\Lekhani'
$script:LekhaniCertSubject = 'CN=Lekhani Local Code Signing, O=Lekhani'
$script:LekhaniIsccPath   = Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'
$script:LekhaniIssPath    = Join-Path $script:LekhaniRepoRoot 'packaging\windows\lekhani.iss'
$script:LekhaniInstaller  = Join-Path $script:LekhaniRepoRoot 'dist\Lekhani-v1.2.0-Setup.exe'

function Get-LekhaniSigningCert {
    $cert = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert -ErrorAction SilentlyContinue |
        Where-Object { $_.Subject -eq $script:LekhaniCertSubject } |
        Select-Object -First 1
    if (-not $cert) {
        throw "Code-signing certificate '$($script:LekhaniCertSubject)' not found in Cert:\CurrentUser\My."
    }
    return $cert
}

function Sign-LekhaniFile {
    param([Parameter(Mandatory)][string]$Path)
    $cert = Get-LekhaniSigningCert
    $sig = Set-AuthenticodeSignature -FilePath $Path -Certificate $cert -HashAlgorithm SHA256
    if ($sig.Status -ne 'Valid') {
        throw "Failed to sign '$Path': $($sig.Status) - $($sig.StatusMessage)"
    }
    Write-Host "[sign] Valid: $Path"
}

function Install-LockedDll {
    param(
        [Parameter(Mandatory)][string]$Source,
        [Parameter(Mandatory)][string]$Destination
    )
    $destDir = Split-Path -Parent $Destination
    if (-not (Test-Path $destDir)) {
        New-Item -ItemType Directory -Path $destDir -Force | Out-Null
    }
    try {
        Copy-Item -Path $Source -Destination $Destination -Force
        Write-Host "[install] Copied directly: $Destination"
    } catch {
        $stamp = Get-Date -Format 'HHmmss'
        $oldPath = "$Destination.old.$stamp"
        Move-Item -Path $Destination -Destination $oldPath -Force
        Copy-Item -Path $Source -Destination $Destination -Force
        Write-Host "[install] Moved locked DLL to $oldPath and installed new copy"
    }
}

function Remove-StaleOldDlls {
    if (-not (Test-Path $script:LekhaniInstallDir)) { return }
    $olds = Get-ChildItem -Path $script:LekhaniInstallDir -Filter 'lekhani_tsf.dll.old.*' -ErrorAction SilentlyContinue
    foreach ($f in $olds) {
        try {
            Remove-Item -Path $f.FullName -Force -ErrorAction Stop
            Write-Host "[clean] Removed $($f.Name)"
        } catch {
            Write-Host "[clean] Still locked (close apps to release): $($f.Name)"
        }
    }
}

function Warn-ConflictingImes {
    $avro = Get-Process -Name 'Avro Keyboard*' -ErrorAction SilentlyContinue
    if ($avro) {
        Write-Warning ("Conflicting IME running: {0} (PID {1}). Exit it before testing." -f $avro[0].ProcessName, ($avro.Id -join ', '))
    }
}

function Ensure-LekhaniWinTestType {
    if ('LekhaniWinTest' -as [type]) { return }
    $code = @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class LekhaniWinTest {
    [DllImport("user32.dll")] public static extern IntPtr PostMessageW(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] public static extern IntPtr GetKeyboardLayout(uint idThread);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
    [DllImport("user32.dll")] public static extern uint MapVirtualKeyW(uint uCode, uint uMapType);
    [DllImport("user32.dll", SetLastError = true)] public static extern uint SendInput(uint nInputs, INPUT[] pInputs, int cbSize);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint dwFlags, int dx, int dy, uint dwData, IntPtr dwExtraInfo);
    [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr hWndParent, EnumWindowsProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(IntPtr hWnd, StringBuilder sb, int max);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageW(IntPtr hWnd, uint Msg, IntPtr wParam, StringBuilder lParam);
    [DllImport("msctf.dll")] public static extern int TF_CreateInputProcessorProfiles(out ITfInputProcessorProfiles profiles);

    [ComImport, Guid("1F02B6C5-7842-4EE6-8A0B-9A24183A95CA"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface ITfInputProcessorProfiles {
        void Register(ref Guid rclsid); void Unregister(ref Guid rclsid);
        void AddLanguageProfile(ref Guid rclsid, ushort langid, ref Guid guidProfile, string pchDesc, uint cchDesc, string pchIconFile, uint cchFile, uint uIconIndex);
        void RemoveLanguageProfile(ref Guid rclsid, ushort langid, ref Guid guidProfile);
        void EnumInputProcessorInfo(out IntPtr ppEnum);
        void GetDefaultLanguageProfile(ushort langid, ref Guid catid, out Guid pclsid, out Guid pguidProfile);
        void SetDefaultLanguageProfile(ushort langid, ref Guid rclsid, ref Guid guidProfiles);
        void ActivateLanguageProfile(ref Guid rclsid, ushort langid, ref Guid guidProfiles);
    }

    [ComImport, Guid("71C6E74C-0F28-11D8-A82A-00065B84435C"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface ITfInputProcessorProfileMgr {
        [PreserveSig] int ActivateProfile(uint dwProfileType, ushort langid, ref Guid clsid, ref Guid guidProfile, IntPtr hkl, uint dwFlags);
    }

    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    // Explicit union ensures sizeof(INPUT) == 40 on x64 (required by SendInput).
    [StructLayout(LayoutKind.Explicit)]
    public struct INPUT {
        [FieldOffset(0)] public uint type;
        [FieldOffset(8)] public KEYBDINPUT ki;
        [FieldOffset(8)] public MOUSEINPUT mi;
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct KEYBDINPUT { public ushort wVk; public ushort wScan; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Sequential)]
    public struct MOUSEINPUT { public int dx; public int dy; public uint mouseData; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }

    public static int ActivateLekhani(bool bengali) {
        ITfInputProcessorProfiles prof;
        int hr = TF_CreateInputProcessorProfiles(out prof);
        if (hr != 0) return hr;
        var mgr = (ITfInputProcessorProfileMgr)prof;
        if (bengali) {
            Guid clsid = new Guid("7C149B90-D82A-4D7F-8BC2-D9A3E4E81A25");
            Guid profile = new Guid("9B24D980-A4D2-475C-9A81-A6B4628DF801");
            return mgr.ActivateProfile(1, 0x0845, ref clsid, ref profile, IntPtr.Zero, 0x20000000);
        }
        Guid z = Guid.Empty;
        return mgr.ActivateProfile(2, 0x0409, ref z, ref z, (IntPtr)0x04090409, 0x20000000);
    }

    public static IntPtr FindChildByClass(IntPtr parent, string[] classNames) {
        IntPtr found = IntPtr.Zero;
        EnumChildWindows(parent, (h, l) => {
            var sb = new StringBuilder(64);
            GetClassNameW(h, sb, 64);
            string cls = sb.ToString();
            for (int i = 0; i < classNames.Length; i++) {
                if (cls == classNames[i]) { found = h; return false; }
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }

    public static void AltFocus(IntPtr hwnd) {
        ShowWindow(hwnd, 9);
        keybd_event(0x12, 0, 0, UIntPtr.Zero);
        SetForegroundWindow(hwnd);
        keybd_event(0x12, 0, 2, UIntPtr.Zero);
    }

    public static void ClickAt(int x, int y) {
        SetCursorPos(x, y);
        System.Threading.Thread.Sleep(50);
        mouse_event(0x0002, 0, 0, 0, IntPtr.Zero);
        mouse_event(0x0004, 0, 0, 0, IntPtr.Zero);
    }

    public static uint TapKey(ushort vk) {
        ushort scan = (ushort)MapVirtualKeyW(vk, 0);
        INPUT[] inp = new INPUT[2];
        inp[0].type = 1; inp[0].ki.wVk = vk; inp[0].ki.wScan = scan; inp[0].ki.dwFlags = 0;
        inp[1].type = 1; inp[1].ki.wVk = vk; inp[1].ki.wScan = scan; inp[1].ki.dwFlags = 2;
        return SendInput(2, inp, Marshal.SizeOf(typeof(INPUT)));
    }
}
'@
    Add-Type -TypeDefinition $code -ReferencedAssemblies System.Windows.Forms,System.Drawing
}
