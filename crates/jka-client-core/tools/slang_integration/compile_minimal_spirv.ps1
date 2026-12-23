# Developer-only regeneration. No game/build cache changes, no runtime EXE dependency.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Slangc,
    [Parameter(Mandatory=$true)][string]$SpirvVal,
    [Parameter(Mandatory=$true)][string]$OutDir
)
$ErrorActionPreference = 'Stop'
$Slangc = (Resolve-Path -LiteralPath $Slangc).Path
$SpirvVal = (Resolve-Path -LiteralPath $SpirvVal).Path
$source = (Resolve-Path (Join-Path $PSScriptRoot '../../src/shader_modules/materials/bsp_minimal.slang')).Path
try {
    # Slang writes its version to stderr, which Windows PowerShell wraps
    # in an error record even on a zero exit status.
    $ErrorActionPreference = 'Continue'
    $version = (& $Slangc -version 2>&1 | ForEach-Object { $_.ToString() } | Out-String).Trim()
    $slangExitCode = $LASTEXITCODE
} finally {
    $ErrorActionPreference = 'Stop'
}
if ($slangExitCode -ne 0 -or $version -notmatch '^v?2026\.8$') { throw "Expected Slang 2026.8; got $version" }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
foreach ($recipe in 0..2) {
    $output = Join-Path $OutDir "slang-bsp-minimal-$recipe.spv"
    $arguments = @($source, '-target', 'spirv', '-profile', 'spirv_1_3', '-entry', 'fs_world_minimal', '-stage', 'fragment', '-emit-spirv-directly', '-fvk-use-entrypoint-name', '-fvk-use-gl-layout', '-O2', '-D', "DJK_LIGHTMAP_RECIPE=$recipe", '-o', $output)
    & $Slangc @arguments
    if ($LASTEXITCODE -ne 0) { throw "Slang compile failed: recipe $recipe" }
    & $SpirvVal --target-env vulkan1.1 $output
    if ($LASTEXITCODE -ne 0) { throw "SPIR-V validation failed: recipe $recipe" }
}
Write-Host 'Three validated candidates generated. Review parity and copy all three to materials together.'
