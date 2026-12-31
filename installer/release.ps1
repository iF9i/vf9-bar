# The release: the program without the folder names of the PC that built it, then the setup.
$ErrorActionPreference = 'Stop'
# These replace the flags of .cargo\config.toml, so the static runtime is named again.
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~ -C target-feature=+crt-static"
cargo build --release --locked -p smooth-shell -p vf9bar-sensors --manifest-path "$PSScriptRoot\..\Cargo.toml"
if ($LASTEXITCODE) { throw 'build failed' }
$exe = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes("$PSScriptRoot\..\target\release\vf9bar.exe"))
if ($exe.Contains($env:USERPROFILE)) { throw 'the program still has this user folder in it' }
& "$PSScriptRoot\build.ps1"
exit $LASTEXITCODE
