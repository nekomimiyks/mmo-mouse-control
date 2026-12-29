param(
    [string]$MakeAppx = $env:MAKEAPPX,
    [string]$PackageIdentityName = $env:MMO_STORE_PACKAGE_IDENTITY_NAME,
    [string]$PublisherDisplayName = $env:MMO_STORE_PUBLISHER_DISPLAY_NAME,
    [string]$Executable = (Join-Path $PSScriptRoot '実行ファイル/MMOMouseControl.exe'),
    [string]$OutputDirectory = (Join-Path $PSScriptRoot 'dist'),
    [string]$MakePri = $env:MAKEPRI
)

if ($PackageIdentityName -cnotmatch '^[A-Za-z0-9.-]{3,50}$' -or
    [string]::IsNullOrWhiteSpace($PublisherDisplayName)) {
    throw 'Set PackageIdentityName and PublisherDisplayName to the values in Partner Center Product identity.'
}
$escapedPublisherDisplayName = [System.Security.SecurityElement]::Escape($PublisherDisplayName)

$ErrorActionPreference = 'Stop'
if (-not $MakeAppx) {
    $sdk = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $MakeAppx = Get-ChildItem -Path "$sdk/*/x64/makeappx.exe" -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
}
if (-not $MakeAppx) { throw 'Set MAKEAPPX to the Windows SDK makeappx.exe path.' }
if (-not $MakePri) {
    $MakePri = Join-Path (Split-Path -Parent (Get-Command $MakeAppx -ErrorAction Stop).Source) 'makepri.exe'
}
if (-not (Get-Command $MakePri -ErrorAction SilentlyContinue)) { throw 'Set MAKEPRI to the Windows SDK makepri.exe path.' }

