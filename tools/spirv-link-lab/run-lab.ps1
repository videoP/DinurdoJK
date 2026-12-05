# Fresh-process A/B runner, no deletion, no edits to game config or Cargo cache.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$GameExe,
    [ValidateSet('Baseline','MonolithicCache','Linked','LinkedCache','LinkedInlineCache','PackCapture','PackReplay')][string]$Mode='Baseline',
    [string]$NativeDll,
    [string]$CacheDir,
    [string]$PackDir,
    [switch]$FeatureGroups,
    [switch]$PortableProfile,
    [ValidateRange(256,2048)][int]$CaptureLimitMiB=256,
    [string]$Entry,
    [switch]$SingleFunctions,
    [switch]$ValueGroups,
    [string[]]$LibraryGroups=@(),
    [string]$InventoryDir,
    [string]$LogFile,
    [string[]]$GameArgs=@()
)
$ErrorActionPreference = 'Stop'
$exe=(Resolve-Path -LiteralPath $GameExe).Path
if ($LogFile) { $LogFile=[IO.Path]::GetFullPath($LogFile) }
$vars=@('DINURDOJK_SPIRV_LINK_LAB','DINURDOJK_SPIRV_LINK_REPLAY','DINURDOJK_SPIRV_LINK_NATIVE',
    'DINURDOJK_SPIRV_LINK_INLINE','DINURDOJK_SPIRV_LINK_BASELINE','DINURDOJK_SPIRV_LINK_ENTRY',
    'DINURDOJK_SPIRV_LINK_CACHE','DINURDOJK_SPIRV_LINK_GROUPS','DINURDOJK_SPIRV_LINK_VALUE_GROUPS',
    'DINURDOJK_SPIRV_LINK_GROUP_FILTER','DINURDOJK_SPIRV_INVENTORY',
    'DINURDOJK_SPIRV_LINK_FEATURE_GROUPS','DINURDOJK_SPIRV_LINK_PACK','DINURDOJK_SPIRV_PACK_PORTABLE','DINURDOJK_SPIRV_CACHE_MIB')
$old=@{}
foreach ($name in $vars) { $old[$name]=[Environment]::GetEnvironmentVariable($name,'Process') }
try {
    foreach ($name in $vars) { [Environment]::SetEnvironmentVariable($name,$null,'Process') }
    if ($Mode -in @('Baseline','MonolithicCache')) { $env:DINURDOJK_SPIRV_LINK_BASELINE='1' }
    if ($Mode -like 'Linked*') {
        if (!$NativeDll) { throw 'Linked mode requires -NativeDll.' }
        $env:DINURDOJK_SPIRV_LINK_NATIVE=(Resolve-Path -LiteralPath $NativeDll).Path
    }
    if ($Mode -like '*Cache' -or $Mode -in @('PackCapture','PackReplay')) {
        if (!$CacheDir) { throw 'Cache mode requires -CacheDir (private local cache directory).' }
        $env:DINURDOJK_SPIRV_LINK_CACHE=[IO.Path]::GetFullPath($CacheDir)
    }
    if ($Mode -eq 'LinkedInlineCache') { $env:DINURDOJK_SPIRV_LINK_INLINE='1' }
    if ($CaptureLimitMiB -ne 256) {
        if (!$CacheDir) { throw 'CaptureLimitMiB requires CacheDir.' }
        $env:DINURDOJK_SPIRV_CACHE_MIB=[string]$CaptureLimitMiB
    }
    if ($PackDir) {
        if (!$CacheDir -or $Mode -eq 'PackCapture') { throw 'Pack replay requires a separate private CacheDir; cannot capture from a pack.' }
        $env:DINURDOJK_SPIRV_LINK_PACK=(Resolve-Path -LiteralPath $PackDir).Path
    } elseif ($Mode -eq 'PackReplay') { throw 'PackReplay requires -PackDir.' }
    if ($PortableProfile) {
        if (!$CacheDir) { throw 'PortableProfile requires a private CacheDir.' }
        $env:DINURDOJK_SPIRV_PACK_PORTABLE='1'
    }
    if ($FeatureGroups) { $env:DINURDOJK_SPIRV_LINK_FEATURE_GROUPS='1' }
    if ($SingleFunctions -and $FeatureGroups) { throw 'FeatureGroups requires grouped mode.' }
    if ($SingleFunctions -and $ValueGroups) { throw 'ValueGroups requires grouped mode.' }
    if ($LibraryGroups.Count -gt 0) { $env:DINURDOJK_SPIRV_LINK_GROUP_FILTER=($LibraryGroups -join ',') }
    if ($ValueGroups) { $env:DINURDOJK_SPIRV_LINK_VALUE_GROUPS='1' }
    if ($InventoryDir) { $env:DINURDOJK_SPIRV_INVENTORY=[IO.Path]::GetFullPath($InventoryDir) }
    if ($SingleFunctions) { $env:DINURDOJK_SPIRV_LINK_GROUPS='0' }
    if ($Entry) { $env:DINURDOJK_SPIRV_LINK_ENTRY=$Entry }
    # Startup console commands are supported by the uploaded client. They are
    # processed after initial renderer startup; mode 0 applies to subsequent
    # map/PSO work. Verify actual mode in game before recording measurements.
    $launchArgs=@('+set','r_shaderInputMode','0') + $GameArgs
    Write-Host "Mode $Mode; launch $exe; verify Vulkan and r_shaderInputMode 0 before measuring."
    Push-Location (Split-Path -Parent $exe)
    try {
        if ($LogFile) {
            & {
                # Windows PowerShell emits native stderr as error records.
                $ErrorActionPreference = 'Continue'
                & $exe @launchArgs 2>&1 | ForEach-Object { $_.ToString() }
            } | Tee-Object -FilePath $LogFile
        } else { & $exe @launchArgs }
        $exitCode=$LASTEXITCODE
    } finally { Pop-Location }
    if ($exitCode -ne 0) { throw "Game returned $exitCode" }
} finally {
    foreach ($name in $vars) { [Environment]::SetEnvironmentVariable($name,$old[$name],'Process') }
}
