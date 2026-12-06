param(
  [string]$Password = 'f2github-dev',
  [int]$Years = 2
)

$ErrorActionPreference = 'Stop'

$dir = Join-Path (Get-Location) 'certs'
New-Item -ItemType Directory -Force -Path $dir | Out-Null

$rsa = [System.Security.Cryptography.RSA]::Create(2048)
$request = [System.Security.Cryptography.X509Certificates.CertificateRequest]::new(
  'CN=f2github Self-Signed Development',
  $rsa,
  [System.Security.Cryptography.HashAlgorithmName]::SHA256,
  [System.Security.Cryptography.RSASignaturePadding]::Pkcs1
)

$request.CertificateExtensions.Add(
  [System.Security.Cryptography.X509Certificates.X509BasicConstraintsExtension]::new($false, $false, 0, $true)
)
$request.CertificateExtensions.Add(
  [System.Security.Cryptography.X509Certificates.X509KeyUsageExtension]::new(
    [System.Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature,
    $false
  )
)
$eku = [System.Security.Cryptography.OidCollection]::new()
$eku.Add([System.Security.Cryptography.Oid]::new('1.3.6.1.5.5.7.3.3')) | Out-Null
$request.CertificateExtensions.Add(
  [System.Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension]::new($eku, $false)
)

$cert = $request.CreateSelfSigned((Get-Date).AddDays(-1), (Get-Date).AddYears($Years))
$pfx = Join-Path $dir 'f2github-selfsigned.pfx'
[System.IO.File]::WriteAllBytes(
  $pfx,
  $cert.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Pfx, $Password)
)

# 自签名证书默认不受信任；导入当前用户的受信任根，Set-AuthenticodeSignature 才能成功。
# 只影响当前 Windows 用户，用于本地/CI 测试，不要在其他机器上信任这张证书。
$rootStore = [System.Security.Cryptography.X509Certificates.X509Store]::new(
  [System.Security.Cryptography.X509Certificates.StoreName]::Root,
  [System.Security.Cryptography.X509Certificates.StoreLocation]::CurrentUser
)
$rootStore.Open([System.Security.Cryptography.X509Certificates.OpenFlags]::ReadWrite)
$rootStore.Add($cert)
$rootStore.Close()

Write-Host "created $pfx"
Write-Host "thumbprint $($cert.Thumbprint)"
