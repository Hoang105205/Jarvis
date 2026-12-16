# Local preview only. Does not install, start or modify another running Jarvis.
param(
    [string]$Compiler = "$env:LOCALAPPDATA\HuyHoangLuu\BuildTools\InnoSetup\ISCC.exe",
    [switch]$SkipBuild,
    [switch]$PortableOnly
)
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    if (!$SkipBuild) {
        if (!(Get-Command cargo -ErrorAction SilentlyContinue)) { $env:Path="$HOME\.cargo\bin;$env:Path" }
        cargo fmt --check
        if ($LASTEXITCODE) { throw 'Format check failed' }
        cargo clippy --locked --release --all-targets -- -D warnings
        if ($LASTEXITCODE) { throw 'Clippy failed' }
        cargo test --release --locked
        if ($LASTEXITCODE) { throw 'Tests failed' }
        cargo build --release --locked
        if ($LASTEXITCODE) { throw 'Build failed' }
    }
    if ((Get-Item -LiteralPath 'target\release\jarvis.exe').VersionInfo.FileVersion -ne '3.0.0') {
        throw 'The review installer requires Jarvis 3.0.0'
    }
    $out = Join-Path $PWD 'out\Jarvis-v3-review'
    $stage = Join-Path $out 'Jarvis'
    foreach ($dir in (Join-Path $PWD 'out'),$out,$stage) {
        if ((Test-Path -LiteralPath $dir) -and ((Get-Item -LiteralPath $dir).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Refusing to package into a link: $dir"
        }
    }
    New-Item -ItemType Directory -Path $stage -Force | Out-Null
    Copy-Item -LiteralPath target/release/jarvis.exe -Destination "$stage\Jarvis.exe" -Force
    Copy-Item -LiteralPath target/release/jarvis-cli.exe,docs/START.md,docs/PRIVACY.md,LICENSE,THIRD-PARTY.txt -Destination $stage -Force
    New-Item -ItemType File -Path "$stage\portable.flag" -Force | Out-Null
    # Never include data, logs or unrelated files from a previous review run.
    $files = 'Jarvis.exe','jarvis-cli.exe','START.md','PRIVACY.md','LICENSE','THIRD-PARTY.txt','portable.flag' |
        ForEach-Object { Join-Path $stage $_ }
    $zip = "$out\Jarvis-Review-Portable-3.0.0-x64.zip"
    Compress-Archive -LiteralPath $files -DestinationPath $zip -Force
    $packages = @($zip)
    if (!$PortableOnly) {
        & $Compiler /Q tools/Review.iss
        if ($LASTEXITCODE) { throw 'Review installer failed' }
        $packages += "$out\Jarvis-Review-Setup-3.0.0-x64.exe"
    }
    $hashes = foreach ($package in $packages) {
        "$((Get-FileHash -LiteralPath $package -Algorithm SHA256).Hash.ToLowerInvariant())  $(Split-Path $package -Leaf)"
    }
    Set-Content -LiteralPath "$out\SHA256SUMS.txt" -Encoding ascii -Value $hashes
    $hashes
    Write-Output $stage
} finally {
    Pop-Location
}
