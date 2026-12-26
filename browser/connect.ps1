param(
  [Parameter(Mandatory=$true)][ValidateSet("Chrome","Edge","Firefox","Brave","Chromium","Vivaldi","Opera")] [string]$Browser,
  [ValidatePattern('^[a-p]{32}$')] [string]$Id = 'lhpojfgmhohejeeeadbdmbicphlkahcf',
  [switch]$Disconnect
)
$ErrorActionPreference = 'Stop'
$Vendor = @{
    Chrome = "Google\Chrome"; Edge = "Microsoft\Edge"; Firefox = "Mozilla"
    Brave = "BraveSoftware\Brave-Browser"; Chromium = "Chromium"
    Vivaldi = "Vivaldi"; Opera = "Opera Software"
}[$Browser]
$Key = "HKCU:\Software\$Vendor\NativeMessagingHosts\app.nut.download"
$Config = Join-Path $env:LOCALAPPDATA "Nut\bridge-$Browser.json"
if ($Disconnect) {
    if ((Test-Path -LiteralPath $Key) -and (Get-Item -LiteralPath $Key).GetValue("") -eq $Config) {
        Remove-Item -LiteralPath $Key
    }
    if (Test-Path -LiteralPath $Config) {Remove-Item -LiteralPath $Config}
    Write-Output "Disconnected Nut from $Browser."
    return
}
$Folder = Split-Path -Parent $PSScriptRoot
$Bridge = (Resolve-Path -LiteralPath (Join-Path $Folder "nut-bridge.exe")).Path
if (!(Test-Path -LiteralPath (Join-Path $Folder "Nut.exe"))) {throw "Missing Nut.exe"}
$Manifest = @{
    name = "app.nut.download"
    description = "Nut link receiver"
    path = $Bridge
    type = "stdio"
}
if ($Browser -eq "Firefox") {
    $Manifest.allowed_extensions = @("integration@nut-download-manager.local")
} else {
    $Manifest.allowed_origins = @("chrome-extension://$($Id.ToLowerInvariant())/")
}
$null = New-Item -ItemType Directory -Force -Path (Split-Path -Parent $Config)
[IO.File]::WriteAllText($Config,($Manifest | ConvertTo-Json),[Text.UTF8Encoding]::new($false))
$null = New-Item -Path $Key -Force
Set-Item -LiteralPath $Key -Value $Config
Write-Output "Connected Nut to $Browser for this Windows account."
