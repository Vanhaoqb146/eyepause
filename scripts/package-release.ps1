$ErrorActionPreference = 'Stop'
$RepoRoot = Split-Path -Parent $PSScriptRoot
$Config = Get-Content -LiteralPath (Join-Path $RepoRoot 'src-tauri/tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$Version = $Config.version
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Expected a numeric release version, got $Version" }
$DistDir = Join-Path $RepoRoot 'dist'
$ReleaseDir = Join-Path $DistDir "release-v$Version"
if (Test-Path -LiteralPath $ReleaseDir) { throw "Release directory already exists: $ReleaseDir" }
$StageDir = $null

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
    $RustHost = & rustc -vV | Select-String '^host: x86_64-pc-windows-msvc$'
    if ($LASTEXITCODE -ne 0 -or !$RustHost) { throw 'The release uses the Windows x64 MSVC Rust toolchain.' }

    Write-Host "==> Building web frontend..."
    Push-Location 'web'
    try {
        $WebPackage = Get-Content -LiteralPath 'package.json' -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($WebPackage.version -ne $Version) {
            throw "Frontend version $($WebPackage.version) does not match $Version"
        }
        & npm.cmd ci --no-audit --no-fund
        if ($LASTEXITCODE -ne 0) { throw "npm ci failed: $LASTEXITCODE" }
        & npm.cmd run build
        if ($LASTEXITCODE -ne 0) { throw "Web build failed: $LASTEXITCODE" }
    } finally {
        Pop-Location
    }

    Write-Host "==> Running workspace unit tests..."
    & cargo test --locked --release --workspace
    if ($LASTEXITCODE -ne 0) { throw "cargo test failed: $LASTEXITCODE" }

    Write-Host "==> Building NSIS installer with Tauri CLI..."
    & npx.cmd --yes @tauri-apps/cli@2.13.1 build --ci --bundles nsis -- --locked
    if ($LASTEXITCODE -ne 0) { throw "tauri build --bundles nsis failed: $LASTEXITCODE" }

    $BuiltExe = Join-Path $RepoRoot 'target\release\eyepause.exe'
    $NsisDir = Join-Path $RepoRoot 'target\release\bundle\nsis'
    $SetupName = "EyePause_${Version}_x64-setup.exe"
    $SetupExe = Get-Item -LiteralPath (Join-Path $NsisDir $SetupName)
    foreach ($Exe in @((Get-Item -LiteralPath $BuiltExe), $SetupExe)) {
        if ($Exe.VersionInfo.ProductVersion -notmatch ('^' + [regex]::Escape($Version) + '(\.0)?$')) {
            throw "Wrong product version in $($Exe.Name): $($Exe.VersionInfo.ProductVersion)"
        }
    }

    Write-Host "==> Assembling release directory $ReleaseDir..."
    New-Item -ItemType Directory -Path $DistDir -Force | Out-Null
    $DistDir = (Resolve-Path -LiteralPath $DistDir).Path
    $StageDir = Join-Path $DistDir ('.eyepause-release-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $StageDir | Out-Null
    $DestSetup = Join-Path $StageDir $SetupName
    Copy-Item -LiteralPath $SetupExe.FullName -Destination $DestSetup

    $GuideText = @"
EyePause v$Version · Bản portable cho Windows x64
Văn Hào · Lép Code AI · https://lepcodeai.com

1. Nếu EyePause đang chạy, chọn Thoát từ biểu tượng ở khay hệ thống.
2. Giải nén toàn bộ ZIP vào một thư mục cố định rồi mở EyePause.exe.
3. Đóng cửa sổ chính để EyePause tiếp tục chạy trong khay hệ thống.

Dashboard cần Microsoft Edge WebView2 Runtime. Nếu máy chưa có runtime, dùng bộ cài EyePause để cài thành phần này khi có Internet. EyePause sử dụng được offline sau khi có runtime.

Cài đặt và thống kê của bản portable vẫn lưu tại %LOCALAPPDATA%\EyePause\. Bản portable có thể tiếp tục dùng dữ liệu từ bản cài.

Ctrl+Alt+B mở lượt nghỉ ngay. Ctrl+Alt+P tạm dừng hoặc tiếp tục. Ctrl+Alt+Shift+E thoát khẩn cấp khỏi chế độ Khóa cứng.

Đối chiếu SHA-256 của tệp ZIP với SHA256SUMS.txt từ cùng nguồn phát hành.
"@
    $Utf8NoBom = [System.Text.UTF8Encoding]::new($false)
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $DestZip = Join-Path $StageDir "EyePause_${Version}_x64_portable.zip"
    $Zip = [System.IO.Compression.ZipFile]::Open($DestZip, [System.IO.Compression.ZipArchiveMode]::Create)
    try {
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $Zip, $BuiltExe, 'EyePause.exe', [System.IO.Compression.CompressionLevel]::Optimal
        ) | Out-Null
        $Entry = $Zip.CreateEntry('HUONG_DAN.txt')
        $Writer = [System.IO.StreamWriter]::new($Entry.Open(), $Utf8NoBom)
        try { $Writer.WriteLine($GuideText) } finally { $Writer.Dispose() }
    } finally { $Zip.Dispose() }

    # Generate SHA256SUMS.txt
    $SumLines = @()
    foreach ($File in @($DestSetup, $DestZip)) {
        $Hash = (Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash.ToLowerInvariant()
        $Name = Split-Path -Leaf $File
        $SumLines += "$Hash  $Name"
    }
    $SumsPath = Join-Path $StageDir 'SHA256SUMS.txt'
    [System.IO.File]::WriteAllText($SumsPath, ($SumLines -join "`r`n") + "`r`n", $Utf8NoBom)

    if (Test-Path -LiteralPath $ReleaseDir) { throw "Release directory already exists: $ReleaseDir" }
    [System.IO.Directory]::Move($StageDir, $ReleaseDir)
    $StageDir = $null

    Write-Host "==> Release package ready: $ReleaseDir"
    foreach ($Item in Get-ChildItem -Path $ReleaseDir | Sort-Object Name) {
        $SizeMb = [math]::Round($Item.Length / 1MB, 2)
        Write-Host ("  - {0} ({1} MB)" -f $Item.Name, $SizeMb)
    }
} finally {
    if ($StageDir -and (Test-Path -LiteralPath $StageDir)) {
        foreach ($File in Get-ChildItem -LiteralPath $StageDir -File) {
            Remove-Item -LiteralPath $File.FullName -Force
        }
        Remove-Item -LiteralPath $StageDir
    }
    Pop-Location
}
