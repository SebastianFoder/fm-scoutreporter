<#
Builds the native app's installer (bun run desktop:native:dist):

  target/installer/Scout-Reporter-Setup-<version>.exe
  target/installer/SHA256SUMS.txt          (as the Electron release's: "<sha256>  <file>")

The version is crates/desktop/Cargo.toml's (the one source of truth, see README.md).

  -Test       the TEST variant for test-install.ps1: its own registry GUID, names, folders under
              -TestRoot and a test user data folder; never touches the real install
  -TestRoot   the test variant's folder (default target/installer-test)
  -NoCargo    use target/release/scout-reporter.exe as it is (CI builds it in the test step)

makensis: $env:MAKENSIS, else on PATH, else NSIS in Program Files, else electron-builder's copy in
%LOCALAPPDATA%\electron-builder\Cache.
#>
param(
  [switch]$Test,
  [string]$TestRoot,
  [switch]$NoCargo
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..')).Path

function Find-Makensis {
  if ($env:MAKENSIS -and (Test-Path $env:MAKENSIS)) { return $env:MAKENSIS }
  $cmd = Get-Command makensis -ErrorAction SilentlyContinue
  if ($cmd) { return $cmd.Source }
  $candidates = @(
    (Join-Path ${env:ProgramFiles(x86)} 'NSIS\makensis.exe'),
    (Join-Path $env:ProgramFiles 'NSIS\makensis.exe')
  )
  $cache = Join-Path $env:LOCALAPPDATA 'electron-builder\Cache'
  if (Test-Path $cache) {
    $candidates += Get-ChildItem $cache -Recurse -Filter makensis.exe -ErrorAction SilentlyContinue |
      Where-Object { $_.Directory.Name -ne 'Bin' } | ForEach-Object { $_.FullName }
  }
  foreach ($c in $candidates) { if ($c -and (Test-Path $c)) { return $c } }
  throw 'makensis not found: install NSIS 3 (choco install nsis) or set MAKENSIS.'
}

# The desktop crate's version, as cargo sees it (CARGO_PKG_VERSION in the app).
function Get-DesktopVersion {
  $json = & cargo metadata --no-deps --format-version 1 --manifest-path (Join-Path $root 'Cargo.toml')
  if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
  $pkg = ($json | ConvertFrom-Json).packages | Where-Object { $_.name -eq 'scoutreporter-desktop' }
  if (-not $pkg) { throw 'scoutreporter-desktop not found in the workspace' }
  return $pkg.version
}

# The wizard's side picture (164 x 314): the app icon on the website's light background.
function New-WizardBitmap([string]$path) {
  Add-Type -AssemblyName System.Drawing
  $bmp = New-Object System.Drawing.Bitmap 164, 314, ([System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.Clear([System.Drawing.Color]::FromArgb(0xF4, 0xF6, 0xF9))
  $icon = [System.Drawing.Image]::FromFile((Join-Path $root 'apps\desktop\build\icon.png'))
  $g.DrawImage($icon, 32, 64, 100, 100)
  $icon.Dispose()
  $g.Dispose()
  $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Bmp)
  $bmp.Dispose()
}

$version = Get-DesktopVersion
if ($version -notmatch '^(\d+)\.(\d+)\.(\d+)(-[0-9A-Za-z.-]+)?$') { throw "Unexpected version '$version'" }
$numeric = "$($Matches[1]).$($Matches[2]).$($Matches[3]).0"

if (-not $NoCargo) {
  & cargo build --release --locked -p scoutreporter-desktop --manifest-path (Join-Path $root 'Cargo.toml')
  if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
}
$exe = Join-Path $root 'target\release\scout-reporter.exe'
if (-not (Test-Path $exe)) { throw "$exe is missing: build it first (or drop -NoCargo)." }

$work = Join-Path $root 'target\installer\obj'
New-Item -ItemType Directory -Force $work | Out-Null
$bmpPath = Join-Path $work 'wizard.bmp'
New-WizardBitmap $bmpPath

$defines = @(
  "/DVERSION=$version",
  "/DVERSION_NUMERIC=$numeric",
  "/DAPP_EXE_SRC=$exe",
  "/DROOT=$root",
  "/DWIZARD_BMP=$bmpPath"
)
if ($Test) {
  if (-not $TestRoot) { $TestRoot = Join-Path $root 'target\installer-test' }
  New-Item -ItemType Directory -Force $TestRoot | Out-Null
  $TestRoot = (Resolve-Path $TestRoot).Path
  $outDir = Join-Path $TestRoot 'bin'
  $out = Join-Path $outDir "Scout-Reporter-Setup-$version-test.exe"
  $defines += @(
    '/DTEST',
    '/DAPP_GUID=00000000-test-scout-reporter-installer',
    '/DAPP_ID=com.sebastianfoder.scoutreporter.test',
    '/DPRODUCT_NAME=Scout Reporter Test',
    '/DSHORTCUT_NAME=Scout Reporter Test',
    "/DINSTALL_PARENT=$TestRoot\Programs",
    "/DTEST_USER_DATA=$TestRoot\userdata",
    "/DUPDATER_CACHE=$TestRoot\updater-cache",
    '/DWAIT_SECONDS=8'
  )
} else {
  $outDir = Join-Path $root 'target\installer'
  $out = Join-Path $outDir "Scout-Reporter-Setup-$version.exe"
}
New-Item -ItemType Directory -Force $outDir | Out-Null
$defines += "/DOUT_FILE=$out"

$makensis = Find-Makensis
Write-Host "makensis: $makensis"
& $makensis /V2 /WX @defines (Join-Path $PSScriptRoot 'installer.nsi')
if ($LASTEXITCODE -ne 0) { throw 'makensis failed' }

if (-not $Test) {
  # Same format as `sha256sum file > SHA256SUMS.txt`: lower-case hash, two spaces, name, LF.
  $name = Split-Path $out -Leaf
  $hash = (Get-FileHash -Algorithm SHA256 $out).Hash.ToLowerInvariant()
  $sums = Join-Path $outDir 'SHA256SUMS.txt'
  [System.IO.File]::WriteAllText($sums, "$hash  $name`n", (New-Object System.Text.UTF8Encoding $false))
  Write-Host (Get-Content $sums)
}
Write-Host "Built $out ($version)"
