<#
Installer tests: the release gate for the native app's installer (README.md). Builds the TEST
variant of the installer (build.ps1 -Test) and a fake Electron app, then runs the installer the way
the Electron and native updaters run it, against a fake Electron install, and checks the result.

  powershell -NoProfile -ExecutionPolicy Bypass -File crates/desktop/installer/test-install.ps1
  bun run desktop:native:test-install

  -NoCargo    use target/release/scout-reporter.exe as it is
  -TestRoot   where everything goes (default target/installer-test)
  -Keep       leave the last case's install, registry keys and shortcuts in place

The TEST variant has its own uninstall GUID, product and shortcut names ("Scout Reporter Test"),
install folders under -TestRoot and starts the app with a test user data folder. Nothing here
touches the real install, its registry keys, its shortcuts or %APPDATA%\Scout Reporter; the script
checks that the real keys and shortcuts are the same at the end. Processes are only ended by PID,
and only when their exe is inside -TestRoot.
#>
param(
  [switch]$NoCargo,
  [string]$TestRoot,
  [switch]$Keep
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..')).Path
if (-not $TestRoot) { $TestRoot = Join-Path $root 'target\installer-test' }
New-Item -ItemType Directory -Force $TestRoot | Out-Null
$TestRoot = (Resolve-Path $TestRoot).Path

# Must match build.ps1's TEST defines.
$Guid = '00000000-test-scout-reporter-installer'
$AppId = 'com.sebastianfoder.scoutreporter.test'
$Name = 'Scout Reporter Test'
$RealGuid = 'e79eedab-bbdb-5b85-acf3-cafd45bedd4b'
$UninstallRoot = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$InstallKey = "HKCU:\Software\$Guid"
$UninstallKey = "$UninstallRoot\$Guid"
$StartLink = Join-Path ([Environment]::GetFolderPath('Programs')) "$Name.lnk"
$DesktopLink = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) "$Name.lnk"
$DefaultDir = Join-Path $TestRoot 'Programs\Scout Reporter'
$CustomDir = Join-Path $TestRoot 'Custom place\Scout Reporter'
$ChosenDir = Join-Path $TestRoot 'Chosen folder\Scout Reporter'
$UserData = Join-Path $TestRoot 'userdata'
$UpdaterCache = Join-Path $TestRoot 'updater-cache'
$FakeLog = Join-Path $TestRoot 'fake.log'
$Bin = Join-Path $TestRoot 'bin'
$Fake = Join-Path $Bin 'fake-electron.exe'
$NativeExe = Join-Path $root 'target\release\scout-reporter.exe'
$RealDir = Join-Path $env:LOCALAPPDATA 'Programs\Scout Reporter'

if ($Guid -eq $RealGuid -or $Name -eq 'Scout Reporter' -or $TestRoot.StartsWith($RealDir, 'OrdinalIgnoreCase')) {
  throw 'The test settings point at the real install.'
}

# ---------------------------------------------------------------------------------------------
# Checks

$script:failures = New-Object System.Collections.Generic.List[string]
$script:checks = 0
$script:case = ''

function Check([string]$what, [bool]$ok, [string]$detail = '') {
  $script:checks++
  if ($ok) {
    Write-Host "  ok    $what" -ForegroundColor Green
  } else {
    $script:failures.Add("$($script:case): $what $detail")
    Write-Host "  FAIL  $what $detail" -ForegroundColor Red
  }
}

function Start-Case([string]$title) {
  $script:case = $title
  Write-Host ''
  Write-Host "== $title" -ForegroundColor Cyan
}

# ---------------------------------------------------------------------------------------------
# Processes: only the ones whose exe is inside the test folder.

