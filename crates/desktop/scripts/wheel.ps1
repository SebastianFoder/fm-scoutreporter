# usage: wheel.ps1 -ProcessId <pid> [-Notches 60] [-X 700 -Y 600 (window coordinates)]
param([int]$ProcessId, [int]$Notches = 60, [int]$DelayMs = 16, [int]$X = 700, [int]$Y = 600)
# Scroll the app's window with the mouse wheel (only if the point is on our window) and report CPU used.
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class M {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h, uint flags);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, int data, UIntPtr extra);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  public struct RECT { public int L, T, R, B; }
  public struct POINT { public int X, Y; }
  public static IntPtr Find(uint pid) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p == pid && IsWindowVisible(h)) {
        var sb = new System.Text.StringBuilder(256); GetWindowText(h, sb, 256);
        if (sb.ToString() == "Scout Reporter") { found = h; return false; }
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
"@
$h = [M]::Find([uint32]$ProcessId)
if ($h -eq [IntPtr]::Zero) { Write-Error "window not found"; exit 1 }
$r = New-Object M+RECT; [M]::GetWindowRect($h, [ref]$r) | Out-Null
$pt = New-Object M+POINT; $pt.X = $r.L + $X; $pt.Y = $r.T + $Y
$under = [M]::GetAncestor([M]::WindowFromPoint($pt), 2)
if ($under -ne $h) { Write-Error "another window is on top at that point; not scrolling"; exit 1 }
$old = New-Object M+POINT; [M]::GetCursorPos([ref]$old) | Out-Null
[M]::SetCursorPos($pt.X, $pt.Y) | Out-Null
$p = Get-Process -Id $ProcessId; $cpu0 = $p.TotalProcessorTime.TotalMilliseconds
$sw = [Diagnostics.Stopwatch]::StartNew()
for ($i = 0; $i -lt $Notches; $i++) { [M]::mouse_event(0x0800, 0, 0, -120, [UIntPtr]::Zero); Start-Sleep -Milliseconds $DelayMs }
Start-Sleep -Milliseconds 500
$p.Refresh(); $cpu1 = $p.TotalProcessorTime.TotalMilliseconds
[M]::SetCursorPos($old.X, $old.Y) | Out-Null
"{0} notches in {1:N0} ms wall; app CPU {2:N0} ms ({3:N1} ms per notch)" -f $Notches, $sw.ElapsedMilliseconds, ($cpu1-$cpu0), (($cpu1-$cpu0)/$Notches)
