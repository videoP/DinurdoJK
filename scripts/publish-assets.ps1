<#
Publish assets/dinurdo-assets.pk4 to the the rolling GitHub release `assets-latest` (overwriting the previous file; repo release immutability must be off),
and write the pin assets/dinurdo-assets.pk4.sha256 that CI verifies. Commit the pin; the pk4 itself is not in git.
Needs the GitHub CLI: winget install GitHub.cli ; gh auth login
#>
param([switch]$PinOnly)  # -PinOnly: no gh/token; just write the pin, then upload the pk4 by hand in the browser
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$pack = 'assets/dinurdo-assets.pk4'
if (-not $PinOnly -and -not (Get-Command gh -ErrorAction SilentlyContinue)) { throw 'gh CLI not found: winget install GitHub.cli, then gh auth login' }
if (-not (Test-Path $pack)) { throw "Missing $pack" }
$size = (Get-Item $pack).Length
if ($size -ge 2GB) { throw "$pack is $size bytes; release assets are limited to 2 GiB" }
$hash = (Get-FileHash $pack -Algorithm SHA256).Hash.ToLower()
$tag = 'assets-latest'
if (-not $PinOnly) {
    gh release view $tag *> $null
    if ($LASTEXITCODE -ne 0) {
        # Prerelease and not-latest so the updater's releases/latest and the version publisher never see it.
        gh release create $tag --prerelease --latest=false --title 'Rolling asset pack' `
            --notes 'Rolling dinurdo-assets.pk4 for CI and development. Overwritten on each update; not a game release.'
        if ($LASTEXITCODE -ne 0) { throw 'gh release create failed' }
    }
    gh release upload $tag $pack --clobber
    if ($LASTEXITCODE -ne 0) { throw 'gh release upload failed' }
}
[System.IO.File]::WriteAllText((Join-Path $root "$pack.sha256"), "$hash  dinurdo-assets.pk4`n")
Write-Host "Published $pack ($([math]::Round($size / 1MB, 1)) MB) sha256 $hash"
if ($PinOnly) { Write-Host "Now upload $pack to https://github.com/videoP/DinurdoJK/releases/tag/$tag (edit the release: delete the old file, add the new one)." }
Write-Host "Commit assets/dinurdo-assets.pk4.sha256 so CI builds this pack."
