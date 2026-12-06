<#
.SYNOPSIS
    Builds the Escova 15 MSIX package for the Microsoft Store (or for local sideload tests).

.DESCRIPTION
    1. cargo build --release -p escova15 --target x86_64-pc-windows-msvc
       (crates/game/build.rs embeds packaging/windows/escova15.ico and the version info).
    2. Stages escova15.exe, AppxManifest.xml (identity placeholders filled in) and Assets\.
    3. Generates resources.pri with makepri.exe (maps the unqualified logo paths of the
       manifest to the .scale-* / .targetsize-* PNGs).
    4. Packs the folder with makeappx.exe pack.
    5. Optionally signs the package with signtool.exe for local installs. Store submissions
       are uploaded unsigned: the Store signs them.

    makepri, makeappx and signtool come with the Windows 10/11 SDK. They are looked up in
    -SdkBinDir, then PATH, then the newest "Windows Kits\10\bin\<version>\<arch>" folder.

    Without identity parameters the package gets a development identity (fine for local
    tests, rejected by Partner Center). See docs/MS_STORE.md.

.EXAMPLE
    # Store upload (values from Partner Center > Product management > Product identity)
    .\packaging\windows\build-msix.ps1 -IdentityName "12345YourName.Escova15" `
        -Publisher "CN=01234567-89AB-CDEF-0123-456789ABCDEF" -PublisherDisplayName "Your Name"

.EXAMPLE
    # Local sideload test with a self-signed certificate (created on first use)
    .\packaging\windows\build-msix.ps1 -CreateDevCert -Sign
#>
[CmdletBinding()]
param(
    # Package/Identity/Name from Partner Center.
    [string]$IdentityName = "Escova15.Dev",
    # Package/Identity/Publisher from Partner Center (a distinguished name, "CN=...").
    [string]$Publisher = "CN=Escova15 Dev",
    # Package/Properties/PublisherDisplayName from Partner Center. Also the exe's CompanyName.
    [string]$PublisherDisplayName = "Escova 15 (development build)",
    # Package version, Major.Minor.Build.Revision. Defaults to the workspace version + ".0".
    [string]$Version = "",
    # Rust target triple.
    [string]$Target = "x86_64-pc-windows-msvc",
    # Output folder for the staging directory, the .msix and the dev certificate
    # (default: packaging\windows\out, git-ignored).
    [string]$OutDir = "",
    # Folder that holds makeappx.exe / makepri.exe / signtool.exe, if not auto-detected.
    [string]$SdkBinDir = "",
    # Reuse the existing release build instead of running cargo.
    [switch]$SkipBuild,
    # Sign the .msix with -CertPath (local sideload tests only).
    [switch]$Sign,
    # Code-signing certificate (.pfx). Its subject must equal -Publisher.
    [string]$CertPath = "",
    # Password of the .pfx (if any).
    [string]$CertPassword = "",
    # Create a self-signed code-signing certificate for -Publisher at -CertPath when missing.
    [switch]$CreateDevCert
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$here = $PSScriptRoot

function Invoke-Native {
    param([string]$Exe, [string[]]$Arguments)
    Write-Host "> $(Split-Path -Leaf $Exe) $($Arguments -join ' ')" -ForegroundColor DarkGray
    & $Exe @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$(Split-Path -Leaf $Exe) failed with exit code $LASTEXITCODE" }
}

function Find-SdkTool {
    param([string]$Name)
    if ($SdkBinDir) {
        $p = Join-Path $SdkBinDir $Name
        if (Test-Path $p) { return $p }
        throw "$Name not found in -SdkBinDir '$SdkBinDir'"
    }
    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }

    $kitRoots = @()
    foreach ($key in @("HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots",
                       "HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows Kits\Installed Roots")) {
        $item = Get-ItemProperty -Path $key -Name KitsRoot10 -ErrorAction SilentlyContinue
        if ($item) { $kitRoots += $item.KitsRoot10 }
    }
    foreach ($pf in @(${env:ProgramFiles(x86)}, $env:ProgramFiles)) {
        if ($pf) { $kitRoots += (Join-Path $pf "Windows Kits\10") }
    }
    $archs = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { @("arm64", "x64", "x86") } else { @("x64", "x86") }

    foreach ($kit in ($kitRoots | Select-Object -Unique)) {
        $bin = Join-Path $kit "bin"
        if (-not (Test-Path $bin)) { continue }
        $versions = Get-ChildItem -Path $bin -Directory |
            Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } |
            Sort-Object { [version]$_.Name } -Descending
        foreach ($dir in (@($versions | ForEach-Object { $_.FullName }) + @($bin))) {
            foreach ($arch in $archs) {
                $p = Join-Path $dir "$arch\$Name"
                if (Test-Path $p) { return $p }
            }
        }
    }
    throw "$Name not found. Install the Windows 10/11 SDK (Visual Studio Installer > Individual components > Windows SDK) or pass -SdkBinDir."
}

function Get-WorkspaceVersion {
    $toml = Get-Content -Raw -Path (Join-Path $root "Cargo.toml")
    $m = [regex]::Match($toml, '(?ms)^\[workspace\.package\][^\[]*?^\s*version\s*=\s*"(\d+)\.(\d+)\.(\d+)')
    if (-not $m.Success) { throw "Could not read [workspace.package] version from Cargo.toml; pass -Version." }
    return "$($m.Groups[1].Value).$($m.Groups[2].Value).$($m.Groups[3].Value).0"
}

# --- parameters
if (-not $Version) { $Version = Get-WorkspaceVersion }
if ($Version -notmatch '^\d+\.\d+\.\d+\.\d+$') { throw "-Version must look like 1.2.3.0 (got '$Version')" }
foreach ($part in $Version.Split(".")) {
    if ([int64]$part -gt 65535) { throw "Each part of -Version must be at most 65535 (got '$Version')" }
}
if (-not $Version.EndsWith(".0")) { Write-Warning "The Store requires the last version number to be 0 (got $Version)." }
if ($Publisher -notmatch '^CN=') { throw "-Publisher must be a distinguished name such as 'CN=01234567-89AB-...' (copy it from Partner Center)." }
if ($IdentityName -notmatch '^[A-Za-z0-9.\-]{3,50}$') { throw "-IdentityName may only contain letters, digits, '.' and '-' (3-50 characters)." }
if ($IdentityName -eq "Escova15.Dev") {
    Write-Warning "Using the development identity (Escova15.Dev / $Publisher). Pass -IdentityName, -Publisher and -PublisherDisplayName from Partner Center for a Store upload."
}
if (-not $OutDir) { $OutDir = Join-Path $here "out" }
$OutDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutDir)
$staging = Join-Path $OutDir "staging"
$msix = Join-Path $OutDir "Escova15_${Version}_x64.msix"

# --- 1. build
if (-not $SkipBuild) {
    # crates/game/build.rs writes it into the exe's CompanyName / LegalCopyright.
    $oldCompany = $env:ESCOVA_COMPANY_NAME
    $env:ESCOVA_COMPANY_NAME = $PublisherDisplayName
    Push-Location $root
    try {
        Invoke-Native "cargo" @("build", "--release", "-p", "escova15", "--target", $Target)
    } finally {
        Pop-Location
        $env:ESCOVA_COMPANY_NAME = $oldCompany
    }
}
$targetDir = $env:CARGO_TARGET_DIR
if (-not $targetDir) { $targetDir = Join-Path $root "target" }
$exe = Join-Path $targetDir "$Target\release\escova15.exe"
if (-not (Test-Path $exe)) { throw "Missing $exe (build failed or -SkipBuild without a previous build)." }

# --- 2. stage
$assets = Join-Path $here "Assets"
if (-not (Test-Path (Join-Path $assets "Square150x150Logo.scale-100.png"))) {
    throw "Missing $assets. Generate it with: cargo run -p escova-art --example store_assets --release"
}
if (Test-Path $staging) { Remove-Item -Recurse -Force $staging }
New-Item -ItemType Directory -Force -Path (Join-Path $staging "Assets") | Out-Null
Copy-Item $exe $staging
Copy-Item (Join-Path $assets "*.png") (Join-Path $staging "Assets")

[xml]$manifest = Get-Content -Raw -Encoding UTF8 -Path (Join-Path $here "AppxManifest.xml")
$ns = New-Object System.Xml.XmlNamespaceManager($manifest.NameTable)
$ns.AddNamespace("m", "http://schemas.microsoft.com/appx/manifest/foundation/windows10")
$identity = $manifest.SelectSingleNode("/m:Package/m:Identity", $ns)
$identity.SetAttribute("Name", $IdentityName)
$identity.SetAttribute("Publisher", $Publisher)
$identity.SetAttribute("Version", $Version)
$displayName = $manifest.SelectSingleNode("/m:Package/m:Properties/m:PublisherDisplayName", $ns)
$displayName.InnerText = $PublisherDisplayName
foreach ($c in @($manifest.SelectNodes("//comment()"))) { [void]$c.ParentNode.RemoveChild($c) }
if ($manifest.OuterXml -cmatch '__[A-Z_]+__') { throw "Unreplaced placeholder $($Matches[0]) in AppxManifest.xml" }
$manifestOut = Join-Path $staging "AppxManifest.xml"
$manifest.Save($manifestOut)

# --- 3. resources.pri
$makepri = Find-SdkTool "makepri.exe"
$priConfig = Join-Path $OutDir "priconfig.xml"
Invoke-Native $makepri @("createconfig", "/cf", $priConfig, "/dq", "lang-en-US", "/pv", "10.0.0", "/o")
# One package for every scale and language: drop the resource-pack splitting meant for bundles.
[xml]$cfg = Get-Content -Raw -Path $priConfig
foreach ($p in @($cfg.SelectNodes("//packaging"))) { [void]$p.ParentNode.RemoveChild($p) }
$cfg.Save($priConfig)
Invoke-Native $makepri @("new", "/pr", $staging, "/cf", $priConfig, "/mn", $manifestOut, "/of", (Join-Path $staging "resources.pri"), "/o")

# --- 4. pack
$makeappx = Find-SdkTool "makeappx.exe"
if (Test-Path $msix) { Remove-Item -Force $msix }
Invoke-Native $makeappx @("pack", "/d", $staging, "/p", $msix, "/o")

# --- 5. sign (local tests only)
if ($Sign -or $CreateDevCert) {
    # Certificates made by -CreateDevCert (and the default one) use this password.
    if (-not $CertPassword -and ($CreateDevCert -or -not $CertPath)) { $CertPassword = "escova15" }
    if (-not $CertPath) { $CertPath = Join-Path $OutDir "escova15-dev.pfx" }
    $CertPath = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($CertPath)
    if (-not (Test-Path $CertPath)) {
        if (-not $CreateDevCert) { throw "Certificate $CertPath not found (pass -CertPath, or -CreateDevCert to make a self-signed one)." }
        Write-Host "Creating a self-signed code-signing certificate for $Publisher" -ForegroundColor Cyan
        $cert = New-SelfSignedCertificate -Type Custom -Subject $Publisher -KeyUsage DigitalSignature `
            -FriendlyName "Escova 15 local MSIX signing" -CertStoreLocation "Cert:\CurrentUser\My" `
            -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
        $secure = ConvertTo-SecureString -String $CertPassword -Force -AsPlainText
        Export-PfxCertificate -Cert $cert -FilePath $CertPath -Password $secure | Out-Null
        $cer = [System.IO.Path]::ChangeExtension($CertPath, ".cer")
        Export-Certificate -Cert $cert -FilePath $cer | Out-Null
        Write-Host "Certificate: $CertPath (password '$CertPassword'), public part: $cer" -ForegroundColor Cyan
        Write-Host "Trust it once (elevated): Import-Certificate -FilePath '$cer' -CertStoreLocation Cert:\LocalMachine\TrustedPeople" -ForegroundColor Cyan
    }
    $pfx = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2($CertPath, $CertPassword)
    if ($pfx.Subject -ne $Publisher) {
        Write-Warning "Certificate subject '$($pfx.Subject)' differs from -Publisher '$Publisher': signing fails (0x8007000B). Use another -CertPath with -CreateDevCert."
    }
    $signtool = Find-SdkTool "signtool.exe"
    $signArgs = @("sign", "/fd", "SHA256", "/a", "/f", $CertPath)
    if ($CertPassword) { $signArgs += @("/p", $CertPassword) }
    Invoke-Native $signtool ($signArgs + @($msix))
}

Write-Host ""
Write-Host "Package: $msix" -ForegroundColor Green
Write-Host "  Identity  $IdentityName  $Version"
Write-Host "  Publisher $Publisher ($PublisherDisplayName)"
if ($Sign -or $CreateDevCert) {
    Write-Host "Install:   Add-AppxPackage -Path '$msix'"
} else {
    Write-Host "Unsigned: upload it to Partner Center, or rerun with -Sign / -CreateDevCert to install it locally."
}
