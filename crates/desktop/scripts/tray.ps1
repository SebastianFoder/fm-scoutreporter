# Find the "Scout Reporter" tray icon with UI Automation (opening the hidden-icons flyout if
# needed) and, with -Click, click it as a user would.
# usage: tray.ps1 [-Click]
param([switch]$Click)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]
$Scope = [System.Windows.Automation.TreeScope]
$root = $A::RootElement
function Find-Icon {
  $all = $root.FindAll($Scope::Descendants, (New-Object System.Windows.Automation.PropertyCondition($A::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)))
  foreach ($e in $all) {
    $n = $e.Current.Name
    if ($n -eq "Scout Reporter" -or ($n -like "Scout Reporter*" -and $e.Current.ClassName -like "SystemTray*")) { return $e }
  }
  return $null
}
function Invoke($e) {
  $p = $null
  if ($e.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$p)) { $p.Invoke(); return $true }
  return $false
}
$icon = Find-Icon
if (-not $icon) {
  $bar = $root.FindFirst($Scope::Children, (New-Object System.Windows.Automation.PropertyCondition($A::ClassNameProperty, "Shell_TrayWnd")))
  $more = $bar.FindFirst($Scope::Descendants, (New-Object System.Windows.Automation.PropertyCondition($A::NameProperty, "Show Hidden Icons")))
  if ($more) { Invoke $more | Out-Null; Start-Sleep -Milliseconds 800; $icon = Find-Icon }
}
if (-not $icon) { "tray icon not found"; exit 1 }
"found: {0} ({1})" -f $icon.Current.Name, $icon.Current.ClassName
if ($Click) { if (Invoke $icon) { "clicked" } else { "no invoke pattern" } }
