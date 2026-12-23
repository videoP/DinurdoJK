# Regenerate the checked-in shader artifacts with the pinned SDK.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Slangc,
    [Parameter(Mandatory=$true)][string]$SpirvVal,
    [Parameter(Mandatory=$true)][string]$OutDir
)
$ErrorActionPreference = 'Stop'
$Slangc = (Resolve-Path -LiteralPath $Slangc).Path
$SpirvVal = (Resolve-Path -LiteralPath $SpirvVal).Path
$source = (Resolve-Path (Join-Path $PSScriptRoot '../../src/shader_modules/slang/post_ui')).Path
try {
    $ErrorActionPreference = 'Continue'
    $version = (& $Slangc -version 2>&1 | ForEach-Object { $_.ToString() } | Out-String).Trim()
    $versionExitCode = $LASTEXITCODE
} finally {
    $ErrorActionPreference = 'Stop'
}
if ($versionExitCode -ne 0 -or $version -notmatch '^v?2026\.8$') { throw "Expected Slang 2026.8; got $version" }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path

$flags = @('-target', 'spirv', '-profile', 'spirv_1_3', '-emit-spirv-directly', '-fvk-use-entrypoint-name', '-fvk-use-gl-layout', '-O2', '-D', 'DJK_BLUR_SPIRV=1')
$bloomEntries = @('vs_main', 'fs_extract', 'fs_downsample')
foreach ($name in @('bloom', 'dof')) {
    $entries = if ($name -eq 'bloom') { $bloomEntries } else { @('vs_main', 'fs_horizontal') }
    $entryArgs = foreach ($entry in $entries) { '-entry'; $entry }
    $output = Join-Path $OutDir "$name.spv"
    & $Slangc (Join-Path $source "$name.slang") @entryArgs @flags -o $output
    if ($LASTEXITCODE -ne 0) { throw "Slang compile failed for $name" }
    & $SpirvVal --target-env vulkan1.1 $output
    if ($LASTEXITCODE -ne 0) { throw "SPIR-V validation failed for $name" }
}

# Retain only the callable resolve. The fixture bindings and fragment entry
# belong to the emission command; the real compositor provides the texture.
$fixture = Join-Path $OutDir 'dof_resolve_fixture.wgsl'
& $Slangc (Join-Path $source 'dof_resolve.slang') -target wgsl -O2 -D DJK_EMIT_DOF_RESOLVE=1 -entry emit_dof_resolve -o $fixture
if ($LASTEXITCODE -ne 0) { throw 'Slang WGSL emission failed for DOF resolve' }
$emitted = [IO.File]::ReadAllText($fixture).Replace("`r`n", "`n")
$helper = [regex]::Match($emitted, '(?ms)^fn dof_vertical_resolve_0\(.*?^\}')
if (!$helper.Success) { throw 'Slang did not emit the DOF resolve function' }
$body = $helper.Value.Replace('fn dof_vertical_resolve_0(', 'fn dof_vertical_resolve(')
$module = @(
    '// Generated from slang/post_ui/dof_resolve.slang by compile_gameplay_blur.ps1.'
    '// @djk-section dof_resolve'
    $body
    '// @djk-endsection'
    ''
) -join "`n"
[IO.File]::WriteAllText((Join-Path $OutDir 'dof_resolve.wgsl'), $module)
