# builds the app, then WEEEEDXlr-Setup.exe with the app inside it
Set-Location $PSScriptRoot
& "$PSScriptRoot\..\build.ps1"
if ($LASTEXITCODE) { exit 1 }
Set-Location $PSScriptRoot
$reg = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$f = "--remap-path-prefix=$env:USERPROFILE=home", "--remap-path-prefix=$reg\registry\src=dep", "--remap-path-prefix=$PSScriptRoot=wxsetup", '-Clink-arg=/PDBALTPATH:setup.pdb'
$env:CARGO_ENCODED_RUSTFLAGS = $f -join [char]31
cargo build --release
if ($LASTEXITCODE) { Write-Host 'Build failed' -ForegroundColor Red; exit 1 }
Copy-Item "$PSScriptRoot\target\release\weeeedxlr-setup.exe" "$PSScriptRoot\target\WEEEEDXlr-Setup.exe" -Force
Write-Host 'Done: setup\target\WEEEEDXlr-Setup.exe' -ForegroundColor Green
