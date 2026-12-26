param(
    [ValidatePattern('^https://github\.com/[A-Za-z0-9_-]+/[A-Za-z0-9_.-]+$')]
    [string]$Repository,
    [ValidateSet('x64','arm64')]
    [string]$Architecture = 'x64'
)
$ErrorActionPreference = 'Stop'
$stage = $null
Push-Location $PSScriptRoot
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cannot read Cargo metadata.' }
    $version = $metadata.packages[0].version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a numeric major.minor.patch version.' }
    foreach ($folder in 'extension','firefox') {
        $manifest = Get-Content -Raw -LiteralPath "browser\$folder\manifest.json" | ConvertFrom-Json
        if ($manifest.version -ne $version) { throw "Update browser/$folder/manifest.json to $version." }
    }

    # Keep workstation paths out of panic messages embedded in the public binaries.
    $flags = @("--remap-path-prefix=$env:USERPROFILE=/user",
               "--remap-path-prefix=$PSScriptRoot=/nut",
               "--remap-path-prefix=$($metadata.target_directory)=/build")
    if ($env:CARGO_HOME) { $flags += "--remap-path-prefix=$env:CARGO_HOME=/cargo" }
    if ($oldFlags) { $flags += $oldFlags }
    elseif ($env:RUSTFLAGS) { $flags += $env:RUSTFLAGS -split ' +' }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    $target = if ($Architecture -eq 'arm64') { 'aarch64-pc-windows-msvc' } else { 'x86_64-pc-windows-msvc' }
    cargo build --locked --release --bins --target $target
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
    $bin = Join-Path $metadata.target_directory "$target\release"
    if ((Get-Item -LiteralPath "$bin\nut.exe").VersionInfo.ProductVersion -ne $version) {
        throw 'Missing or incorrect executable version. Check the Windows SDK resource compiler.'
    }

    # Use a fresh staging directory so old files and local settings cannot leak into a ZIP.
    $stage = Join-Path $PSScriptRoot ("target\package-" + [guid]::NewGuid().ToString('N'))
    $app = Join-Path $stage 'app'
    $browser = Join-Path $app 'browser'
    $docs = Join-Path $app 'docs'
    $out = Join-Path $PSScriptRoot "release\v$version"
    $null = New-Item -ItemType Directory -Path $browser,$docs,$out -Force
    Copy-Item -LiteralPath "$bin\nut.exe" -Destination "$app\Nut.exe"
    Copy-Item -LiteralPath "$bin\nut-bridge.exe",'LICENSE','README.md','THIRD_PARTY_NOTICES.txt' -Destination $app
    Copy-Item -LiteralPath 'docs\progress.png','docs\completion.png','docs\RELEASING.md' -Destination $docs
    Copy-Item -LiteralPath 'browser\README.md','browser\Connect-Nut.cmd','browser\connect.ps1' -Destination $browser
    $settings = Get-Content -Raw -Encoding UTF8 -LiteralPath 'support.json' | ConvertFrom-Json
    if ($Repository) { $settings.github = $Repository }
    [IO.File]::WriteAllText("$app\support.json", ($settings | ConvertTo-Json -Depth 5), [Text.UTF8Encoding]::new($false))
    & "$PSScriptRoot\browser\pack.ps1" -Destination $browser

    $names = foreach ($family in 'Chromium','Firefox') {
        $name = "Nut-$version-$family.zip"
        Move-Item -LiteralPath "$browser\Nut-$family.zip" -Destination "$out\$name" -Force
        $name
    }
    $windows = "Nut-$version-Windows-$Architecture.zip"
    Compress-Archive -Path "$app\*" -DestinationPath "$out\$windows" -Force
    $hashes = foreach ($name in @($windows) + $names) {
        $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath "$out\$name").Hash.ToLowerInvariant()
        "$hash  $name"
    }
    Set-Content -Encoding ASCII -LiteralPath "$out\SHA256SUMS.txt" -Value $hashes
    Write-Output "Release files in $out"
    $hashes
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
    if ($stage -and (Test-Path -LiteralPath $stage)) {
        $resolved = (Resolve-Path -LiteralPath $stage).Path
        if ((Split-Path -Parent $resolved) -eq (Join-Path $PSScriptRoot 'target') -and
            (Split-Path -Leaf $resolved) -match '^package-[a-f0-9]{32}$') {
            Remove-Item -Recurse -Force -LiteralPath $resolved
        }
    }
    Pop-Location
}
