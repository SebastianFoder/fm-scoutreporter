# Working set, private bytes, CPU time and threads of a process.
# usage: mem.ps1 -ProcessId <pid>
param([int]$ProcessId)
$p = Get-Process -Id $ProcessId
"{0}: working set {1:N0} MB, private {2:N0} MB, peak WS {3:N0} MB, CPU {4:N2} s, threads {5}" -f $p.ProcessName, ($p.WorkingSet64/1MB), ($p.PrivateMemorySize64/1MB), ($p.PeakWorkingSet64/1MB), $p.TotalProcessorTime.TotalSeconds, $p.Threads.Count
