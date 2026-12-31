param(
    [string[]]$Slugs,
    [switch]$SkipDone,
    [string]$Synth = "C:\Users\Hp\AppData\Local\Programs\Webizen AI Synth\synth.exe"
)
# Produce + preview each groundcover species with the Synth CLI (create-only outputs under target-prod\runs),
# then copy verified outputs into <slug>\dist and <slug>\previews.
$ErrorActionPreference = "Continue"
$env:SYNTH_GPU_PREFERENCE = "discrete-only"
$env:QUALIA_GPU_PREFERENCE = "discrete-only"
$env:SYNTH_REJECT_IGPU = "1"
$env:QUALIA_REJECT_IGPU = "1"
$env:SYNTH_GPU_BACKEND = "cuda"
$env:QUALIA_WGPU_BACKEND = "vulkan"
$env:QUALIA_RENDER_WGPU_BACKEND = "vulkan"
$eco = Split-Path $PSScriptRoot -Parent | Split-Path -Parent
$reg = Get-Content (Join-Path (Split-Path $PSScriptRoot -Parent) "species-registry.json") -Raw | ConvertFrom-Json
if (-not $Slugs) { $Slugs = $reg.species | ForEach-Object { $_.slug } }
$Slugs = $Slugs | ForEach-Object { $_ -split ',' } | Where-Object { $_ }
if ($SkipDone) { $Slugs = $Slugs | Where-Object { -not (Test-Path (Join-Path $eco "$_\dist\receipt.json")) } }
$runs = "C:\github\synth\target-prod\runs"
New-Item -ItemType Directory -Force -Path $runs | Out-Null
$summary = @()
foreach ($s in $Slugs) {
    $repo = Join-Path $eco $s
    $src = Join-Path $repo "source\$s.vibe"
    $stamp = "$s-16g-$(Get-Date -Format 'yyyyMMdd-HHmmss-fff')-$([guid]::NewGuid().ToString('N').Substring(0,6))"
    $run = Join-Path $runs $stamp
    Write-Host "== $s -> $run"
    $log = "$run.log"
    & $Synth produce --profile files --quality-profile production16 --source $src --out "$run.hmc" --export-dir $run --present "$run.html" *> $log
    $ok = ($LASTEXITCODE -eq 0) -and (Test-Path "$run.hmc")
    if (-not $ok) {
        Write-Host "   PRODUCE FAILED (see $log)"; Get-Content $log -Tail 15
        $summary += [pscustomobject]@{ slug = $s; status = "produce_failed"; log = $log }
        continue
    }
    $dist = Join-Path $repo "dist"; $prev = Join-Path $repo "previews"
    New-Item -ItemType Directory -Force -Path $dist, $prev | Out-Null
    Copy-Item "$run.hmc" (Join-Path $dist "$s.hmc") -Force
    Get-ChildItem $run -File | ForEach-Object {
        if ($_.Extension -in ".10d", ".m64", ".emf") { Copy-Item $_.FullName $dist -Force } else { Copy-Item $_.FullName $prev -Force }
    }
    Copy-Item "$run.html" (Join-Path $prev "index.html") -Force
    $pv = "$run-preview"
    & $Synth preview --asset (Join-Path $run "$s.10d") --out $pv --hmc "$run.hmc" --asset-key "$s.10d" *> "$pv.log"
    if (-not (Test-Path $pv)) {
        & $Synth preview --asset (Join-Path $run "$s.10d") --out $pv *> "$pv.log"
    }
    if (Test-Path $pv) {
        Get-ChildItem $pv -File | Where-Object { $_.Name -ne "receipt.json" } | Copy-Item -Destination $prev -Force
        if (Test-Path (Join-Path $pv "receipt.json")) {
            Copy-Item (Join-Path $pv "receipt.json") (Join-Path $prev "preview-receipt.json") -Force
        }
    }
    $voOut = & $Synth verify-outputs $dist 2>&1 | Out-String
    [System.IO.File]::WriteAllText((Join-Path $dist "verify-outputs.json"), $voOut, [System.Text.UTF8Encoding]::new($false))
    $h = (Get-FileHash "$run.hmc" -Algorithm SHA256).Hash.ToLower()
    $hmcBytes = (Get-Item "$run.hmc").Length
    $receipt = [ordered]@{
        schema = "intenteco.species-production-receipt/v1"; work_packet = "WEB-WP-16G"; taxon = $s
        producer_cli = $Synth; quality_profile = "production16"; run = $run
        hmc = [ordered]@{ path = (Join-Path $dist "$s.hmc"); bytes = $hmcBytes; sha256 = $h }
        produced_at = (Get-Date).ToString("o")
        replay_verified = $false; human_review = "not_performed"
    }
    $receipt | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $dist "receipt.json") -Encoding UTF8
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $run, "$run.hmc", "$run.html", "$run.log", $pv, "$pv.log"
    $summary += [pscustomobject]@{ slug = $s; status = "ok"; sha256 = $h.Substring(0, 16); bytes = $hmcBytes }
}
$summary | Format-Table -AutoSize
