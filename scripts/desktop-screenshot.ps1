# Capture the botness-desktop window with PrintWindow (no input is sent to the desktop).
# Keep this file ASCII: Windows PowerShell 5 reads BOM-less UTF-8 as the ANSI code page.
# The bitmap includes the invisible resize border; crop it to the "dwm" size that is printed.
# From WSL: powershell.exe -NoProfile -ExecutionPolicy Bypass -File <windows path to this file> -procId <pid> -out <windows path>.png
param([int]$procId, [string]$out)
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Ri, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int size);
}
"@
# make this thread per-monitor DPI aware before measuring
[W]::SetThreadDpiAwarenessContext([IntPtr](-4)) | Out-Null
$h = (Get-Process -Id $procId).MainWindowHandle
if ($h -eq [IntPtr]::Zero) { Write-Output "no window"; exit 1 }
if ([W]::IsIconic($h)) { Write-Output "minimized"; exit 2 }
$r = New-Object W+R; [W]::GetWindowRect($h, [ref]$r) | Out-Null
$d = New-Object W+R; [W]::DwmGetWindowAttribute($h, 9, [ref]$d, 16) | Out-Null
# use the physical size (DWM frame); GetWindowRect may return a DPI-scaled size
$w = [Math]::Max($r.Ri - $r.L, $d.Ri - $d.L); $hh = [Math]::Max($r.B - $r.T, $d.B - $d.T)
Write-Output ("window {0}x{1}, dwm {2}x{3}" -f $w, $hh, ($d.Ri - $d.L), ($d.B - $d.T))
$bmp = New-Object System.Drawing.Bitmap $w, $hh
$g = [System.Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc()
$ok = [W]::PrintWindow($h, $dc, 2); $g.ReleaseHdc($dc); $g.Dispose()
$bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
Write-Output "ok=$ok"
