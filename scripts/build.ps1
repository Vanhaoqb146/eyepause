param(
    [switch] $SkipWeb,
    [switch] $CheckOnly,
    [switch] $RunTests
)

$ErrorActionPreference = 'Stop'
$RepoRoot = Split-Path -Parent $PSScriptRoot

# Auto-detect Rust toolchain
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $fallbackRust = Join-Path $env:USERPROFILE '.rustup\toolchains\stable-x86_64-pc-windows-msvc\bin'
    if (Test-Path (Join-Path $fallbackRust 'cargo.exe')) {
        $env:Path = "$fallbackRust;$env:Path"
    } else {
        throw "cargo.exe not found in PATH or $fallbackRust"
    }
}

# Auto-detect MSVC / Windows SDK
if (-not (Get-Command cl.exe -ErrorAction SilentlyContinue)) {
    $portableRoot = @(
        (Join-Path $env:LOCALAPPDATA 'eyepause-toolchain'),
        (Join-Path $env:LOCALAPPDATA 'Temp\eyepause-toolchain')
    ) | Where-Object { Test-Path (Join-Path $_ 'msvc\Contents\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64\cl.exe') } | Select-Object -First 1
    if (-not $portableRoot) {
        throw "cl.exe not found in PATH or portable toolchain"
    }
    $vc = Join-Path $portableRoot 'msvc\Contents\VC\Tools\MSVC\14.44.35207'
    $sdk = Join-Path $portableRoot 'microsoft.windows.sdk.cpp\c'
    $target = Join-Path $portableRoot 'microsoft.windows.sdk.cpp.x64\c'
    $sdkVersion = '10.0.26100.0'
    $compiler = Join-Path $vc 'bin\Hostx64\x64'
    $sdkBin = Join-Path $sdk "bin\$sdkVersion\x64"
    $env:Path = "$compiler;$sdkBin;$env:Path"
    $env:INCLUDE = "$vc\include;$sdk\Include\$sdkVersion\ucrt;$sdk\Include\$sdkVersion\um;$sdk\Include\$sdkVersion\shared;$sdk\Include\$sdkVersion\winrt"
    $env:LIB = "$vc\lib\x64;$target\ucrt\x64;$target\um\x64"
    $env:CC = Join-Path $compiler 'cl.exe'
    $env:CXX = $env:CC
    $env:RC = Join-Path $sdkBin 'rc.exe'
}

Push-Location $RepoRoot
try {
    if (-not $SkipWeb) {
        Push-Location 'web'
        try {
            if (-not (Test-Path 'node_modules')) {
                & npm.cmd install --no-audit --no-fund
                if ($LASTEXITCODE -ne 0) { throw "npm install failed: $LASTEXITCODE" }
            }
            & npm.cmd run build
            if ($LASTEXITCODE -ne 0) { throw "Web build failed: $LASTEXITCODE" }
        } finally {
            Pop-Location
        }
    }

    if ($RunTests) {
        & cargo test --workspace
        if ($LASTEXITCODE -ne 0) { throw "cargo test failed: $LASTEXITCODE" }
    }

    if ($CheckOnly) {
        & cargo check --workspace --all-targets
        if ($LASTEXITCODE -ne 0) { throw "cargo check failed: $LASTEXITCODE" }
    } else {
        & cargo build --release --workspace
        if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed: $LASTEXITCODE" }
        $exe = Join-Path $RepoRoot 'target\release\eyepause.exe'
        if (Test-Path $exe) {
            $sizeMb = [math]::Round((Get-Item $exe).Length / 1MB, 2)
            Write-Host "Built $exe ($sizeMb MB)"
        }
    }
} finally {
    Pop-Location
}
