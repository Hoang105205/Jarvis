param([string]$Compiler = 'ISCC.exe')
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    if (!(Get-Command cargo -ErrorAction SilentlyContinue)) { $env:Path="$HOME\.cargo\bin;$env:Path" }
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot read release version' }
    $version = ($metadata.packages | Where-Object name -eq 'jarvis').version
    $zip = "dist/Jarvis-Portable-$version-x64.zip"
    $exe = "dist/Jarvis-Setup-$version-x64.exe"
    $readme = Get-Content README.md -Raw
    foreach ($asset in $zip, $exe) {
        $link = "/releases/download/v$version/$(Split-Path $asset -Leaf)"
        if (!$readme.Contains($link)) { throw "Update README.md before packaging. Missing $link" }
    }
    if (!$readme.Contains("/releases/tag/v$version)")) { throw "Add release highlights to README.md for $version" }
    cargo fmt --check
    if($LASTEXITCODE){throw 'Format check failed'}
    cargo clippy --locked --release --all-targets -- -D warnings
    if($LASTEXITCODE){throw 'Clippy failed'}
    cargo test --release --locked
    if($LASTEXITCODE){throw 'Test failed'}
    cargo build --release --locked
    if($LASTEXITCODE){throw 'Build failed'}
    $stage=Join-Path 'target' ('portable-'+[guid]::NewGuid())
    New-Item -ItemType Directory -Path $stage | Out-Null
    New-Item -ItemType Directory -Path dist -Force | Out-Null
    Copy-Item target/release/jarvis.exe "$stage/Jarvis.exe"
    Copy-Item target/release/jarvis-cli.exe,docs/START.md,THIRD-PARTY.txt,LICENSE $stage
    New-Item -ItemType File "$stage/portable.flag" | Out-Null
    $zip='dist/Jarvis-Portable-2.0.0-x64.zip'
    $exe='dist/Jarvis-Setup-2.0.0-x64.exe'
    Compress-Archive "$stage/*" $zip -Force
    & $Compiler /Q tools/Jarvis.iss
    if($LASTEXITCODE){throw 'Inno Setup failed'}
    $lines=foreach ($file in Get-Item $zip,$exe) {
        "$((Get-FileHash $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($file.Name)"
    }
    Set-Content -Encoding ascii dist/SHA256SUMS.txt $lines
    $lines
} finally { Pop-Location }
