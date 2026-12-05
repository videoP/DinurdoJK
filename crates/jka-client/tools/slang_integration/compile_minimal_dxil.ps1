# Offline candidate compilation only. Does not approve, install, build game,
# touch Cargo caches or change the compiler preference.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Slangc,
    [Parameter(Mandatory=$true)][string]$Dxc,
    [Parameter(Mandatory=$true)][string]$Dxv,
    [Parameter(Mandatory=$true)][string]$OutDir
)
$ErrorActionPreference = 'Stop'
$source = (Resolve-Path (Join-Path $PSScriptRoot '../../src/shader_modules/materials/bsp_minimal.slang')).Path
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path
$version = & $Slangc -version 2>&1
if ($LASTEXITCODE -ne 0) { throw 'Could not identify Slang version' }
$version | Set-Content (Join-Path $OutDir 'slang-version.txt')
$records = @()
foreach ($recipe in 0..2) {
    $output = Join-Path $OutDir "slang-bsp-minimal-$recipe.dxil"
    $arguments = @($source, '-target', 'dxil', '-profile', 'sm_6_0', '-entry', 'fs_world_minimal', '-stage', 'fragment', '-O2', '-D', 'DJK_DXIL=1', '-D', "DJK_LIGHTMAP_RECIPE=$recipe", '-o', $output)
    & $Slangc @arguments
    if ($LASTEXITCODE -ne 0) { throw "Slang DXIL compile failed: recipe $recipe" }
    & $Dxv $output 2>&1 | Set-Content (Join-Path $OutDir "recipe-$recipe.validation.txt")
    if ($LASTEXITCODE -ne 0) { throw "DXIL validation failed: recipe $recipe" }
    & $Dxc -dumpbin $output 2>&1 | Set-Content (Join-Path $OutDir "recipe-$recipe.reflection.txt")
    if ($LASTEXITCODE -ne 0) { throw "DXIL reflection dump failed: recipe $recipe" }
    $records += [ordered]@{recipe=$recipe; sha256=(Get-FileHash $output -Algorithm SHA256).Hash.ToLowerInvariant(); bytes=(Get-Item $output).Length; args=$arguments; validation='dxv exit 0'; acceptance='pending root signature, vertex interface, debug layer and output parity'}
}
$records | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $OutDir 'candidate-records.json')
Write-Host 'Candidates compiled; review reflection and ABI before adding any approval line. No files installed.'
