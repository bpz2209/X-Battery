#requires -Version 5.1
# 将 ESC66 分支 rebase 到最新 youmikk/X-Battery main 并推送 fork。
# 有冲突时 Git 会停下并保留冲突现场，不会 force-push 半成品。
[CmdletBinding()]
param([string]$Remote = 'origin', [string]$Upstream = 'upstream', [string]$Branch = 'main')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    if ((git status --porcelain).Length -gt 0) { throw '工作区不干净：请先提交或 stash，再同步上游。' }
    git fetch $Upstream $Branch
    if ($LASTEXITCODE -ne 0) { throw "git fetch $Upstream 失败" }
    $base = git merge-base $Upstream/$Branch HEAD
    $up = git rev-parse "$Upstream/$Branch"
    if ($base -eq $up) { Write-Host '已包含最新上游 main，无需同步。'; exit 0 }
    git rebase "$Upstream/$Branch"
    if ($LASTEXITCODE -ne 0) {
        Write-Host '上游改动与 ESC66 本地改动冲突。请解决冲突后执行：git rebase --continue；然后 git push --force-with-lease origin main。'
        exit 1
    }
    git push --force-with-lease $Remote "HEAD:$Branch"
    if ($LASTEXITCODE -ne 0) { throw '推送失败：请检查 GitHub 凭据或分支保护。' }
    Write-Host "已同步上游并推送 $Remote/$Branch"
} finally { Pop-Location }
