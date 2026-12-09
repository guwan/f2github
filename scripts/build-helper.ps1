param(
  [string]$Target = 'x86_64-pc-windows-msvc'
)

$ErrorActionPreference = 'Stop'

cargo build --release --manifest-path helper/Cargo.toml --target $Target
if ($LASTEXITCODE -ne 0) { throw 'helper build failed' }

$source = Join-Path (Join-Path 'target' $Target) 'release/f2gh-helper.exe'
$destination = Join-Path 'src-tauri' ('binaries/f2gh-helper-' + $Target + '.exe')
New-Item -ItemType Directory -Force -Path (Split-Path $destination) | Out-Null
Copy-Item -Path $source -Destination $destination -Force
Write-Host "helper ready: $destination"
