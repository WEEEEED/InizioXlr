# builds WEEEEDXlr.exe and hides your own folder paths from the exe
Set-Location $PSScriptRoot
$reg = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
# later rules win, so the widest path goes first
$f = "--remap-path-prefix=$env:USERPROFILE=home", "--remap-path-prefix=$reg\registry\src=dep", "--remap-path-prefix=$PSScriptRoot=wxlr", '-Clink-arg=/PDBALTPATH:app.pdb'
$env:CARGO_ENCODED_RUSTFLAGS = $f -join [char]31
cargo build --release
if ($LASTEXITCODE) { Write-Host 'Build failed' -ForegroundColor Red; exit 1 }
Write-Host 'Done: target\release\weeeedxlr.exe' -ForegroundColor Green
