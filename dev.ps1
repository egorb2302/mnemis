$env:CARGO_HOME = "$PSScriptRoot\.tools\cargo"
$env:RUSTUP_HOME = "$PSScriptRoot\.tools\rustup"
$env:Path = "$env:CARGO_HOME\bin;$env:Path"
$bin = "$(rustc --print sysroot)\lib\rustlib\x86_64-pc-windows-gnu\bin"
$bin = "$bin\self-contained"
$env:Path = "$bin;$env:Path;$PSScriptRoot\.tools\mingw64\bin"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "$bin\x86_64-w64-mingw32-gcc.exe"
$env:RUSTFLAGS = "-C dlltool=$PSScriptRoot\.tools\mingw64\bin\dlltool.exe"
$zig = "$PSScriptRoot\.tools\zig\ziglang\zig.exe"
if (Test-Path $zig) {
    $env:CRATE_CC_NO_DEFAULTS = '1'
    $env:CFLAGS_x86_64_pc_windows_gnu = '-O1 -g0'
    $env:CC_x86_64_pc_windows_gnu = "$zig cc -target x86_64-windows-gnu"
    $env:AR_x86_64_pc_windows_gnu = "$PSScriptRoot\.tools\mingw64\bin\ar.exe"
}
