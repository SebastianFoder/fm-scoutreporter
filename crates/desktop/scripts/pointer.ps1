# Pointer tests without the real mouse: resize the app's window, hover a point of it, or post mouse
# messages to it. Hovering moves the window (topmost for a moment) so that the point lies under
# where the cursor already is; the cursor itself never moves. Points are in client coordinates.
# usage: pointer.ps1 -ProcessId <pid> -Size 1024x800
#        pointer.ps1 -ProcessId <pid> -Hover 400,300 [-Shot <file.png>] [-WaitMs 400]
#        pointer.ps1 -ProcessId <pid> -Hover 400,300 -Post "down 400,300; move 450,320; up 450,320"
#   Post steps: down, move (button held), hovermove, up, leave (WM_MOUSELEAVE), wait <ms>.
#   With -Hover, the posted steps run while the window is under the cursor. -Burst posts them all
#   at once, so the app handles them in one go (before the WM_MOUSELEAVE a posted move causes when
#   the real cursor is elsewhere).
param([int]$ProcessId, [string]$Size, [string]$Hover, [string]$Shot, [int]$WaitMs = 400, [string]$Post, [switch]$Burst)
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class P {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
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
$h = [P]::Find([uint32]$ProcessId)
if ($h -eq [IntPtr]::Zero) { Write-Error "window not found"; exit 1 }
$NOSIZE = 0x1; $NOZORDER = 0x4; $NOACTIVATE = 0x10
$r = New-Object P+RECT; [P]::GetWindowRect($h, [ref]$r) | Out-Null
if ($Size) {
  $w, $hh = $Size.Split('x') | ForEach-Object { [int]$_ }
  [P]::SetWindowPos($h, [IntPtr]::Zero, $r.L, $r.T, $w, $hh, $NOZORDER -bor $NOACTIVATE) | Out-Null
}

function Send-Steps([string]$steps) {
  foreach ($step in $steps.Split(';')) {
    $parts = $step.Trim().Split(' ')
    $lp = [IntPtr]::Zero
    $a = 0; $b = 0
    if ($parts.Count -gt 1) {
      $xy = $parts[1].Split(',')
      $a = [int]$xy[0]
      if ($xy.Count -gt 1) { $b = [int]$xy[1] }
      $lp = [IntPtr]((($b -band 0xFFFF) -shl 16) -bor ($a -band 0xFFFF))
    }
    switch ($parts[0]) {
      "move" { [P]::PostMessage($h, 0x0200, [IntPtr]1, $lp) | Out-Null }
      "hovermove" { [P]::PostMessage($h, 0x0200, [IntPtr]0, $lp) | Out-Null }
      "down" { [P]::PostMessage($h, 0x0201, [IntPtr]1, $lp) | Out-Null }
      "up" { [P]::PostMessage($h, 0x0202, [IntPtr]0, $lp) | Out-Null }
      "leave" { [P]::PostMessage($h, 0x02A3, [IntPtr]0, [IntPtr]0) | Out-Null }
      "wait" { Start-Sleep -Milliseconds $a }
    }
    if (-not $Burst) { Start-Sleep -Milliseconds 60 }
  }
}

if ($Hover) {
  $x, $y = $Hover.Split(',') | ForEach-Object { [int]$_ }
  $o = New-Object P+POINT; [P]::ClientToScreen($h, [ref]$o) | Out-Null
  $c = New-Object P+POINT; [P]::GetCursorPos([ref]$c) | Out-Null
  $nx = $r.L + ($c.X - ($o.X + $x)); $ny = $r.T + ($c.Y - ($o.Y + $y))
  [P]::SetWindowPos($h, [IntPtr](-1), $nx, $ny, 0, 0, $NOSIZE -bor $NOACTIVATE) | Out-Null
  Start-Sleep -Milliseconds $WaitMs
  if ($Post) { Send-Steps $Post; Start-Sleep -Milliseconds $WaitMs }
  if ($Shot) { & (Join-Path $PSScriptRoot "shot.ps1") -ProcessId $ProcessId -Out $Shot }
  [P]::SetWindowPos($h, [IntPtr](-2), $r.L, $r.T, 0, 0, $NOSIZE -bor $NOACTIVATE) | Out-Null
} elseif ($Post) {
  Send-Steps $Post
}
