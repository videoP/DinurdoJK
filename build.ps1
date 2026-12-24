[CmdletBinding()]
param(
    [ValidateSet('Debug', 'Release')][string]$Configuration = 'Release',
    [switch]$Check,
    [switch]$Fetch,
    [switch]$Fast,
    [switch]$Faster,
    [switch]$CompileCheck,
    [switch]$NoDlss,
    [switch]$CacheAudit,
    # Stage DinurdoJK.exe, its available PDB and the optional local Vercidium
    # DLL in this folder. Created if missing; relative paths resolve against
    # the current directory.
    [Alias('OutDir')][string]$Output,
    # Optional source directory for the matched Slang 2026.8 DLLs.
    [string]$SlangDirectory,
    # Stage the separate, local-only Vercidium SDK viewer alongside the production DLL.
    [switch]$VercidiumViewer
)
$ErrorActionPreference = 'Stop'
$dlssEnabled = -not $NoDlss
# Measure the whole command, not just the Cargo subprocess.
$buildWallClock = [System.Diagnostics.Stopwatch]::StartNew()
$beforeCargoSeconds = $null
$cargoEndSeconds = $null
$cargoBuildElapsed = $null
$stableCargoPath = Join-Path $env:USERPROFILE '.rustup\toolchains\stable-x86_64-pc-windows-msvc\bin\cargo.exe'
$cargoCommand = Get-Command cargo -ErrorAction SilentlyContinue
if (Test-Path -LiteralPath $stableCargoPath) {
    $cargoPath = $stableCargoPath
} elseif ($cargoCommand) {
    $cargoPath = $cargoCommand.Source
} else {
    $cargoPath = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
    if (-not (Test-Path -LiteralPath $cargoPath)) {
        throw 'Rust was not found. Install Rust with rustup, then run this script again.'
    }
}
# Keep local absolute paths (user name, source tree) out of the shipped binary.
# rustc bakes the full path of every source file into panic messages via file!(),
# which otherwise exposes the build machine's user profile in crash reports.
$remapRoots = [System.Collections.Generic.List[string[]]]::new()
# Least specific first: rustc applies the LAST matching rule.
if ($env:USERPROFILE) { $remapRoots.Add(@($env:USERPROFILE, 'home')) }
if ($env:CARGO_HOME)  { $remapRoots.Add(@($env:CARGO_HOME,  'cargo-home')) }
if ($env:RUSTUP_HOME) { $remapRoots.Add(@($env:RUSTUP_HOME, 'rustup-home')) }
$remapRoots.Add(@($PSScriptRoot, 'jka'))

