# One reusable standalone native build; never changes Cargo or game targets.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$SpirvTools,
    [Parameter(Mandatory=$true)][string]$SpirvHeaders,
    [string]$BuildDir = (Join-Path $PSScriptRoot 'native/build'),
    [switch]$SmokeTest,
    [string]$Generator
)
$ErrorActionPreference = 'Stop'
# SPIRV-Tools expands the header path inside CMake macros, where backslashes
# in Windows paths are treated as escapes.
$tools = (Resolve-Path -LiteralPath $SpirvTools).Path.Replace('\', '/')
$headers = (Resolve-Path -LiteralPath $SpirvHeaders).Path.Replace('\', '/')
$build = [System.IO.Path]::GetFullPath($BuildDir)
$source = Join-Path $PSScriptRoot 'native'
if (!(Test-Path -LiteralPath (Join-Path $tools 'CMakeLists.txt'))) { throw 'Expected extracted SPIRV-Tools root.' }
if (!(Test-Path -LiteralPath (Join-Path $headers 'include/spirv/unified1/spirv.hpp'))) { throw 'Expected extracted SPIRV-Headers root.' }
$cmakeArgs = @('-S', $source, '-B', $build,
    "-DSPIRV_TOOLS_SOURCE_DIR=$tools", "-DSPIRV-Headers_SOURCE_DIR=$headers", '-DCMAKE_BUILD_TYPE=Release')
if ($Generator) { $cmakeArgs += @('-G', $Generator) }
# Reuse the configured generator if a build directory already exists.
if ($Generator -match 'Visual Studio' -or (!$Generator -and !(Test-Path (Join-Path $build 'CMakeCache.txt')) -and $env:OS -eq 'Windows_NT')) { $cmakeArgs += @('-A','x64') }
& cmake @cmakeArgs
if ($LASTEXITCODE -ne 0) { throw "Native CMake configure failed ($LASTEXITCODE)" }
$target = if ($SmokeTest) { 'djk_spirv_link_smoke' } else { 'djk_spirv_link' }
& cmake --build $build --config Release --target $target
if ($LASTEXITCODE -ne 0) { throw "Native build failed ($LASTEXITCODE)" }
$dll = @((Join-Path $build 'Release/djk_spirv_link.dll'), (Join-Path $build 'djk_spirv_link.dll')) |
    Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (!$dll) { throw 'Expected Windows native DLL not found in this build directory.' }
if ($SmokeTest) {
    $exe = Join-Path (Split-Path -Parent $dll) 'djk_spirv_link_smoke.exe'
    # The smoke test writes expected linker diagnostics to stderr.
    $smoke = Start-Process -FilePath $exe -NoNewWindow -Wait -PassThru
    if ($smoke.ExitCode -ne 0) { throw "Linker smoke failed ($($smoke.ExitCode))" }
}
Write-Host "Native DLL: $dll"
