# Runs a fixed wave on Costadelsol using a private copy of the game configuration.
# Build the client first. Python requires Pillow and numpy. Only -RefreshReference
# uses the network and requires the ShoreBreak capture tool and its Node packages.
param(
    [string]$Game = 'C:\Games\JK',
    [string]$ShoreBreak = 'D:\Code\ShoreBreak-main',
    [switch]$RefreshReference
)
$ErrorActionPreference='Stop'
$artifacts = Join-Path (Split-Path $PSScriptRoot) 'artifacts'
$run = Join-Path $artifacts 'shorebreak-replay'
$reference = Join-Path $artifacts 'shorebreak-live'
if ($RefreshReference) {
    & node (Join-Path $ShoreBreak 'tools\capture.mjs') --url https://shorebreak-living-coast.netlify.app --w 1024 --h 576 --times 2.90,3.12,3.42,4.10 --out $reference --params 'noshake&quality=high' --eval "(()=>{let e=window.__explore,c=window.__scene.camera;e.pos.x=-3;e.pos.z=1.4;e.update=()=>{c.position.set(-3,1.1,1.4);c.rotation.set(-0.157,-1.0472,0,'YXZ');c.updateMatrixWorld()};return true})()"
    if ($LASTEXITCODE -ne 0) { throw 'Could not capture the live site' }
}
$base=Join-Path $run 'base'
New-Item -ItemType Directory -Path $base -Force | Out-Null
$cfg=[IO.File]::ReadAllText((Join-Path $Game 'JKA GameData\base\DinurdoJK.cfg'))
# Level 3 plus a 44-unit eye height. At 16:9 cg_fov is the 4:3 horizontal FOV.
$settings = @{
    r_ocean = 1
    r_oceanType = 5
    r_tidewaterShoreBreak = 1
    r_tidewaterShoreStrength = 1
    r_tidewaterShoreFullSea = 1
    r_blueWaterHeight = 1
    r_mode = -1
    r_customwidth = 1024
    r_customheight = 576
    r_fullscreen = 0
    cg_fov = '73.15'
}
foreach ($key in $settings.Keys) {
    $pattern = '(?im)^seta ' + $key + ' "[^"]*"'
    $line = 'seta ' + $key + ' "' + $settings[$key] + '"'
    if ($cfg -match $pattern) { $cfg = $cfg -replace $pattern,$line }
    else { $cfg += [Environment]::NewLine + $line }
}
[IO.File]::WriteAllText((Join-Path $base 'DinurdoJK.cfg'),$cfg)
$previousReplay = $env:DJK_SHOREBREAK_REPLAY
$pathsFile=Join-Path $Game 'DinurdoJK\DinurdoJK-paths.ini'
$oldHome=[regex]::Match([IO.File]::ReadAllText($pathsFile),'(?m)^fs_homepath=[^\r\n]*').Value
$commands=@('set r_mode -1','set r_customwidth 1024','set r_customheight 576','set r_fullscreen 0','set r_swapInterval 0','set com_maxfps 90','set cg_draw2D 0','set cg_drawGun 0','set cg_thirdPerson 0','set cg_fpls 1','set sensitivity 0','set con_notifytime -1','team free','noclip','perfsample 2 start','setviewpos_exact 758 1930 10 8.36 9','perfsample 26 coast','quit')
[IO.File]::WriteAllLines((Join-Path $base 'shorecheck.cfg'),$commands)
$stdout=Join-Path $run 'stdout.log'
$stderr=Join-Path $run 'stderr.log'
$start = [DateTime]::UtcNow
$env:DJK_SHOREBREAK_REPLAY = $run
try {
  $p=Start-Process -FilePath (Join-Path $Game 'DinurdoJK.exe') -WorkingDirectory $Game -ArgumentList @('--base',('"'+(Join-Path $Game 'JKA GameData\base')+'"'),'--map','costadelsol','+set','fs_homepath',('"'+$run+'"'),'+exec','shorecheck.cfg') -WindowStyle Hidden -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
  $null=$p.Handle
  if(!$p.WaitForExit(210000)){ $p.Kill(); $p.WaitForExit(); throw 'Replay timed out' }
  if ($p.ExitCode -ne 0) { throw "Game exited with $($p.ExitCode). Check $stderr" }
} finally {
  $env:DJK_SHOREBREAK_REPLAY = $previousReplay
  $paths=[IO.File]::ReadAllText($pathsFile)
  if($oldHome -and $paths.Contains("fs_homepath=$run")){[IO.File]::WriteAllText($pathsFile,$paths.Replace("fs_homepath=$run",$oldHome))}
}
& python (Join-Path $PSScriptRoot 'shorebreak-replay.py') $run $reference ([DateTimeOffset]$start).ToUnixTimeMilliseconds()
if ($LASTEXITCODE -ne 0) { throw "Missing or invalid samples. Check $stderr" }
