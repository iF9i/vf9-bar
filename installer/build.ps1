# Makes the setup from a program that is already built, with vf9bar-sensors.exe next to it.
param([string]$Exe = '..\target\release\vf9bar.exe')
$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) {
    choco install innosetup -y --no-progress
    $iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
}
# GPL: whoever gets the program gets its source, so it travels inside the setup. New files must be `git add`ed to be in it.
$new = git -C "$PSScriptRoot\.." ls-files --others --exclude-standard -- crates installer Cargo.toml Cargo.lock
if ($new) { throw "these are in the program but not in the packed source, git add them: $new" }
$rev = git -C "$PSScriptRoot\.." stash create
if (-not $rev) { $rev = 'HEAD' }
New-Item -ItemType Directory -Force "$PSScriptRoot\..\target" | Out-Null
git -C "$PSScriptRoot\.." archive -o target\VF9Bar-source.zip $rev
if ($LASTEXITCODE) { throw 'could not pack the source' }
& $iscc /Qp "/DExe=$Exe" "$PSScriptRoot\vf9bar.iss"
exit $LASTEXITCODE