function Write-LogoPng($Icon, [int]$Size, [string]$Path) {
    $bitmap = [Drawing.Bitmap]::new($Size, $Size, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.CompositingMode = [Drawing.Drawing2D.CompositingMode]::SourceCopy
        $graphics.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $graphics.DrawImage($Icon, 0, 0, $Size, $Size)
        $bitmap.Save($Path, [Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}

$exe = (Resolve-Path -LiteralPath $Executable).Path
$manifest = Join-Path $PSScriptRoot 'source/Cargo.toml'
$version = [regex]::Match((Get-Content -LiteralPath $manifest -Raw), '(?m)^version = "(\d+\.\d+\.\d+)"').Groups[1].Value
if (-not $version) { throw 'The application version is missing.' }
$dist = $OutputDirectory
New-Item -ItemType Directory -Path $dist -Force | Out-Null
$dist = (Resolve-Path -LiteralPath $dist).Path
$stage = Join-Path $dist ('msix-' + [Guid]::NewGuid().ToString('N'))
$assets = Join-Path $stage 'Assets'
$output = Join-Path $dist "MMOMouseControl-$version-x64.msix"

try {
    New-Item -ItemType Directory -Path $assets -Force | Out-Null
    Add-Type -AssemblyName System.Drawing
    $icon = [Drawing.Image]::FromFile((Join-Path $PSScriptRoot 'source/assets/icon.png'))
    try {
        foreach ($logo in @(@('StoreLogo',50), @('Square44x44Logo',44), @('Square150x150Logo',150))) {
            foreach ($scale in 100,125,150,200,400) {
                $size = [Math]::Ceiling($logo[1] * $scale / 100)
                Write-LogoPng $icon $size (Join-Path $assets ($logo[0] + ".scale-$scale.png"))
            }
        }
        # Shell surfaces request exact pixel sizes and a theme-specific unplated form.
        foreach ($size in 16,20,24,30,32,36,40,48,60,64,72,80,96,256) {
            $base = Join-Path $assets "Square44x44Logo.targetsize-$size"
            Write-LogoPng $icon $size "$base.png"
            foreach ($form in 'unplated','lightunplated') {
                Copy-Item -LiteralPath "$base.png" -Destination "${base}_altform-$form.png"
            }
        }
    } finally { $icon.Dispose() }
    @"
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
         xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
         xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
         IgnorableNamespaces="uap rescap">
  <Identity Name="$PackageIdentityName" Publisher="CN=5AE6A6DC-E993-473F-B455-E28AB21B84A6" Version="$version.0" ProcessorArchitecture="x64" />
  <Properties>
    <DisplayName>ms-resource:AppTitle</DisplayName>
    <PublisherDisplayName>$escapedPublisherDisplayName</PublisherDisplayName>
    <Logo>Assets\StoreLogo.png</Logo>
  </Properties>
  <Resources><Resource Language="ja-JP" /><Resource Language="en-US" /><Resource Language="ko-KR" /><Resource Language="zh-CN" /><Resource Language="zh-TW" /><Resource Language="de-DE" /><Resource Language="fr-FR" /><Resource Language="es-ES" /><Resource Language="pt-BR" /></Resources>
  <Dependencies><TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0" /></Dependencies>
  <Applications>
    <Application Id="App" Executable="MMOMouseControl.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="ms-resource:AppTitle" Description="Configure supported MMO mice on Windows"
          Square150x150Logo="Assets\Square150x150Logo.png" Square44x44Logo="Assets\Square44x44Logo.png" BackgroundColor="transparent" />
    </Application>
  </Applications>
  <Capabilities><rescap:Capability Name="runFullTrust" /></Capabilities>
</Package>
"@ | Set-Content -LiteralPath (Join-Path $stage 'AppxManifest.xml') -Encoding utf8
    # Index from the package root to preserve the manifest's Files/Assets/ paths.
    # Omit autoResourcePackage so every scale stays in this single MSIX.
    $config = "$stage.xml"
    @'
<resources targetOsVersion="10.0.0" majorVersion="1">
  <index root="\" startIndexAt="\">
    <default><qualifier name="Language" value="en-US"/><qualifier name="Scale" value="100"/></default>
    <indexer-config type="folder" foldernameAsQualifier="true" filenameAsQualifier="true" qualifierDelimiter="."/>
    <indexer-config type="resw" convertDotsToSlashes="true" initialPath=""/>
  </index>
</resources>
'@ | Set-Content -LiteralPath $config -Encoding utf8
    & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /platform:x64 /define:STORE_BUILD,SHORTCUT_HELPER /codepage:65001 "/out:$stage\StoreShortcut.exe" "$PSScriptRoot\docs\store\StoreShortcut.cs"
    if ($LASTEXITCODE) { throw 'StoreShortcut compilation failed' }
    # Skip legacy installs even when they never wrote settings.
    [DateTime]::UtcNow.Ticks | Set-Content -Encoding ASCII -LiteralPath (Join-Path $stage 'shortcut-build.txt')
    # The same names are used for Partner Center reservations and Windows shell entries.
    foreach ($row in Import-Csv -Encoding UTF8 -LiteralPath (Join-Path $PSScriptRoot 'docs\store\titles.csv')) {
        $folder = New-Item -ItemType Directory -Force -Path (Join-Path $stage ("Strings\" + $row.Language))
        $title = [Security.SecurityElement]::Escape($row.Title)
        '<root><data name="AppTitle" xml:space="preserve"><value>' + $title + '</value></data></root>' |
            Set-Content -Encoding UTF8 -LiteralPath (Join-Path $folder.FullName 'Resources.resw')
    }
    & $MakePri new /pr $stage /cf $config /mn (Join-Path $stage 'AppxManifest.xml') /of (Join-Path $stage 'resources.pri') /o
    if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath (Join-Path $stage 'resources.pri'))) {
        throw 'MakePri could not index the Store icons.'
    }
    Copy-Item -LiteralPath $exe,(Join-Path $PSScriptRoot 'LICENSE'),(Join-Path $PSScriptRoot 'THIRD_PARTY.md') -Destination $stage
    & $MakeAppx pack /d $stage /p $output /o
    if ($LASTEXITCODE -ne 0) { throw 'MakeAppx could not create the Store package.' }
    Write-Output $output
} finally {
    if (Test-Path -LiteralPath "$stage.xml" -PathType Leaf) { Remove-Item -LiteralPath "$stage.xml" }
    if (Test-Path -LiteralPath $stage -PathType Container) {
        $resolved = (Resolve-Path -LiteralPath $stage).Path
        if ($resolved -eq $stage -and (Split-Path -Parent $resolved) -eq $dist) {
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    }
}
