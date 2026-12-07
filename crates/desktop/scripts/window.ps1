# Window checks for a process: is its "Scout Reporter" window visible, which window is in front,
# and optionally send it WM_CLOSE (as the title bar's close button does).
# usage: window.ps1 -ProcessId <pid> [-Close]
param([int]$ProcessId, [switch]$Close)
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Wn {
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  public static IntPtr Find(uint pid) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p == pid) {
        var sb = new System.Text.StringBuilder(256); GetWindowText(h, sb, 256);
        if (sb.ToString() == "Scout Reporter") { found = h; return false; }
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
"@
$h = [Wn]::Find([uint32]$ProcessId)
if ($h -eq [IntPtr]::Zero) { "no window"; exit 1 }
$fg = [Wn]::GetForegroundWindow(); $fgPid = 0; [Wn]::GetWindowThreadProcessId($fg, [ref]$fgPid) | Out-Null
"visible={0} foreground={1} (foreground pid {2})" -f [Wn]::IsWindowVisible($h), ($fg -eq $h), $fgPid
if ($Close) { [Wn]::PostMessage($h, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; "sent WM_CLOSE" }
