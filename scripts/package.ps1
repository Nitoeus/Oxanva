# Builds the portable zip, the installer (needs Inno Setup 6) and checksums into releases\.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }

# Keep the computer responsive while compiling.
(Get-Process -Id $PID).PriorityClass = 'BelowNormal'

# Keep personal folder names out of the program and do not require the Visual C++ runtime.
$separator = [char]0x1f
$env:CARGO_ENCODED_RUSTFLAGS = @(
    "--remap-path-prefix=$env:USERPROFILE=home"
    "--remap-path-prefix=$root=oxanva"
    '-Ctarget-feature=+crt-static'
) -join $separator

Push-Location $root
try {
    cargo build --release --locked --color never
    if ($LASTEXITCODE -ne 0) { throw "Build failed with exit code $LASTEXITCODE" }
}
finally {
    Pop-Location
    Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
}

$version = [regex]::Match((Get-Content "$root\Cargo.toml" -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
$program = Join-Path $target 'release\oxanva.exe'
$releases = Join-Path $root 'releases'
New-Item -ItemType Directory -Force $releases | Out-Null

$zip = "$releases\Oxanva-$version-Portable.zip"
Compress-Archive -Path $program, "$root\README.md", "$root\README.tr.md", "$root\LICENSE" -DestinationPath $zip -Force
$outputs = @($zip)

$iscc = @(
    (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if ($iscc) {
    & $iscc /Qp "/DAppVersion=$version" "/DProgram=$program" "$root\installer.iss"
    if ($LASTEXITCODE -ne 0) { throw 'Installer failed' }
    $outputs += "$releases\Oxanva-$version-Setup.exe"
}
elseif ($env:CI) {
    throw 'Inno Setup 6 not found'
}
else {
    Write-Warning 'Inno Setup 6 not found: installer skipped.'
}

$outputs | ForEach-Object { "$((Get-FileHash $_ -Algorithm SHA256).Hash.ToLower())  $(Split-Path $_ -Leaf)" } |
    Set-Content "$releases\SHA256SUMS.txt" -Encoding ascii
Get-ChildItem $releases | Select-Object Name, Length
