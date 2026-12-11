<#
.SYNOPSIS
    Synth Workspace Root Configuration, Project/Run Management & Garbage Cleanup Utility.

.DESCRIPTION
    Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
    Wraps `synth workspace` (and provides a fallback PowerShell inspect mode) so Synth
    artefacts stay organized outside `C:\github` (default `C:\synth-output`) under:
      <OutputRoot>\projects\<project>\runs\<run-id>\{artifacts,previews,receipts,scratch}
      <OutputRoot>\projects\<project>\staged\
      <OutputRoot>\colab\
      <OutputRoot>\.synth\

.EXAMPLE
    .\scripts\synth-workspace-clean.ps1 -Action status
    .\scripts\synth-workspace-clean.ps1 -Action set-root -OutputRoot "C:\synth-output" -InputRoot "C:\github" -SyncClients
    .\scripts\synth-workspace-clean.ps1 -Action clean -IncludeDxf
    .\scripts\synth-workspace-clean.ps1 -Action clean -IncludeDxf -KeepRuns 5 -Apply
    .\scripts\synth-workspace-clean.ps1 -Action relocate -FromDir "C:\github\synth\production" -OutputRoot "C:\synth-output" -Apply
#>
param(
    [ValidateSet("status", "set-root", "list-projects", "clean", "relocate")]
    [string]$Action = "status",
    [string]$OutputRoot = "C:\synth-output",
    [string]$InputRoot = "C:\github",
    [string]$TargetDir = "",
    [string]$FromDir = "C:\github\synth\production",
    [int]$KeepRuns = -1,
    [switch]$IncludeDxf,
    [switch]$SyncClients,
    [switch]$PersistUserEnv,
    [switch]$Apply
)

$ErrorActionPreference = "Stop"

$candidates = @(
    "C:\cargo-target\synth-cli\debug\synth.exe",
    "C:\github\synth\target-prod\debug\synth.exe",
    "$env:LOCALAPPDATA\Programs\Webizen AI Synth\synth.exe"
)
$synthExe = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $synthExe) {
    throw "synth.exe not found. Build with: cargo build --target-dir C:\cargo-target\synth-cli --bin synth --features preview"
}

switch ($Action) {
    "status" {
        & $synthExe workspace status
    }
    "list-projects" {
        & $synthExe workspace list-projects
    }
    "set-root" {
        $cliArgs = @("workspace", "set-root", $OutputRoot, "--input-root", $InputRoot)
        if ($SyncClients) { $cliArgs += "--sync-clients" }
        & $synthExe @cliArgs
        if ($LASTEXITCODE -ne 0) { throw "synth workspace set-root failed" }
        if ($PersistUserEnv) {
            [Environment]::SetEnvironmentVariable("SYNTH_OUTPUT_ROOT", $OutputRoot, "User")
            [Environment]::SetEnvironmentVariable("SYNTH_INPUT_ROOT", $InputRoot, "User")
            $env:SYNTH_OUTPUT_ROOT = $OutputRoot
            $env:SYNTH_INPUT_ROOT = $InputRoot
            Write-Host "Persisted User environment variables SYNTH_OUTPUT_ROOT=$OutputRoot and SYNTH_INPUT_ROOT=$InputRoot"
        }
    }
    "clean" {
        $cliArgs = @("workspace", "clean")
        if (-not [string]::IsNullOrWhiteSpace($TargetDir)) {
            $cliArgs += @("--dir", $TargetDir)
        }
        if ($IncludeDxf) { $cliArgs += "--include-dxf" }
        if ($KeepRuns -ge 0) { $cliArgs += @("--keep-runs", "$KeepRuns") }
        if ($Apply) { $cliArgs += "--apply" } else { $cliArgs += "--dry-run" }
        & $synthExe @cliArgs
    }
    "relocate" {
        $cliArgs = @("workspace", "relocate", "--from", $FromDir, "--to", $OutputRoot)
        if ($Apply) { $cliArgs += "--apply" } else { $cliArgs += "--dry-run" }
        & $synthExe @cliArgs
    }
}
