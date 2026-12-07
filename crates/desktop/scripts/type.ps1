# Type text into the app's focused field as Unicode key events (SendInput, KEYEVENTF_UNICODE), only
# while the app's window is in front. Exercises text input with CJK characters without an IME.
# usage: type.ps1 -ProcessId <pid> -Text <text>
param([int]$ProcessId, [string]$Text)
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class T {
  [StructLayout(LayoutKind.Sequential)] public struct KEYBDINPUT { public ushort wVk; public ushort wScan; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }
  [StructLayout(LayoutKind.Explicit, Size=40)] public struct INPUT { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KEYBDINPUT ki; }
  [DllImport("user32.dll")] public static extern uint SendInput(uint n, INPUT[] inputs, int size);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  public static uint Type(string s) {
    var list = new System.Collections.Generic.List<INPUT>();
    foreach (char c in s) {
      foreach (uint f in new uint[] { 4, 4 | 2 }) {
        var i = new INPUT(); i.type = 1; i.ki.wScan = c; i.ki.dwFlags = f; list.Add(i);
      }
    }
    return SendInput((uint)list.Count, list.ToArray(), Marshal.SizeOf(typeof(INPUT)));
  }
}
"@
$fgPid = 0; [T]::GetWindowThreadProcessId([T]::GetForegroundWindow(), [ref]$fgPid) | Out-Null
if ($fgPid -ne $ProcessId) { Write-Error "the app is not in front (pid $fgPid is); not typing"; exit 1 }
"sent {0} events" -f [T]::Type($Text)
