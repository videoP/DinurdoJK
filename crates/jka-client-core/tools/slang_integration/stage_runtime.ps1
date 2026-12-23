# Copy the exact pinned SDK DLL pair only. Run with the game closed.
# Supply the trusted Slang 2026.8 Windows SDK bin directory explicitly.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$SdkBin,
    [Parameter(Mandatory=$true)][string]$GameDir
)
$ErrorActionPreference = 'Stop'
$SdkBin = (Resolve-Path -LiteralPath $SdkBin).Path
$GameDir = (Resolve-Path -LiteralPath $GameDir).Path
$names = @('slang-compiler.dll', 'slang-glslang.dll')
foreach ($name in $names) {
    if (-not (Test-Path -LiteralPath (Join-Path $SdkBin $name) -PathType Leaf)) {
        throw "Missing required SDK DLL: $name"
    }
}
$destination = Join-Path $GameDir 'DinurdoJK/dependencies'
New-Item -ItemType Directory -Force -Path $destination | Out-Null
foreach ($name in $names) {
    $source = Join-Path $SdkBin $name
    $target = Join-Path $destination $name
    if ([IO.Path]::GetFullPath($source) -ne [IO.Path]::GetFullPath($target)) {
        Copy-Item -LiteralPath $source -Destination $target -Force
    }
    Get-FileHash -LiteralPath $target -Algorithm SHA256 | Format-List
}
Write-Host 'Staged Slang DLLs only. The game validates the compiler version at first use.'
Write-Host 'After building the patched game, remove old slangc.exe from the game distribution if present; keep developer SDK tools outside the game.'
