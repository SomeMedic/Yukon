param(
  [Parameter(Mandatory = $true)][string]$EngineArchive,
  [string]$Out = "",
  [string]$ShellDir = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$version = & (Join-Path $PSScriptRoot "project-version.ps1")
$buildLine = Select-String -LiteralPath (Join-Path $root "version.env") -Pattern '^YUKON_BUILD=([1-9][0-9]*)$'
if (@($buildLine).Count -ne 1) { throw "Expected one positive YUKON_BUILD in version.env" }
$build = [int]$buildLine.Matches[0].Groups[1].Value
$engineApi = Get-FileHash -LiteralPath (Join-Path $PSScriptRoot "engine/inputs/EngineApi.h")
$appApi = Get-FileHash -LiteralPath (Join-Path $root "crates/yukon-engine/include/yukon_engine_api.h")
if ($engineApi.Hash -ne $appApi.Hash) { throw "The Windows engine and app use different API headers" }

if (-not $Out) {
  $Out = Join-Path $root "target/windows-x64/$version-$build"
}
$dest = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
if ((Test-Path -LiteralPath $dest) -and (Get-ChildItem -LiteralPath $dest -Force | Select-Object -First 1)) {
  throw "Use an empty output folder. Keeping the existing build in '$dest'."
}

$archive = (Resolve-Path -LiteralPath $EngineArchive).Path
if ($ShellDir) { $ShellDir = (Resolve-Path -LiteralPath $ShellDir).Path }
$scratch = Join-Path ([System.IO.Path]::GetTempPath()) ("yukon-win-" + [guid]::NewGuid().ToString("N"))
$oldVendor = $env:UBO_VENDOR_DIR
$oldLocked = $env:UBO_LOCKED
$oldUtf8 = $env:PYTHONUTF8
New-Item -ItemType Directory -Path $scratch | Out-Null
Push-Location $root
try {
  $engine = Join-Path $scratch "engine"
  & "$PSScriptRoot/fetch-engine.ps1" -Cpu x64 -Archive $archive -Out $engine
  if (-not $ShellDir) {
    $ShellDir = Join-Path $scratch "bins"
    & "$PSScriptRoot/build-shell.ps1" -Out $ShellDir
  }
  $bash = Get-Command git.exe -CommandType Application | ForEach-Object {
    Join-Path (Split-Path -Parent (Split-Path -Parent $_.Source)) "bin/bash.exe"
  } | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
  if (-not $bash) { throw "Git for Windows with Bash is required" }
  $env:UBO_VENDOR_DIR = (Join-Path $scratch "vendor").Replace('\', '/')
  $env:UBO_LOCKED = "1"
  $env:PYTHONUTF8 = "1"
  & $bash "crates/yukon-app/resources/ubo.sh"
  if ($LASTEXITCODE) { throw "Preparing the pinned uBlock Origin failed ($LASTEXITCODE)" }

  $ubo = Join-Path $scratch "vendor/ubo/ext"
  & node "$PSScriptRoot/stage-phishing.mjs" $ubo
  if ($LASTEXITCODE) { throw "Staging the offline phishing list failed ($LASTEXITCODE)" }

  $app = Join-Path $scratch "Yukon"
  $assemble = @{
    Engine = $engine
    AppDll = Join-Path $ShellDir "yukon_app_host.dll"
    UpdateVerify = Join-Path $ShellDir "yukon-update-verify.exe"
    UboDir = $ubo
    Out = $app
    Version = $version
    Build = $build
    Shippable = $true
  }
  & "$PSScriptRoot/assemble-gpui.ps1" @assemble
  & "$PSScriptRoot/dependency-check.ps1" -App $app
  & "$PSScriptRoot/smoke-gpui.ps1" -App $app -Out "$scratch/smoke" -ExpectedVersion $version
  & "$PSScriptRoot/make-installer.ps1" -Cpu x64 -Source $app -Out "$scratch/setup" -Version $version
  $setupName = "Yukon-Setup-x64.exe"
  $hash = (Get-FileHash -LiteralPath "$scratch/setup/$setupName" -Algorithm SHA256).Hash.ToLowerInvariant()
  New-Item -ItemType Directory -Force -Path $dest | Out-Null
  Copy-Item -LiteralPath "$scratch/setup/$setupName" -Destination $dest
  Copy-Item -LiteralPath "$app/Yukon.build.json" -Destination $dest
  Set-Content -LiteralPath "$dest/SHA256SUMS" -Value "$hash  $setupName" -Encoding ascii
  Write-Host "Yukon $version ($build) x64, $dest/$setupName, SHA-256 $hash"
} finally {
  $env:UBO_VENDOR_DIR = $oldVendor
  $env:UBO_LOCKED = $oldLocked
  $env:PYTHONUTF8 = $oldUtf8
  Pop-Location
  Remove-Item -LiteralPath $scratch -Recurse -Force -ErrorAction SilentlyContinue
}
