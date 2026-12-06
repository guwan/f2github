param(
  [Parameter(Mandatory = $true)]
  [string]$FilePath
)

$ErrorActionPreference = 'Stop'

$projectRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$pfx = Join-Path $projectRoot 'certs/f2github-selfsigned.pfx'
$password = if ($env:F2GH_CERT_PASSWORD) { $env:F2GH_CERT_PASSWORD } else { 'f2github-dev' }

if (-not (Test-Path $pfx)) {
  throw "self-signed certificate not found: $pfx"
}

$cert = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new(
  $pfx,
  $password,
  [System.Security.Cryptography.X509Certificates.X509KeyStorageFlags]::Exportable
)

if (-not (Test-Path $FilePath)) {
  $candidate = Join-Path (Join-Path $projectRoot 'src-tauri') $FilePath
  if (Test-Path $candidate) {
    $FilePath = $candidate
  }
}

Set-AuthenticodeSignature -FilePath $FilePath -Certificate $cert -HashAlgorithm SHA256 | Out-Null
