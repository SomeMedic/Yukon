$ErrorActionPreference = "Stop"
$fixture = Join-Path ([System.IO.Path]::GetTempPath()) ("yukon engine " + [guid]::NewGuid().ToString("N"))

function Expect-Failure([string]$message, [scriptblock]$action) {
  try {
    & $action
  } catch {
    if ($_.Exception.Message -like "*$message*") { return }
    throw
  }
  throw "Expected an error containing '$message'"
}

try {
  $folder = Join-Path $fixture "chrome-win"
  $archive = Join-Path $fixture "local engine.zip"
  $pin = Join-Path $fixture "engine/prebuilt.json"
  $out = Join-Path $fixture "unpacked"
  $fetch = Join-Path $fixture "fetch-engine.ps1"
  New-Item -ItemType Directory -Path $folder, (Split-Path -Parent $pin) -Force | Out-Null
  Copy-Item -LiteralPath "$PSScriptRoot/fetch-engine.ps1", "$PSScriptRoot/pe-imports.ps1" -Destination $fixture
  Copy-Item -LiteralPath "$env:SystemRoot/System32/where.exe" -Destination "$folder/chrome.exe"
  Copy-Item -LiteralPath "$env:SystemRoot/System32/kernel32.dll" -Destination "$folder/chrome.dll"
  Compress-Archive -LiteralPath $folder -DestinationPath $archive
  $entry = @{asset = "yukon-chromium-win-x64.zip"; sha256 = (Get-FileHash -LiteralPath $archive).Hash}
  @{x64 = $entry; arm64 = $entry} | ConvertTo-Json | Set-Content -LiteralPath $pin
  Expect-Failure "No public engine release" { & $fetch -Cpu x64 -Out $out }
  Expect-Failure "expected arm64" { & $fetch -Cpu arm64 -Archive $archive -Out $out }
  & $fetch -Cpu x64 -Archive $archive -Out $out
  foreach ($name in @("chrome.exe", "chrome.dll")) {
    if ((Get-FileHash -LiteralPath "$out/$name").Hash -ne (Get-FileHash -LiteralPath "$folder/$name").Hash) {
      throw "Extraction changed $name"
    }
  }
  Expect-Failure "not empty" { & $fetch -Cpu x64 -Archive $archive -Out $out }
  Add-Content -LiteralPath $archive -Value "modified"
  $rejected = Join-Path $fixture "rejected"
  Expect-Failure "has SHA-256" { & $fetch -Cpu x64 -Archive $archive -Out $rejected }
  if (Get-ChildItem -LiteralPath $rejected -Force) { throw "Extracted a modified archive" }
  Write-Host "Passed local engine archive checks"
} finally {
  Remove-Item -LiteralPath $fixture -Recurse -Force -ErrorAction SilentlyContinue
}