$remapFlags = @()
foreach ($root in $remapRoots) {
    $from = $root[0].TrimEnd('\', '/')
    if ($from) { $remapFlags += "--remap-path-prefix=$from=$($root[1])" }
}
# Drop the absolute .pdb path that the linker records in the executable's debug directory.
$remapFlags += '-Clink-arg=/PDBALTPATH:%_PDB%'

# CARGO_ENCODED_RUSTFLAGS is 0x1f-separated, so flags may contain spaces. Plain
# RUSTFLAGS is split on whitespace and would mangle a source path like
# "D:\Code\Jedi Knight Rust". Setting the encoded form makes cargo ignore RUSTFLAGS,
# so fold any pre-existing value in first.
$existingRustFlags = $env:RUSTFLAGS
$existingEncoded = $env:CARGO_ENCODED_RUSTFLAGS
$separator = [char]0x1f
$inherited = @()
if ($existingEncoded) {
    $inherited = $existingEncoded.Split($separator) | Where-Object { $_ }
} elseif ($existingRustFlags) {
    $inherited = $existingRustFlags.Split(' ') | Where-Object { $_ }
}
# Existing flags can already include this script's remapping flags (for example,
# after a previous failed invocation). Do not append a second copy: Cargo
# fingerprints the entire flag list and would rebuild unchanged dependencies.
$inherited = @($inherited | Where-Object { $remapFlags -cnotcontains $_ })
$env:CARGO_ENCODED_RUSTFLAGS = ($inherited + $remapFlags) -join $separator

# Call the toolchain binaries directly so build scripts that shell out to `rustc`
# skip the rustup proxy (source of the "could not canonicalize path" warnings).
$toolchainBin = Split-Path -Parent $cargoPath
$existingPath = $env:Path
if ($toolchainBin -and (Test-Path -LiteralPath (Join-Path $toolchainBin 'rustc.exe'))) {
    $env:Path = "$toolchainBin;$env:Path"
}

# Build modes ---------------------------------------------------------------
# (no flag)  Cargo 'release' profile: fat LTO, codegen-units=1. Use it for final FPS
#            numbers and shipping. A one-line change costs ~6.5 min (the LTO step).
# -Fast      Optimized iteration: ThinLTO, codegen-units=16, no incremental cache
#            (see [profile.fast] in Cargo.toml).
#            For the user's own playing and FPS numbers.
# -Faster    AI/internal iteration: optimized, but no LTO, so it builds quicker and writes
#            less. For checking visuals and rough relative FPS against other -Faster
#            builds. With -Output it is staged as DinurdoJK-Faster.exe, without a PDB,
#            and never replaces the user's DinurdoJK.exe.
#            Its shader caches are separate (cache\test_build, about 300 MB at most):
#            it reads the player's shaders but never changes or deletes them.
# -CompileCheck  cargo check: errors and warnings only, about 50 MB of writes. No exe, and
#            -Output is ignored. Link errors and a few late compile errors only appear in
#            a real build. (-Check is different: full fmt, tests and Clippy.)
# Each profile has its own cache (target\fast, target\faster). -CompileCheck uses
# target\faster.
# None of them builds jka-probe. Without -Output nothing is copied anywhere: the exe
# stays where Cargo writes it, target\<mode>\DinurdoJK.exe (plain release builds
# land in target\release, Cargo's own folder for that profile).
# -Output <folder>  Copy only DinurdoJK.exe (+ .pdb if built) there (any build). Use
#            -Output target\release to update the game folder after -Fast.
# DLSS is included by default (DLAA and upscaling, Vulkan and DX12). Needs
# DLSS_SDK (NVIDIA DLSS SDK 310.9.1), VULKAN_SDK and libclang.
# -NoDlss    Omit DLSS support and its SDK requirements.
# Toggling DLSS changes Cargo's feature fingerprint and retains another cache.
# Keep nvngx_dlss.dll in DinurdoJK/dependencies/ when building with -Output.
if (([int][bool]$Fast + [int][bool]$Faster + [int][bool]$CompileCheck) -gt 1) { throw 'Choose only one of -Fast, -Faster and -CompileCheck.' }
if (($Fast -or $Faster -or $CompileCheck) -and $Configuration -eq 'Debug') {
    throw 'For -Fast, -Faster or -CompileCheck, omit -Configuration Debug.'
}
if ($Fast) {
    $buildMode = 'fast'
    $profileArguments = @('--profile', 'fast')
} elseif ($Faster -or $CompileCheck) {
    $buildMode = 'faster'
    $profileArguments = @('--profile', 'faster')
} elseif ($Configuration -eq 'Release') {
    $buildMode = 'release'
    $profileArguments = @('--release')
} else {
    $buildMode = 'debug'
    $profileArguments = @()
}
$featureArguments = @()
if ($dlssEnabled) {
    foreach ($name in 'DLSS_SDK', 'VULKAN_SDK') {
        $value = [Environment]::GetEnvironmentVariable($name)
        if (-not $value -or -not (Test-Path -LiteralPath $value)) {
            throw "DLSS is included by default and needs $name set to an existing directory. Set it up (see crates\jka-client\DLAA_VULKAN.md), or use -NoDlss to build without DLSS."
        }
    }
    $featureArguments = @('--features', 'nvidia-dlss')
}
$buildDirectory = Join-Path $PSScriptRoot "target\$buildMode"
$runtimeDirectory = $buildDirectory
if ($CompileCheck -and $Output) {
    Write-Host '-CompileCheck makes no exe; ignoring -Output.' -ForegroundColor DarkYellow
    $Output = ''
}
if ($Output) {
    $runtimeDirectory = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output).TrimEnd('\', '/')
    if ($runtimeDirectory -like '*.exe') {
        throw "-Output takes a folder, not an exe path (the exe is staged with its DLLs and base\): $Output"
    }
}
# A staged -Faster exe gets its own name so it never replaces the user's game.
$executableName = if ($Faster -and $Output) { 'DinurdoJK-Faster.exe' } else { 'DinurdoJK.exe' }
$executable = Join-Path $runtimeDirectory $executableName
$previousExecutable = "$executable.prev"
if ($VercidiumViewer) {
    $vercidiumDevSdk = Join-Path (Split-Path -Parent $PSScriptRoot) 'vericidium audio\3d\native\dev\windows'
    $vercidiumDevFiles = 'vaudionative.dll', 'vaudio-debug-window.exe', 'glfw3.dll'
    foreach ($file in $vercidiumDevFiles) {
        if (-not (Test-Path -LiteralPath (Join-Path $vercidiumDevSdk $file) -PathType Leaf)) {
            throw "-VercidiumViewer needs $file in '$vercidiumDevSdk'."
        }
    }
}

# Near-zero-overhead disk snapshot: list only immediate files in the active
# profile root (not deps/build/incremental); query volume free space via Windows.
# These are net size changes, NEVER write-byte counters.
function Get-ProfileRootFileBytes([string]$Folder) {
    [long]$sum = 0
    if ([System.IO.Directory]::Exists($Folder)) {
        foreach ($file in [System.IO.Directory]::EnumerateFiles($Folder, '*', [System.IO.SearchOption]::TopDirectoryOnly)) {
            try { $sum += ([System.IO.FileInfo]::new($file)).Length } catch { }
        }
    }
    return $sum
}
function Format-SignedBuildBytes([long]$Bytes) {
    if ($Bytes -eq 0) { return '0 B' }
    $prefix = if ($Bytes -gt 0) { '+' } else { '-' }
    $absolute = [math]::Abs([double]$Bytes)
    if ($absolute -ge 1GB) { return ('{0}{1:N2} GiB' -f $prefix, ($absolute / 1GB)) }
    if ($absolute -ge 1MB) { return ('{0}{1:N1} MiB' -f $prefix, ($absolute / 1MB)) }
    if ($absolute -ge 1KB) { return ('{0}{1:N1} KiB' -f $prefix, ($absolute / 1KB)) }
    return ('{0}{1} B' -f $prefix, [long]$absolute)
}
# rustc keys each incremental folder by crate name + a hash of the crate's
# configuration (dependency graph, features, profile, target kind, flags).
# Any Cargo.toml/Cargo.lock/feature edit mints a new hash; rustc only trims old
# sessions INSIDE the current folder and never deletes a superseded folder, so
# each change orphans a full copy (the game crate alone is 3-12 GB). After a
# successful build, keep the two newest folders per crate (the game build plus
# its `cargo test` configuration) and the newest set of hashed game test
# binaries in deps; delete the rest. Skipped while another Cargo/rustc runs.
function Remove-StaleIncrementalCache([string]$Folder) {
    $incremental = Join-Path $Folder 'incremental'
    if (-not [System.IO.Directory]::Exists($incremental)) { return }
    if (Get-Process -Name cargo, rustc -ErrorAction SilentlyContinue) {
        Write-Host '[JKA PRUNE] Skipped: another cargo/rustc process is running.' -ForegroundColor DarkYellow
        return
    }
    $stale = @()
    Get-ChildItem -LiteralPath $incremental -Directory |
        Group-Object { $_.Name -replace '-[0-9a-z]+$', '' } |
        ForEach-Object { $stale += @($_.Group | Sort-Object LastWriteTime -Descending | Select-Object -Skip 2) }
    $deps = Join-Path $Folder 'deps'
    $testFiles = @()
    if ([System.IO.Directory]::Exists($deps)) {
        $testGroups = @(Get-ChildItem -LiteralPath $deps -File -Filter 'DinurdoJK-*' |
            Where-Object { $_.Name -match '^DinurdoJK-[0-9a-f]{16}\.' } |
            Group-Object { $_.Name.Substring(0, 26) } |
            Sort-Object { ($_.Group | Measure-Object LastWriteTime -Maximum).Maximum } -Descending)
        $testFiles = @($testGroups | Select-Object -Skip 1 | ForEach-Object { $_.Group })
    }
    if ($stale.Count -eq 0 -and $testFiles.Count -eq 0) { return }
    $volumeBefore = $null
    try { $volumeBefore = [long]([System.IO.DriveInfo]::new([System.IO.Path]::GetPathRoot($Folder))).AvailableFreeSpace } catch { }
    # Size only what is actually removed (scanned only when there is something to prune).
    [long]$incrementalBytes = 0
    foreach ($item in $stale) {
        [long]$bytes = 0
        try {
            foreach ($file in [System.IO.Directory]::EnumerateFiles($item.FullName, '*', [System.IO.SearchOption]::AllDirectories)) {
                try { $bytes += ([System.IO.FileInfo]::new($file)).Length } catch { }
            }
        } catch { }
        try {
            Remove-Item -LiteralPath $item.FullName -Recurse -Force -ErrorAction Stop
            $incrementalBytes += $bytes
            Write-Host ("  - incremental\{0}  {1:N2} GiB" -f $item.Name, ($bytes / 1GB)) -ForegroundColor DarkGray
        } catch { Write-Warning "Could not remove stale cache $($item.Name): $($_.Exception.Message)" }
    }
    [long]$testBytes = 0
    foreach ($item in $testFiles) {
        try { Remove-Item -LiteralPath $item.FullName -Force -ErrorAction Stop; $testBytes += $item.Length } catch { }
    }
    # Incremental sessions hard-link shared files, so the by-path total can exceed
    # the space the drive actually got back; show both.
    $freed = 'unknown'
    if ($null -ne $volumeBefore) {
        try { $freed = '{0:N2} GiB' -f ((([System.IO.DriveInfo]::new([System.IO.Path]::GetPathRoot($Folder))).AvailableFreeSpace - $volumeBefore) / 1GB) } catch { }
    }
    Write-Host ("[JKA PRUNE] Deleted {0:N2} GiB: {1} incremental folder(s) {2:N2} GiB + {3} test-binary file(s) {4:N2} GiB | drive space regained: {5}" -f (($incrementalBytes + $testBytes) / 1GB), $stale.Count, ($incrementalBytes / 1GB), $testFiles.Count, ($testBytes / 1GB), $freed) -ForegroundColor Green
}
$profileRootBytesBefore = Get-ProfileRootFileBytes $buildDirectory
$volumeDisk = $null
$volumeFreeBefore = $null
try {
    $volumeDisk = [System.IO.DriveInfo]::new([System.IO.Path]::GetPathRoot($PSScriptRoot))
    if ($volumeDisk.IsReady) { $volumeFreeBefore = [long]$volumeDisk.AvailableFreeSpace }
} catch { $volumeDisk = $null }

# Cargo's per-target reuse is lightweight. A full directory/NTFS scan is not.
# Load NTFS probes only for explicit -CacheAudit requests.
if ($CacheAudit) {
    . (Join-Path $PSScriptRoot 'scripts\build-cache-ntfs.ps1')
}
. (Join-Path $PSScriptRoot 'scripts\build-cache-report.ps1')

# Restore upstream SMAA 0.21 with WGPU default backends disabled.
. (Join-Path $PSScriptRoot 'scripts\ensure-smaa-vendor.ps1')
. (Join-Path $PSScriptRoot 'scripts\ensure-openal-runtime.ps1')

# Move the live executable aside (Windows allows renaming an exe that is running)
# so a game that is already open keeps using the old image while the new
# DinurdoJK.exe is written beside it.
function Preserve-RunningExecutable {
    if (-not (Test-Path -LiteralPath $executable)) { return }

    # Clean up old backups once their game processes have exited. Locked
    # executables are kept and never have to be deleted for a build to succeed.
    Get-ChildItem -LiteralPath $runtimeDirectory -Filter "$executableName.prev.inuse-*" -File -ErrorAction SilentlyContinue | ForEach-Object {
        try { Remove-Item -LiteralPath $_.FullName -Force -ErrorAction Stop } catch { }
    }

    # Move-Item -Force does not replace an existing .prev on Windows.
    # An in-use older backup gets a unique name, so we can preserve the
    # current executable as .prev without breaking the running game.
    if (Test-Path -LiteralPath $previousExecutable) {
        try {
            Remove-Item -LiteralPath $previousExecutable -Force -ErrorAction Stop
        } catch {
            $parked = "$previousExecutable.inuse-$([guid]::NewGuid().ToString('N'))"
            Move-Item -LiteralPath $previousExecutable -Destination $parked -ErrorAction Stop
            Write-Host "Older executable still in use; preserved: $parked" -ForegroundColor DarkYellow
        }
    }
    Move-Item -LiteralPath $executable -Destination $previousExecutable -ErrorAction Stop
    Write-Host "Preserved current executable: $previousExecutable"
}

# Copy a build output into the runtime folder unless an identical file is already
# there. A file the running game holds open (phonon.dll, or the .pdb under a
# debugger) is reported and skipped instead of failing the build.
function Sync-RuntimeFile([string]$Source) {
    if (-not (Test-Path -LiteralPath $Source)) { return }
    $destination = Join-Path $runtimeDirectory (Split-Path -Leaf $Source)
    if ((Test-Path -LiteralPath $destination) -and
        (Get-FileHash -LiteralPath $Source).Hash -eq (Get-FileHash -LiteralPath $destination).Hash) {
        return
    }
    try {
        Copy-Item -LiteralPath $Source -Destination $destination -Force -ErrorAction Stop
    } catch {
        Write-Warning "Could not update $destination (in use?): $($_.Exception.Message)"
    }
}

# Preserve identical support files: Copy-Item -Force always rewrites them.
function Sync-IfDifferent([string]$Source, [string]$Destination) {
    if (-not (Test-Path -LiteralPath $Source)) { throw "Missing build support file: $Source" }
    if (Test-Path -LiteralPath $Destination) {
        $sourceInfo = Get-Item -LiteralPath $Source
        $destinationInfo = Get-Item -LiteralPath $Destination
        if ($sourceInfo.Length -eq $destinationInfo.Length -and
            (Get-FileHash -LiteralPath $Source).Hash -eq (Get-FileHash -LiteralPath $Destination).Hash) {
            return
        }
    }
    Copy-Item -LiteralPath $Source -Destination $Destination -Force
}

function Sync-SlangRuntime {
    if (-not $SlangDirectory) { return }
    $files = 'slang-compiler.dll', 'slang-glslang.dll'
    foreach ($file in $files) {
        if (-not (Test-Path -LiteralPath (Join-Path $SlangDirectory $file) -PathType Leaf)) {
            throw "Missing $file in Slang directory '$SlangDirectory'."
        }
    }
    $destination = Join-Path $runtimeDirectory 'DinurdoJK\dependencies'
    New-Item -ItemType Directory -Force -Path $destination | Out-Null
    foreach ($file in $files) {
        Sync-IfDifferent -Source (Join-Path $SlangDirectory $file) -Destination (Join-Path $destination $file)
    }
}

# Keep the two profiles' incremental settings deterministic and independent of
# the caller's environment. Original values are restored in finally.
$previousCargoIncremental = $env:CARGO_INCREMENTAL
# -Fast must not inherit '1': it overrides Cargo.toml and makes every crate rewrite
# its cache (over 1 GB more disk writes per build).
if ($Fast) { $env:CARGO_INCREMENTAL = $null }
if ($Faster -or $CompileCheck) { $env:CARGO_INCREMENTAL = '0' }
# Baked in at compile time: a test build only reads the player's shader caches and
# keeps its own in cache\test_build. -CompileCheck sets it too because it shares
# target\faster; every other build must not inherit it. Restored in finally.
$previousTestBuild = $env:DINURDOJK_TEST_BUILD
$env:DINURDOJK_TEST_BUILD = if ($Faster -or $CompileCheck) { '1' } else { $null }
# The auto-updater's Ed25519 verification key is baked in at compile time. It is
# the public half of the signing pair, so it is committed in update-public-key.hex.
# An already-set variable (CI, or a local key override) wins. Restored in finally.
$previousUpdateKey = $env:DINURDOJK_UPDATE_PUBLIC_KEY_HEX
$updateKeyFile = Join-Path $PSScriptRoot 'update-public-key.hex'
if (-not $env:DINURDOJK_UPDATE_PUBLIC_KEY_HEX -and (Test-Path -LiteralPath $updateKeyFile)) {
    $env:DINURDOJK_UPDATE_PUBLIC_KEY_HEX = ([System.IO.File]::ReadAllText($updateKeyFile)).Trim()
}
$buildSucceeded = $false
$cacheReport = New-CargoArtifactReport
$cacheSnapshot = $null
Push-Location $PSScriptRoot
try {
    if ($CacheAudit) {
        $cacheSnapshot = Get-BuildOutputSnapshot -BuildDirectory $buildDirectory -RuntimeDirectory $runtimeDirectory
    }
    Ensure-PatchedSmaaVendor -WorkspaceRoot $PSScriptRoot
    Ensure-OpenALRuntime -WorkspaceRoot $PSScriptRoot | Out-Null
    # Refresh the dependency graph once when upgrading an older checkout.
    $lockfile = Join-Path $PSScriptRoot 'Cargo.lock'
    $lockText = if (Test-Path -LiteralPath $lockfile) { [System.IO.File]::ReadAllText($lockfile) } else { '' }
    $staleGraphicsLock = (-not $lockText) -or
        ($lockText -match '(?m)^name = "wgpu"\r?\nversion = "29\.') -or
        ($lockText -match '(?m)^name = "smaa"\r?\nversion = "0\.20\.0"')
    # DLSS needs dlss_wgpu/bindgen, which builds without DLSS may not have downloaded.
    if ($Fetch -or $staleGraphicsLock -or $dlssEnabled) {
        & $cargoPath fetch
        if ($LASTEXITCODE -ne 0) { throw 'Dependency download failed.' }
    }
    if ($Check) {
        & $cargoPath fmt --all -- --check
        if ($LASTEXITCODE -ne 0) { throw 'Formatting check failed.' }
        & $cargoPath test --workspace --offline --locked @profileArguments @featureArguments
        if ($LASTEXITCODE -ne 0) { throw 'Tests failed.' }
        & $cargoPath clippy --workspace --all-targets --offline --locked @profileArguments @featureArguments -- -D warnings
        if ($LASTEXITCODE -ne 0) { throw 'Clippy failed.' }
    }
    # Without -Output Cargo links straight into the runtime folder. A game running
    # from there holds the exe, so move it aside first; otherwise leave it alone
    # (no .prev copy kept on disk).
    $buildsInPlace = $buildDirectory -eq $runtimeDirectory
    $executableRunning = @(Get-Process -Name 'DinurdoJK' -ErrorAction SilentlyContinue |
        Where-Object { try { $_.Path -eq $executable } catch { $false } }).Count -gt 0
    if ($buildsInPlace -and $executableRunning -and -not $CompileCheck) { Preserve-RunningExecutable }
    # Keep JSON artifact accounting, but let Cargo render rustc diagnostics to its
    # own stderr. The previous plain-JSON rendering lost the normal error/warning
    # colors when PowerShell reprinted it. stderr is not part of this pipeline.
    $cargoCommandName = if ($CompileCheck) { 'check' } else { 'build' }
    $cargoArguments = @($cargoCommandName, '--package', 'DinurdoJK', '--offline', '--locked') + $profileArguments + $featureArguments + @('--message-format=json,json-render-diagnostics')
    $beforeCargoSeconds = $buildWallClock.Elapsed.TotalSeconds
    $cargoBuildTimer = [System.Diagnostics.Stopwatch]::StartNew()
    & $cargoPath @cargoArguments | ForEach-Object {
        $line = [string]$_
        if (-not $line.StartsWith('{')) { Write-Host $line; return }
        try { $msg = $line | ConvertFrom-Json -ErrorAction Stop } catch {
            Write-Host $line
            return
        }
        switch ($msg.reason) {
            'compiler-artifact' {
                # Reporting must never turn a successful Cargo build into a failed one.
                try {
                    Add-CargoArtifactMessage -Report $cacheReport -Message $msg
                } catch {
                    Write-Warning "Could not process Cargo artifact metadata: $($_.Exception.Message)"
                }
            }
            # json-render-diagnostics already prints diagnostics via Cargo's stderr;
            # never echo the JSON copies or warnings/errors would appear twice.
            'compiler-message' { }
            'build-finished' { }
            'build-script-executed' { }
            default { Write-Host $line }
        }
    }
    $cargoExitCode = $LASTEXITCODE
    $cargoBuildTimer.Stop()
    $cargoBuildElapsed = $cargoBuildTimer.Elapsed
    $cargoEndSeconds = $buildWallClock.Elapsed.TotalSeconds
    if ($cargoExitCode -ne 0) {
        if ($buildsInPlace -and -not (Test-Path -LiteralPath $executable) -and (Test-Path -LiteralPath $previousExecutable)) {
            Move-Item -LiteralPath $previousExecutable -Destination $executable
            Write-Host 'Build failed; restored the previous executable.'
        }
        throw 'Build failed. Check the Rust and MSVC toolchain messages above.'
    }
    # Pruning runs at the very end (finally block), after the exe is copied.
    $buildSucceeded = $true
    if ($CompileCheck) {
        # Nothing was linked, so there is nothing to stage.
        Write-Host "`nCompile check passed. No exe was produced." -ForegroundColor Green
        return
    }
    Sync-SlangRuntime
    $vercidiumDll = Join-Path (Split-Path -Parent $PSScriptRoot) 'vericidium audio\3d\native\production\windows\vaudionative.dll'
    if (Test-Path -LiteralPath $vercidiumDll -PathType Leaf) {
        $vercidiumDependencies = Join-Path $runtimeDirectory 'DinurdoJK\dependencies'
        New-Item -ItemType Directory -Force -Path $vercidiumDependencies | Out-Null
        Sync-IfDifferent -Source $vercidiumDll -Destination (Join-Path $vercidiumDependencies 'vaudionative.dll')
    }
    if ($VercidiumViewer) {
        $viewerDirectory = Join-Path $runtimeDirectory 'DinurdoJK\dependencies\vercidium-dev'
        New-Item -ItemType Directory -Force -Path $viewerDirectory | Out-Null
        foreach ($file in $vercidiumDevFiles) {
            Sync-IfDifferent -Source (Join-Path $vercidiumDevSdk $file) -Destination (Join-Path $viewerDirectory $file)
        }
    }
    if (-not $buildsInPlace) {
        New-Item -ItemType Directory -Force -Path $runtimeDirectory | Out-Null
        $builtExecutable = Join-Path $buildDirectory 'DinurdoJK.exe'
        $unchanged = (Test-Path -LiteralPath $executable) -and
            (Get-FileHash -LiteralPath $builtExecutable).Hash -eq (Get-FileHash -LiteralPath $executable).Hash
        # Overwrite in place; set the old executable aside (.prev)
        # only if a running game holds it open.
        if (-not $unchanged) {
            try {
                Copy-Item -LiteralPath $builtExecutable -Destination $executable -Force -ErrorAction Stop
            } catch {
                Preserve-RunningExecutable
                Copy-Item -LiteralPath $builtExecutable -Destination $executable -Force
            }
        }
        # The pdb only exists for profiles that emit one.
        # -Faster's stays in target\faster: copying it would overwrite the user's.
        if (-not $Faster) { Sync-RuntimeFile (Join-Path $buildDirectory 'DinurdoJK.pdb') }
        Write-Host "`nBuilt ($buildMode): $executable"
        return
    }
    if ($dlssEnabled) {
        # NGX loads the DLAA runtime from the executable's folder.
        Sync-IfDifferent -Source (Join-Path $env:DLSS_SDK 'lib\Windows_x86_64\rel\nvngx_dlss.dll') -Destination (Join-Path $runtimeDirectory 'nvngx_dlss.dll')
    }
    $modeLabel = if ($dlssEnabled) { "$buildMode+dlss" } else { $buildMode }
    Set-Content -LiteralPath "$executable.mode" -Value "$modeLabel $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')" -Encoding ascii
    Write-Host "`nBuilt ($buildMode): $executable"
    if ($Fast) { Write-Host '(-Fast: ThinLTO, codegen-units 16, incremental OFF)' }
    if ($Faster) { Write-Host '(-Faster: optimized, no LTO, incremental OFF; compare FPS only with other -Faster builds)' }
} finally {
    # Normal builds never recursively scan target output or query NTFS file IDs.
    # Full file sizes and hard-link accounting are opt-in via -CacheAudit.
    $stagingSeconds = if ($null -ne $cargoEndSeconds) {
        $buildWallClock.Elapsed.TotalSeconds - $cargoEndSeconds
    } else { [double]0 }
    $auditClock = [System.Diagnostics.Stopwatch]::StartNew()
    if ($CacheAudit -and $null -ne $cacheSnapshot) {
        try {
            Show-BuildCacheReport -BuildDirectory $buildDirectory -RuntimeDirectory $runtimeDirectory -Before $cacheSnapshot -Artifacts $cacheReport
        } catch {
            Write-Warning "Build-cache reporting failed (build artifacts are unaffected): $($_.Exception.Message)"
        }
    } else {
        Write-Host ("[JKA CACHE] Cargo: {0} fresh, {1} compiled" -f $cacheReport.FreshTargets, $cacheReport.BuiltTargets) -ForegroundColor Green
        Write-Host '  Size and NTFS hard-link scan skipped. Run with -CacheAudit for details.' -ForegroundColor DarkGray
    }
    $auditClock.Stop()
    Pop-Location
    $env:CARGO_ENCODED_RUSTFLAGS = $existingEncoded
    $env:Path = $existingPath
    $env:CARGO_INCREMENTAL = $previousCargoIncremental
    $env:DINURDOJK_TEST_BUILD = $previousTestBuild
    $env:DINURDOJK_UPDATE_PUBLIC_KEY_HEX = $previousUpdateKey
    $buildWallClock.Stop()
    $cargoSeconds = if ($null -ne $cargoBuildElapsed) { $cargoBuildElapsed.TotalSeconds } else { [double]0 }
    $preSeconds = if ($null -ne $beforeCargoSeconds) { $beforeCargoSeconds } else { $buildWallClock.Elapsed.TotalSeconds - $auditClock.Elapsed.TotalSeconds }
    Write-Host ("[JKA TIME] Setup {0:N2}s | Cargo {1:N2}s | Staging {2:N2}s | Cache report {3:N2}s | TOTAL {4:N2}s" -f $preSeconds, $cargoSeconds, $stagingSeconds, $auditClock.Elapsed.TotalSeconds, $buildWallClock.Elapsed.TotalSeconds) -ForegroundColor Cyan
    # Cheap disk summary: no recursive scans and no per-file NTFS queries.
    $profileRootDelta = (Get-ProfileRootFileBytes $buildDirectory) - $profileRootBytesBefore
    Write-Host ("[JKA DISK] target\{0} top-level files: {1} (nonrecursive)" -f $buildMode, (Format-SignedBuildBytes $profileRootDelta)) -ForegroundColor Cyan
    if ($null -ne $volumeFreeBefore -and $null -ne $volumeDisk) {
        try {
            $volumeUsedDelta = $volumeFreeBefore - [long]$volumeDisk.AvailableFreeSpace
            Write-Host ("           Drive {0} net used: {1} (volume-wide, includes other activity)" -f $volumeDisk.Name, (Format-SignedBuildBytes $volumeUsedDelta)) -ForegroundColor DarkGray
        } catch { }
    }
    Write-Host '           Net size changes only; not SSD write bytes. -CacheAudit for full breakdown.' -ForegroundColor DarkGray
    # Last step: the exe is already staged and usable, so the prune (and the
    # sizing it does only when something is stale) never delays the build.
    # Pruning must never fail a successful build.
    if ($buildSucceeded) {
        try { Remove-StaleIncrementalCache $buildDirectory } catch { Write-Warning "Cache prune failed: $($_.Exception.Message)" }
    }
}
