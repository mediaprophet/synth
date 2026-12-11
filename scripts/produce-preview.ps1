param(
    [Parameter(Mandatory = $true)]
    [string]$Source,
    [string]$Name,
    [string]$Project = "",
    [string]$OutputRoot = ""
)

$ErrorActionPreference = "Stop"

$candidates = @(
    "C:\cargo-target\synth-cli\debug\synth.exe",
    "C:\github\synth\target-prod\debug\synth.exe",
    "C:\github\synth\target-studio\debug\synth.exe"
)
$synth = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $synth) {
    throw "Build the preview CLI first: cargo build --target-dir C:\cargo-target\synth-cli --bin synth --features preview"
}
if (-not (Test-Path -LiteralPath $Source)) {
    throw "Missing vibe: $Source"
}

$cfgPath = Join-Path $HOME ".synth\workspace.json"
if ([string]::IsNullOrWhiteSpace($OutputRoot)) {
    if (-not [string]::IsNullOrWhiteSpace($env:SYNTH_OUTPUT_ROOT)) {
        $OutputRoot = $env:SYNTH_OUTPUT_ROOT
    } elseif (Test-Path -LiteralPath $cfgPath) {
        try {
            $cfg = Get-Content -LiteralPath $cfgPath -Raw | ConvertFrom-Json
            if ($cfg.output_root) { $OutputRoot = $cfg.output_root }
        } catch {}
    }
}
if ([string]::IsNullOrWhiteSpace($OutputRoot)) {
    $OutputRoot = "C:\synth-output"
}

if ([string]::IsNullOrWhiteSpace($Project)) {
    if (-not [string]::IsNullOrWhiteSpace($Name)) {
        $Project = ($Name -replace '[^A-Za-z0-9_-]', '-').Trim('-')
    } else {
        $Project = ([IO.Path]::GetFileNameWithoutExtension($Source) -replace '[^A-Za-z0-9_-]', '-').Trim('-')
    }
}
if ([string]::IsNullOrWhiteSpace($Project)) {
    $Project = "preview-work"
}

$stamp = Get-Date -Format "yyyyMMdd-HHmmss-ffffff"
$rand = [guid]::NewGuid().ToString("N").Substring(0, 6)
$runId = "run-$stamp-$PID-$rand"

$runDir = Join-Path $OutputRoot "projects\$Project\runs\$runId"
$artifactsDir = Join-Path $runDir "artifacts"
$previewsDir = Join-Path $runDir "previews"
$export = Join-Path $artifactsDir "export"
$hmc = Join-Path $artifactsDir "$Project.hmc"
$html = Join-Path $previewsDir "$Project.html"

$env:SYNTH_OUTPUT_ROOT = $OutputRoot
& $synth produce --profile files --project $Project --run-id $runId --source $Source --out $hmc --export-dir $export --present $html
if ($LASTEXITCODE -ne 0) { throw "produce failed" }

Get-ChildItem -LiteralPath $export -Filter *.10d -Recurse | ForEach-Object {
    $preview = Join-Path $previewsDir "review-$($_.BaseName)"
    & $synth preview --asset $_.FullName --out $preview
    if ($LASTEXITCODE -ne 0) { throw "preview failed for $($_.Name)" }
}

Write-Host "Run      $runDir"
Write-Host "HMC      $hmc"
Write-Host "Export   $export"
Write-Host "HTML     $html"
Write-Host "Previews $previewsDir"
Write-Host "Review the PNG files under $previewsDir before calling the shape done."
