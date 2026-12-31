param(
  [Parameter(Mandatory = $true)][string]$Out
)

$ErrorActionPreference = "Stop"
$repository = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$dest = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
$target = "x86_64-pc-windows-msvc"
$oldVersion = $env:YUKON_RELEASE_VERSION
$oldStrip = $env:CARGO_PROFILE_RELEASE_STRIP
. (Join-Path $PSScriptRoot "pe-imports.ps1")
Push-Location $repository
try {
  $env:YUKON_RELEASE_VERSION = & (Join-Path $PSScriptRoot "project-version.ps1")
  $env:CARGO_PROFILE_RELEASE_STRIP = "none"
  & rustup target add $target
  if ($LASTEXITCODE) { throw "Cannot prepare the pinned Rust toolchain for $target" }
  & cargo build --locked --release --target $target -p yukon-app-host
  if ($LASTEXITCODE) { throw "Building yukon-app-host failed ($LASTEXITCODE)" }

  $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "target" }
  $release = Join-Path $targetDir "$target\release"
  New-Item -ItemType Directory -Force -Path $dest | Out-Null
  & (Join-Path $PSScriptRoot "update-verify.ps1") -Cpu x64 -Out $dest
  foreach ($name in @("yukon_app_host.dll", "yukon_app_host.pdb")) {
    Copy-Item -LiteralPath (Join-Path $release $name) -Destination $dest -Force
  }
  $hostDll = Join-Path $dest "yukon_app_host.dll"
  $verifier = Join-Path $dest "yukon-update-verify.exe"
  foreach ($file in @($hostDll, $verifier)) {
    if ((Read-PeFile $file).Cpu -ne "x64") { throw "Expected an x64 image at $file" }
  }
  & node scripts/windows/app-symbols.mjs check $hostDll "$dest/yukon_app_host.pdb" $verifier "$dest/yukon_update_verify.pdb"
  if ($LASTEXITCODE) { throw "Windows symbols do not match the compiled images" }
  Get-FileHash -Algorithm SHA256 -LiteralPath $hostDll, $verifier | Format-List
} finally {
  $env:YUKON_RELEASE_VERSION = $oldVersion
  $env:CARGO_PROFILE_RELEASE_STRIP = $oldStrip
  Pop-Location
}
