# Run from a Windows developer checkout with the compiler, SDK and Python.
$ErrorActionPreference='Stop'
$oldFlags=$env:CARGO_ENCODED_RUSTFLAGS
Push-Location -LiteralPath $PSScriptRoot
try {
    $platform = 'x86_64-pc-windows-msvc'
    $env:CARGO_ENCODED_RUSTFLAGS=@("--remap-path-prefix=$env:USERPROFILE=/user","--remap-path-prefix=$(Split-Path -Path $PWD -Parent)=/src","-Ctarget-feature=+crt-static") -join [char]31
    cargo build --locked --release --bins --target $platform *> static.log
    if ($LASTEXITCODE -ne 0) { Get-Content static.log -Tail 25; throw 'Release compilation failed' }
    Get-Content static.log -Tail 3
    python -X utf8 package.py
    if ($LASTEXITCODE -ne 0) { throw 'Packaging or offline package verification failed' }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS=$oldFlags
    Pop-Location
}
