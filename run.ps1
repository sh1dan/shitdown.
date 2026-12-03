$ErrorActionPreference = 'Stop'
$manifest = Join-Path $PSScriptRoot 'Cargo.toml'
& cargo run --release --manifest-path $manifest
exit $LASTEXITCODE
