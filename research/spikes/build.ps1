param(
    [string] $RustBin,
    [string] $PortableTools,
    [switch] $SkipWeb
)

$ErrorActionPreference = 'Stop'
if ($RustBin) {
    $env:Path = "$RustBin;$env:Path"
}
if ($PortableTools) {
    $vc = Join-Path $PortableTools 'msvc/Contents/VC/Tools/MSVC/14.44.35207'
    $sdk = Join-Path $PortableTools 'microsoft.windows.sdk.cpp/c'
    $target = Join-Path $PortableTools 'microsoft.windows.sdk.cpp.x64/c'
    $sdkVersion = '10.0.26100.0'
    $compiler = Join-Path $vc 'bin/Hostx64/x64'
    $sdkBin = Join-Path $sdk "bin/$sdkVersion/x64"
    $env:Path = "$compiler;$sdkBin;$env:Path"
    $env:INCLUDE = "$vc/include;$sdk/Include/$sdkVersion/ucrt;$sdk/Include/$sdkVersion/um;$sdk/Include/$sdkVersion/shared;$sdk/Include/$sdkVersion/winrt"
    $env:LIB = "$vc/lib/x64;$target/ucrt/x64;$target/um/x64"
    $env:CC = Join-Path $compiler 'cl.exe'
    $env:CXX = $env:CC
    $env:RC = Join-Path $sdkBin 'rc.exe'
}

Push-Location $PSScriptRoot
try {
    if (!$SkipWeb) {
        Push-Location 'tauri/web'
        try {
            & npm.cmd ci --no-audit --no-fund
            if ($LASTEXITCODE) { throw "npm ci failed: $LASTEXITCODE" }
            & npm.cmd run build
            if ($LASTEXITCODE) { throw "Web build failed: $LASTEXITCODE" }
        } finally { Pop-Location }
    }
    & cargo build --locked --release --workspace
    if ($LASTEXITCODE) { throw "Cargo build failed: $LASTEXITCODE" }
} finally { Pop-Location }
