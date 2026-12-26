param([Parameter(Mandatory=$true)][string]$Destination)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$shared = Join-Path $PSScriptRoot 'extension'
$sourceFiles = @('background.js','panel.js','start.js','nut-16.png','nut-32.png','nut-48.png','nut-128.png')
foreach ($folder in 'extension','firefox') {
    $dir = Join-Path $Destination $folder
    $null = New-Item -ItemType Directory -Force -Path $dir
    $manifest = Join-Path $PSScriptRoot "$folder\manifest.json"
    $files = @($manifest, (Join-Path $root 'LICENSE')) + @($sourceFiles | ForEach-Object {Join-Path $shared $_})
    $paths = foreach ($file in $files) {
        $path = Join-Path $dir (Split-Path -Leaf $file)
        if ([IO.Path]::GetFullPath($file) -ne [IO.Path]::GetFullPath($path)) {
            Copy-Item -LiteralPath $file -Destination $path -Force
        }
        $path
    }
    $zip = if ($folder -eq 'extension') { 'Nut-Chromium.zip' } else { 'Nut-Firefox.zip' }
    Compress-Archive -LiteralPath $paths -DestinationPath (Join-Path $Destination $zip) -Force
}
