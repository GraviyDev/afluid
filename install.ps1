param(
    [switch]$Uninstall
)

$ErrorActionPreference = 'Stop'

$Repo = 'GraviyDev/afluid'
$BinName = 'afluid'

function Fail([string]$Message) {
    throw $Message
}

function Get-InstallDir {
    if ($env:INSTALL_DIR) {
        return $env:INSTALL_DIR
    }
    return (Join-Path $env:LOCALAPPDATA 'Programs\afluid')
}

function Invoke-Uninstall {
    $installDir = Get-InstallDir
    $dest = Join-Path $installDir "$BinName.exe"

    if (Test-Path -LiteralPath $dest) {
        Remove-Item -LiteralPath $dest -Force
        Write-Host "Removed $dest"
    }
    else {
        Write-Host "$BinName is not installed at $dest"
    }

    if ((Test-Path -LiteralPath $installDir) -and -not (Get-ChildItem -LiteralPath $installDir -Force)) {
        Remove-Item -LiteralPath $installDir -Force
    }

    $needle = $installDir.TrimEnd('\')
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (-not [string]::IsNullOrWhiteSpace($userPath)) {
        $newPath = (($userPath -split ';' | Where-Object { $_ -and ($_.TrimEnd('\') -ne $needle) }) -join ';')
        if ($newPath -ne $userPath) {
            [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
            Write-Host "Removed $installDir from your user PATH. Restart your terminal to apply the change."
        }
    }

    if ($env:Path) {
        $env:Path = (($env:Path -split ';' | Where-Object { $_ -and ($_.TrimEnd('\') -ne $needle) }) -join ';')
    }
}

if ($Uninstall -or ($env:UNINSTALL -match '^(1|true|yes)$')) {
    try {
        Invoke-Uninstall
    }
    finally {
        Remove-Item Env:UNINSTALL -ErrorAction SilentlyContinue
    }
    return
}

$rawArch = "$env:PROCESSOR_ARCHITECTURE"
if ($env:PROCESSOR_ARCHITEW6432) {
    $rawArch = "$env:PROCESSOR_ARCHITEW6432; $rawArch"
}
if ($rawArch -match 'ARM64') {
    $arch = 'aarch64'
}
elseif ($rawArch -match 'AMD64|x86_64') {
    $arch = 'x86_64'
}
else {
    Fail "Unsupported CPU architecture: $env:PROCESSOR_ARCHITECTURE"
}

$tag = $env:VERSION
if ([string]::IsNullOrWhiteSpace($tag)) {
    try {
        $release = Invoke-RestMethod `
            -Uri "https://api.github.com/repos/$Repo/releases/latest" `
            -Headers @{ 'User-Agent' = 'afluid-installer' }
        $tag = $release.tag_name
    }
    catch {
        Fail "Failed to resolve the latest release: $($_.Exception.Message)"
    }
}
if ([string]::IsNullOrWhiteSpace($tag)) {
    Fail 'Could not determine the latest release tag.'
}

$asset = "$BinName-$tag-windows-$arch.zip"
$baseUrl = "https://github.com/$Repo/releases/download/$tag"
$installDir = Get-InstallDir

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("afluid-install-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null

try {
    Write-Host "Installing $BinName $tag for windows-$arch..."
    $zipPath = Join-Path $tmp $asset
    $sumsPath = Join-Path $tmp 'SHA256SUMS.txt'

    try {
        Invoke-WebRequest -Uri "$baseUrl/$asset" -OutFile $zipPath -UseBasicParsing
        Invoke-WebRequest -Uri "$baseUrl/SHA256SUMS.txt" -OutFile $sumsPath -UseBasicParsing
    }
    catch {
        Fail "Failed to download release files: $($_.Exception.Message)"
    }

    $expected = $null
    foreach ($line in Get-Content $sumsPath) {
        $parts = $line -split '\s+', 2
        if ($parts.Count -eq 2 -and $parts[1].Trim() -eq $asset) {
            $expected = $parts[0].Trim()
            break
        }
    }
    if (-not $expected) {
        Fail "Checksum for $asset not found in SHA256SUMS.txt"
    }

    $actual = (Get-FileHash -Path $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $expected.ToLowerInvariant()) {
        Fail "Checksum mismatch for $asset"
    }

    Expand-Archive -Path $zipPath -DestinationPath $tmp -Force
    $exePath = Join-Path $tmp "$BinName.exe"
    if (-not (Test-Path $exePath)) {
        Fail "Archive did not contain $BinName.exe"
    }

    New-Item -ItemType Directory -Force -Path $installDir | Out-Null
    $dest = Join-Path $installDir "$BinName.exe"
    Copy-Item -Path $exePath -Destination $dest -Force
    Write-Host "Installed $BinName to $dest"

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $entries = @()
    if (-not [string]::IsNullOrWhiteSpace($userPath)) {
        $entries = $userPath -split ';'
    }
    if ($entries -notcontains $installDir) {
        $newPath = if ([string]::IsNullOrWhiteSpace($userPath)) {
            $installDir
        }
        else {
            $userPath.TrimEnd(';') + ';' + $installDir
        }
        [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
        $env:Path = "$env:Path;$installDir"
        Write-Host "Added $installDir to your user PATH. Restart your terminal to use '$BinName'."
    }
}
finally {
    Remove-Item -Path $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
