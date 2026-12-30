<#
.SYNOPSIS
    Sinkronisasi semua repo ekosistem Pakem Framework berdasarkan versi/tag GitHub.
.EXAMPLE
    .\scripts\pull-ecosystem.ps1             # fetch tags + git pull --ff-only di branch aktif tiap repo
    .\scripts\pull-ecosystem.ps1 -Tag        # fetch tags + checkout tag rilis terbaru (detached HEAD)
    .\scripts\pull-ecosystem.ps1 -DryRun     # cek status & tag terbaru tanpa mengubah file lokal
#>
param(
    [switch]$Tag,
    [switch]$DryRun,
    [string]$Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
)

$ErrorActionPreference = "Continue"
$mode = if ($Tag) { "tag" } else { "branch" }

$repos = @(
    "framework",
    "pakem-orm",
    "pakem-derive",
    "pakem-blade",
    "pakem-live",
    "indonesia-script",
    "canting",
    "pakem",
    "docs",
    ".github",
    "examples-contact-manager"
)

Write-Host "=== Pakem Ecosystem Sync (mode: $mode, dry-run: $($DryRun.IsPresent)) ===" -ForegroundColor Cyan
Write-Host "Root: $Root`n"

$results = foreach ($repo in $repos) {
    $repoPath = Join-Path $Root $repo
    if (-not (Test-Path (Join-Path $repoPath ".git"))) {
        [PSCustomObject]@{ Repo = $repo; Branch = "-"; LocalTag = "-"; LatestTag = "-"; Status = "SKIP (belum di-clone)" }
        continue
    }

    $branch = (git -C $repoPath branch --show-current 2>$null).Trim()
    if ([string]::IsNullOrEmpty($branch)) { $branch = "(detached)" }

    $localTag = (git -C $repoPath describe --tags --abbrev=0 2>$null)
    if (-not $localTag) { $localTag = "-" } else { $localTag = $localTag.Trim() }

    git -C $repoPath fetch origin --tags --prune 2>$null | Out-Null
    if ($LASTEXITCODE -ne 0) {
        [PSCustomObject]@{ Repo = $repo; Branch = $branch; LocalTag = $localTag; LatestTag = "?"; Status = "ERR (fetch gagal)" }
        continue
    }

    $latestTag = (git -C $repoPath tag -l "v*" --sort=-v:refname 2>$null | Select-Object -First 1)
    if (-not $latestTag) { $latestTag = "-" } else { $latestTag = $latestTag.Trim() }

    $dirty = git -C $repoPath status --porcelain 2>$null
    if ($dirty) {
        [PSCustomObject]@{ Repo = $repo; Branch = $branch; LocalTag = $localTag; LatestTag = $latestTag; Status = "SKIP (ada perubahan lokal)" }
        continue
    }

    if ($DryRun) {
        if ($mode -eq "tag" -and $latestTag -ne "-" -and $localTag -ne $latestTag) {
            $status = "DRY: checkout $latestTag"
        } elseif ($mode -eq "branch" -and $branch -ne "(detached)") {
            $behind = [int](git -C $repoPath rev-list --count "HEAD..origin/$branch" 2>$null)
            $status = if ($behind -gt 0) { "DRY: pull ($behind commit baru)" } else { "OK (up-to-date)" }
        } else {
            $status = "OK (up-to-date)"
        }
        [PSCustomObject]@{ Repo = $repo; Branch = $branch; LocalTag = $localTag; LatestTag = $latestTag; Status = $status }
        continue
    }

    if ($mode -eq "tag") {
        if ($latestTag -eq "-") {
            $status = "SKIP (belum ada tag v*)"
        } elseif ($localTag -eq $latestTag) {
            $status = "OK (sudah di $latestTag)"
        } else {
            git -C $repoPath checkout --quiet "tags/$latestTag" 2>$null
            if ($LASTEXITCODE -eq 0) {
                $localTag = $latestTag
                $status = "OK (checkout $latestTag)"
            } else {
                $status = "ERR (checkout gagal)"
            }
        }
    } else {
        if ($branch -eq "(detached)") {
            $status = "SKIP (detached HEAD)"
        } else {
            git -C $repoPath pull --ff-only --quiet origin $branch 2>$null
            if ($LASTEXITCODE -eq 0) {
                $newTag = (git -C $repoPath describe --tags --abbrev=0 2>$null)
                if ($newTag) { $localTag = $newTag.Trim() }
                $status = "OK (pulled $branch)"
            } else {
                $status = "ERR (diverged / pull gagal)"
            }
        }
    }

    [PSCustomObject]@{ Repo = $repo; Branch = $branch; LocalTag = $localTag; LatestTag = $latestTag; Status = $status }
}

$results | Format-Table -AutoSize