function Get-ProcsIn([string]$dir) {
  @(Get-CimInstance Win32_Process | Where-Object {
    $_.ExecutablePath -and $_.ExecutablePath.StartsWith("$dir\", [StringComparison]::OrdinalIgnoreCase)
  })
}

function Stop-TestProcess($proc) {
  if ($proc.ExecutablePath -and $proc.ExecutablePath.StartsWith("$TestRoot\", [StringComparison]::OrdinalIgnoreCase)) {
    Stop-Process -Id $proc.ProcessId -Force -ErrorAction SilentlyContinue
    Wait-Process -Id $proc.ProcessId -Timeout 10 -ErrorAction SilentlyContinue
  }
}

function Stop-ProcsIn([string]$dir) {
  foreach ($p in Get-ProcsIn $dir) { Stop-TestProcess $p }
}

function Start-Exe([string]$exe, [string]$arguments) {
  $psi = New-Object System.Diagnostics.ProcessStartInfo $exe, $arguments
  $psi.UseShellExecute = $false
  [System.Diagnostics.Process]::Start($psi)
}

# Run the installer (or an uninstaller) and wait, as the updaters start it: detached, no shell.
function Invoke-Exe([string]$exe, [string]$arguments, [int]$timeoutSeconds = 120) {
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  $p = Start-Exe $exe $arguments
  if (-not $p.WaitForExit($timeoutSeconds * 1000)) {
    $p.Kill()
    return [pscustomobject]@{ Code = -1; Seconds = $sw.Elapsed.TotalSeconds }
  }
  [pscustomobject]@{ Code = $p.ExitCode; Seconds = $sw.Elapsed.TotalSeconds }
}

# The native app the installer started with --force-run: from $dir, with the test data folder.
function Wait-NativeApp([string]$dir, [int]$seconds = 15) {
  $exe = Join-Path $dir 'Scout Reporter.exe'
  for ($i = 0; $i -lt $seconds * 2; $i++) {
    $p = Get-ProcsIn $dir | Where-Object { $_.ExecutablePath -eq $exe -and $_.CommandLine -like "*--user-data-dir=*$UserData*" }
    if ($p) { return @($p)[0] }
    Start-Sleep -Milliseconds 500
  }
  $null
}

function Test-AppStarted([string]$dir) {
  $app = Wait-NativeApp $dir
  Check 'the app was started (--force-run) with the test data folder' ($null -ne $app)
  if ($app) {
    Start-Sleep -Seconds 2
    $still = Get-Process -Id $app.ProcessId -ErrorAction SilentlyContinue
    Check 'the app is still running 2 s later' ($null -ne $still)
  }
  $app
}

# ---------------------------------------------------------------------------------------------
# Fixtures

function New-Shortcut([string]$lnk, [string]$target) {
  $s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
  $s.TargetPath = $target
  $s.Save()
}

function Get-ShortcutTarget([string]$lnk) {
  (New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath
}

function Get-ShortcutAppId([string]$lnk) {
  $folder = (New-Object -ComObject Shell.Application).Namespace((Split-Path $lnk))
  $folder.ParseName((Split-Path $lnk -Leaf)).ExtendedProperty('System.AppUserModel.ID')
}

# Remove everything the tests make (only test names, test keys and test folders).
function Clear-TestState {
  Stop-ProcsIn $TestRoot
  Remove-Item $InstallKey, $UninstallKey -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item $StartLink, $DesktopLink -Force -ErrorAction SilentlyContinue
  foreach ($d in 'Programs', 'Custom place', 'Chosen folder', 'userdata', 'updater-cache', 'uninstaller') {
    Remove-Item (Join-Path $TestRoot $d) -Recurse -Force -ErrorAction SilentlyContinue
  }
  Remove-Item $FakeLog -Force -ErrorAction SilentlyContinue
}

# The user data folder the app keeps (scans, Electron's Local Storage): must survive everything.
function New-UserData {
  $files = @{
    'Local Storage\leveldb\000003.log' = 'electron local storage'
    'scans\0000-test\scan.sqlite' = 'a scan'
    'keep-me.txt' = 'user data'
  }
  foreach ($f in $files.Keys) {
    $path = Join-Path $UserData $f
    New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
    Set-Content -Path $path -Value $files[$f]
  }
}

function Test-UserDataKept {
  $ok = (Test-Path (Join-Path $UserData 'Local Storage\leveldb\000003.log')) -and
    (Test-Path (Join-Path $UserData 'scans\0000-test\scan.sqlite')) -and
    ((Get-Content (Join-Path $UserData 'keep-me.txt')) -eq 'user data')
  Check 'the user data folder is kept' $ok
}

# A fake Electron install as electron-builder leaves it, under the TEST GUID.
function New-FakeElectron([string]$dir) {
  foreach ($d in 'resources\reader', 'resources\web', 'resources\sample', 'locales') {
    New-Item -ItemType Directory -Force (Join-Path $dir $d) | Out-Null
  }
  Copy-Item $Fake (Join-Path $dir 'Scout Reporter.exe')
  Copy-Item $Fake (Join-Path $dir 'Uninstall Scout Reporter.exe')
  Copy-Item $Fake (Join-Path $dir 'resources\reader\scoutreporter-reader.exe')
  Copy-Item $Fake (Join-Path $dir 'resources\elevate.exe')
  $files = 'resources\app.asar', 'resources\web\server.js', 'resources\sample\scan-sample.json', 'resources\LICENSE',
    'resources\icon.ico', 'locales\en-US.pak', 'chrome_100_percent.pak', 'chrome_200_percent.pak', 'resources.pak',
    'ffmpeg.dll', 'd3dcompiler_47.dll', 'dxcompiler.dll', 'electron_wer.dll', 'vk_swiftshader.dll', 'vulkan-1.dll',
    'icudtl.dat', 'snapshot_blob.bin', 'v8_context_snapshot.bin', 'LICENSE.electron.txt', 'LICENSES.chromium.html',
    'vk_swiftshader_icd.json', 'uninstallerIcon.ico'
  foreach ($f in $files) { Set-Content -Path (Join-Path $dir $f) -Value 'electron' }

  New-Item $InstallKey -Force | Out-Null
  Set-ItemProperty $InstallKey InstallLocation $dir
  Set-ItemProperty $InstallKey KeepShortcuts 'true'
  Set-ItemProperty $InstallKey ShortcutName $Name
  New-Item $UninstallKey -Force | Out-Null
  $uninstaller = Join-Path $dir 'Uninstall Scout Reporter.exe'
  Set-ItemProperty $UninstallKey DisplayName "$Name 0.11.0"
  Set-ItemProperty $UninstallKey UninstallString "`"$uninstaller`" /currentuser"
  Set-ItemProperty $UninstallKey QuietUninstallString "`"$uninstaller`" /currentuser /S"
  Set-ItemProperty $UninstallKey DisplayVersion '0.11.0'
  Set-ItemProperty $UninstallKey DisplayIcon (Join-Path $dir 'uninstallerIcon.ico')
  Set-ItemProperty $UninstallKey Publisher 'Sebastian Foder'
  Set-ItemProperty $UninstallKey Comments 'The Electron app'
  New-ItemProperty $UninstallKey NoModify -Value 1 -PropertyType DWord -Force | Out-Null
  New-ItemProperty $UninstallKey NoRepair -Value 1 -PropertyType DWord -Force | Out-Null
  New-ItemProperty $UninstallKey EstimatedSize -Value 757002 -PropertyType DWord -Force | Out-Null

  New-Shortcut $StartLink (Join-Path $dir 'Scout Reporter.exe')
  New-Shortcut $DesktopLink (Join-Path $dir 'Scout Reporter.exe')

  New-Item -ItemType Directory -Force $UpdaterCache | Out-Null
  Set-Content -Path (Join-Path $UpdaterCache 'installer.exe') -Value 'the last Electron installer'
}

# Start the fake Electron app from $dir with two helpers (itself and the reader), as Electron runs.
# $exitAfter: seconds until it quits by itself (0: never). Returns the started processes' PIDs.
function Start-FakeApp([string]$dir, [int]$exitAfter) {
  Remove-Item $FakeLog -Force -ErrorAction SilentlyContinue
  $env:SR_FAKE_LOG = $FakeLog
  $exe = Join-Path $dir 'Scout Reporter.exe'
  $reader = Join-Path $dir 'resources\reader\scoutreporter-reader.exe'
  Start-Exe $exe "--exit-after $exitAfter --helper `"$exe`" --helper `"$reader`"" | Out-Null
  for ($i = 0; $i -lt 40; $i++) {
    $starts = @(Get-FakeLog | Where-Object { $_.What -eq 'start' })
    if ($starts.Count -ge 3) { return $starts.Pid }
    Start-Sleep -Milliseconds 250
  }
  throw 'The fake app did not start.'
}

function Get-FakeLog {
  if (-not (Test-Path $FakeLog)) { return @() }
  @(Get-Content $FakeLog | ForEach-Object {
    $parts = $_ -split ' ', 3
    [pscustomobject]@{ Pid = [int]$parts[0]; What = $parts[1]; Exe = $parts[2] }
  })
}

# ---------------------------------------------------------------------------------------------
# What every install must look like

function Test-Installed([string]$dir, [string]$version) {
  $exe = Join-Path $dir 'Scout Reporter.exe'
  Check 'the native exe is installed as "Scout Reporter.exe"' (Test-Path $exe)
  if (Test-Path $exe) {
    $same = (Get-FileHash $exe).Hash -eq (Get-FileHash $NativeExe).Hash
    Check 'it is the native build' $same
    $info = (Get-Item $exe).VersionInfo
    Check 'exe version info: Scout Reporter, version' ($info.ProductName -eq 'Scout Reporter' -and $info.FileDescription -eq 'Scout Reporter' -and $info.ProductVersion -eq $version) "($($info.ProductName), $($info.FileDescription), $($info.ProductVersion))"
  }
  Check 'the uninstaller is installed' (Test-Path (Join-Path $dir 'Uninstall Scout Reporter.exe'))
  $licences = 'LICENSE.txt', 'THIRD_PARTY_NOTICES.md', 'LICENSE-FMSuperScout.txt', 'OFL-SofiaSans.txt', 'LICENSE-Lucide.txt'
  $missing = @($licences | Where-Object { -not (Test-Path (Join-Path $dir "licenses\$_")) })
  Check 'the licences are installed' ($missing.Count -eq 0) ($missing -join ', ')
  $left = @(Get-ChildItem -Force $dir | ForEach-Object { $_.Name } | Where-Object { $_ -notin 'Scout Reporter.exe', 'Uninstall Scout Reporter.exe', 'licenses' })
  Check 'nothing else is in the folder (no Electron files left)' ($left.Count -eq 0) ($left -join ', ')

  $ik = Get-ItemProperty $InstallKey -ErrorAction SilentlyContinue
  Check 'install key: InstallLocation, KeepShortcuts, ShortcutName' ($ik -and $ik.InstallLocation -eq $dir -and $ik.KeepShortcuts -eq 'true' -and $ik.ShortcutName -eq $Name)
  $uk = Get-ItemProperty $UninstallKey -ErrorAction SilentlyContinue
  $uninstaller = Join-Path $dir 'Uninstall Scout Reporter.exe'
  Check 'uninstall entry: name and version' ($uk -and $uk.DisplayName -eq "$Name $version" -and $uk.DisplayVersion -eq $version) "($($uk.DisplayName), $($uk.DisplayVersion))"
  Check 'uninstall entry: uninstall commands' ($uk.UninstallString -eq "`"$uninstaller`" /currentuser" -and $uk.QuietUninstallString -eq "`"$uninstaller`" /currentuser /S") "($($uk.UninstallString))"
  Check 'uninstall entry: icon, publisher, folder' ($uk.DisplayIcon -eq "$exe,0" -and $uk.Publisher -eq 'Sebastian Foder' -and $uk.InstallLocation -eq $dir)
  Check 'uninstall entry: NoModify, NoRepair, EstimatedSize' ($uk.NoModify -eq 1 -and $uk.NoRepair -eq 1 -and $uk.EstimatedSize -gt 1000 -and $uk.EstimatedSize -lt 100000) "(size $($uk.EstimatedSize) KB)"
  $entries = @(Get-ChildItem $UninstallRoot | Get-ItemProperty | Where-Object { $_.DisplayName -like "$Name*" })
  Check 'one entry in Add/Remove Programs' ($entries.Count -eq 1) "($($entries.Count))"
}

function Test-Shortcut([string]$lnk, [string]$dir, [switch]$Made) {
  $exists = Test-Path $lnk
  Check "shortcut $(Split-Path $lnk -Leaf) in $(Split-Path (Split-Path $lnk) -Leaf)" $exists
  if ($exists) {
    $target = Get-ShortcutTarget $lnk
    Check '  points at the installed exe' ($target -eq (Join-Path $dir 'Scout Reporter.exe')) "($target)"
    if ($Made) {
      $id = Get-ShortcutAppId $lnk
      Check '  has the AppUserModelID' ($id -eq $AppId) "($id)"
    }
  }
}

function Test-ElectronGone {
  $log = Get-FakeLog
  $uninstallerRan = @($log | Where-Object { $_.Exe -like '*Uninstall Scout Reporter.exe' })
  Check "the Electron uninstaller was not run (it would unpin the app)" ($uninstallerRan.Count -eq 0)
  Check "electron-builder's installer copy is removed" (-not (Test-Path (Join-Path $UpdaterCache 'installer.exe')))
}

# ---------------------------------------------------------------------------------------------
# The real install: read only, compared at the end.

function Get-RealState {
  $state = @{}
  foreach ($k in "$UninstallRoot\$RealGuid", "HKCU:\Software\$RealGuid") {
    $p = Get-ItemProperty $k -ErrorAction SilentlyContinue
    $state[$k] = if ($p) { ($p.PSObject.Properties | Where-Object { $_.Name -notlike 'PS*' } | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join ';' } else { '' }
  }
  foreach ($l in (Join-Path ([Environment]::GetFolderPath('Programs')) 'Scout Reporter.lnk'), (Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Scout Reporter.lnk')) {
    $state[$l] = if (Test-Path $l) { (Get-Item $l).LastWriteTimeUtc.Ticks } else { '' }
  }
  $state
}

# ---------------------------------------------------------------------------------------------
# Build

Write-Host '== Build' -ForegroundColor Cyan
$realBefore = Get-RealState
Clear-TestState
New-Item -ItemType Directory -Force $Bin | Out-Null
& (Join-Path $PSScriptRoot 'build.ps1') -Test -TestRoot $TestRoot -NoCargo:$NoCargo
$version = (Get-Item $NativeExe).VersionInfo.ProductVersion
$Setup = Join-Path $Bin "Scout-Reporter-Setup-$version-test.exe"
if (-not (Test-Path $Setup)) { throw "$Setup was not built" }
& rustc -O --edition 2021 (Join-Path $PSScriptRoot 'test\fake-electron.rs') -o $Fake
if ($LASTEXITCODE -ne 0) { throw 'Could not build the fake Electron app' }
Remove-Item (Join-Path $Bin 'fake-electron.pdb') -Force -ErrorAction SilentlyContinue
Write-Host "Testing $Setup ($version)"

try {

# ---------------------------------------------------------------------------------------------
# 1. Electron v0.8.0 and later press Update: /S --updated --force-run, default folder. The app
# quits by itself (with its helpers) a few seconds later; the user had deleted the desktop shortcut.

Start-Case 'Electron update (/S --updated --force-run), default folder, the app quits by itself'
New-UserData
New-FakeElectron $DefaultDir
Remove-Item $DesktopLink -Force
$pids = Start-FakeApp $DefaultDir 3
$r = Invoke-Exe $Setup '/S --updated --force-run'
Check 'Setup exits with 0' ($r.Code -eq 0) "($($r.Code))"
$exits = @(Get-FakeLog | Where-Object { $_.What -eq 'exit' })
Check 'Setup waited for the app and its helpers to quit by themselves' ($exits.Count -eq 3 -and $r.Seconds -ge 3.5) "($($exits.Count) clean exits, $([math]::Round($r.Seconds, 1)) s)"
$alive = @($pids | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue })
Check 'none of the old processes is left' ($alive.Count -eq 0)
Test-Installed $DefaultDir $version
Test-Shortcut $StartLink $DefaultDir
Check 'the deleted desktop shortcut stays deleted (--updated keeps shortcuts as they are)' (-not (Test-Path $DesktopLink))
Test-ElectronGone
$app = Test-AppStarted $DefaultDir
Test-UserDataKept

# ---------------------------------------------------------------------------------------------
# 2. The native updater runs the next native installer the same way, over the native app. The
# running app quits a second after starting it (here: ended by the test, as the app would quit).

Start-Case 'Native update over the native app (/S --updated --force-run)'
if ($app) { Stop-TestProcess $app }
# An older native build: the same exe with bytes appended (it still runs; the hash differs).
$installed = Join-Path $DefaultDir 'Scout Reporter.exe'
# The exe can stay locked for a moment after its process ended (antivirus scans).
for ($i = 0; ; $i++) {
  try { Copy-Item $NativeExe $installed -Force; break } catch { if ($i -ge 20) { throw } ; Start-Sleep -Milliseconds 500 }
}
$fs = [System.IO.File]::Open($installed, [System.IO.FileMode]::Append)
$fs.Write([byte[]](1..16), 0, 16)
$fs.Close()
$old = Start-Exe $installed "--user-data-dir=`"$UserData`""
Start-Sleep -Seconds 2
Check 'the old native app is running' (-not $old.HasExited)
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$setupProc = Start-Exe $Setup '/S --updated --force-run'
Start-Sleep -Seconds 1
Stop-Process -Id $old.Id -Force -ErrorAction SilentlyContinue
$done = $setupProc.WaitForExit(120000)
Check 'Setup exits with 0' ($done -and $setupProc.ExitCode -eq 0) "($($setupProc.ExitCode))"
Check 'Setup waited for the app to close' ($sw.Elapsed.TotalSeconds -ge 1)
Test-Installed $DefaultDir $version
Test-Shortcut $StartLink $DefaultDir
Check 'the desktop shortcut is still not there' (-not (Test-Path $DesktopLink))
$app = Test-AppStarted $DefaultDir
Test-UserDataKept
Clear-TestState

# ---------------------------------------------------------------------------------------------
# 3. Electron v0.3.0 to v0.7.5 press Update: /S --force-run (no --updated). This app does not quit,
# so Setup ends it (only processes from the install folder) after its wait.

Start-Case 'Electron update (/S --force-run), default folder, the app does not quit'
New-UserData
New-FakeElectron $DefaultDir
Remove-Item $DesktopLink -Force
$pids = Start-FakeApp $DefaultDir 0
$r = Invoke-Exe $Setup '/S --force-run'
Check 'Setup exits with 0' ($r.Code -eq 0) "($($r.Code))"
$exits = @(Get-FakeLog | Where-Object { $_.What -eq 'exit' })
Check 'Setup waited (8 s in the test build), then ended the app and its helpers' ($exits.Count -eq 0 -and $r.Seconds -ge 8) "($([math]::Round($r.Seconds, 1)) s)"
$alive = @($pids | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue })
Check 'none of the old processes is left' ($alive.Count -eq 0)
Test-Installed $DefaultDir $version
Test-Shortcut $StartLink $DefaultDir -Made
Test-Shortcut $DesktopLink $DefaultDir -Made
Test-ElectronGone
$null = Test-AppStarted $DefaultDir
Test-UserDataKept
Clear-TestState

# ---------------------------------------------------------------------------------------------
# 4. Electron installed in a folder the user chose: Setup finds it in the registry.

Start-Case 'Electron update (/S --updated --force-run), custom folder'
New-UserData
New-FakeElectron $CustomDir
$null = Start-FakeApp $CustomDir 2
$r = Invoke-Exe $Setup '/S --updated --force-run'
Check 'Setup exits with 0' ($r.Code -eq 0) "($($r.Code))"
Test-Installed $CustomDir $version
Check 'nothing was installed in the default folder' (-not (Test-Path $DefaultDir))
Test-Shortcut $StartLink $CustomDir
Test-Shortcut $DesktopLink $CustomDir
Test-ElectronGone
$null = Test-AppStarted $CustomDir
Test-UserDataKept

# ---------------------------------------------------------------------------------------------
# 5. Uninstall from Add/Remove Programs (its quiet command) while the app runs.

Start-Case 'Uninstall (QuietUninstallString), the app running'
$quiet = (Get-ItemProperty $UninstallKey).QuietUninstallString
if ($quiet -notmatch '^"([^"]+)"\s*(.*)$') { throw "Unexpected QuietUninstallString: $quiet" }
$r = Invoke-Exe $Matches[1] $Matches[2]
Check 'the uninstaller exits with 0' ($r.Code -eq 0) "($($r.Code))"
# NSIS uninstallers run from a copy in %TEMP%: wait for that one to finish.
for ($i = 0; $i -lt 120 -and ((Test-Path $UninstallKey) -or (Test-Path $CustomDir)); $i++) { Start-Sleep -Milliseconds 500 }
Check 'the program folder is removed' (-not (Test-Path $CustomDir))
Check 'the app is no longer running' ((Get-ProcsIn $CustomDir).Count -eq 0)
Check 'the shortcuts are removed' (-not (Test-Path $StartLink) -and -not (Test-Path $DesktopLink))
Check 'the uninstall entry is removed' (-not (Test-Path $UninstallKey))
Check 'the install key is removed' (-not (Test-Path $InstallKey))
Test-UserDataKept
Clear-TestState

# ---------------------------------------------------------------------------------------------
# 6. A fresh install (no previous install), silent, no --force-run.

Start-Case 'Fresh install (/S), no previous install'
New-UserData
$r = Invoke-Exe $Setup '/S'
Check 'Setup exits with 0' ($r.Code -eq 0) "($($r.Code))"
Test-Installed $DefaultDir $version
Test-Shortcut $StartLink $DefaultDir -Made
Test-Shortcut $DesktopLink $DefaultDir -Made
Start-Sleep -Seconds 2
Check 'the app was not started (no --force-run)' ((Get-ProcsIn $DefaultDir).Count -eq 0)
Test-UserDataKept

# ---------------------------------------------------------------------------------------------
# 7. Going back: the old Electron installer (download page) runs this uninstaller as an old
# version's, from a copy, keeping shortcuts.

Start-Case "Rollback: an Electron installer runs this uninstaller (/S /KEEP_APP_DATA --updated --keep-shortcuts _?=)"
$copy = Join-Path $TestRoot 'uninstaller\old-uninstaller.exe'
New-Item -ItemType Directory -Force (Split-Path $copy) | Out-Null
Copy-Item (Join-Path $DefaultDir 'Uninstall Scout Reporter.exe') $copy
$r = Invoke-Exe $copy "/S /KEEP_APP_DATA /currentuser --updated --keep-shortcuts _?=$DefaultDir"
Check 'the uninstaller exits with 0' ($r.Code -eq 0) "($($r.Code))"
$left = @(Get-ChildItem -Force $DefaultDir -ErrorAction SilentlyContinue)
Check 'the program files are removed' ($left.Count -eq 0) (($left | ForEach-Object { $_.Name }) -join ', ')
Check 'the shortcuts are kept (--keep-shortcuts)' ((Test-Path $StartLink) -and (Test-Path $DesktopLink))
Check 'the registry keys are removed' (-not (Test-Path $UninstallKey) -and -not (Test-Path $InstallKey))
Test-UserDataKept
Clear-TestState

# ---------------------------------------------------------------------------------------------
# 8. A fresh install into a chosen folder (/D=, as the wizard's folder page).

Start-Case 'Fresh install into a chosen folder (/S /D=...)'
$r = Invoke-Exe $Setup "/S /D=$ChosenDir"
Check 'Setup exits with 0' ($r.Code -eq 0) "($($r.Code))"
Test-Installed $ChosenDir $version
Test-Shortcut $StartLink $ChosenDir -Made
Test-Shortcut $DesktopLink $ChosenDir -Made
} catch {
  Check 'the test script ran to the end' $false "($_)"
} finally {
  if (-not $Keep) { Clear-TestState }
}

# ---------------------------------------------------------------------------------------------

Start-Case 'The real install was not touched'
$realAfter = Get-RealState
foreach ($k in $realBefore.Keys) {
  Check "unchanged: $k" ($realBefore[$k] -eq $realAfter[$k])
}

Write-Host ''
if ($script:failures.Count -eq 0) {
  Write-Host "All $($script:checks) checks passed." -ForegroundColor Green
  exit 0
}
Write-Host "$($script:failures.Count) of $($script:checks) checks failed:" -ForegroundColor Red
$script:failures | ForEach-Object { Write-Host "  $_" -ForegroundColor Red }
exit 1
