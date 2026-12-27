# Compare default branches to the last reviewed snapshots. Never run upstream code.
[CmdletBinding()]
param([string]$Repository)

$ErrorActionPreference = 'Stop'
$entries = @(Get-Content -LiteralPath (Join-Path $PSScriptRoot 'upstreams.json') -Raw | ConvertFrom-Json)
if ($Repository) {
    $entries = @($entries | Where-Object { $_.repo -eq $Repository })
}
if ($entries.Count -eq 0) { throw 'No matching upstream in tools/upstreams.json' }

$rows = @('| Upstream | Issues | Reviewed | HEAD | Result |', '| --- | --- | --- | --- | --- |')
$failures = 0
foreach ($entry in $entries) {
    $repo = $entry.repo
    $pin = $entry.commit
    if ($repo -cnotmatch '^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$' -or $pin -cnotmatch '^[a-f0-9]{40}$') {
        throw "Invalid upstream entry $repo"
    }
    $url = "https://github.com/$repo"
    $head = gh api "repos/$repo/commits/HEAD" --jq .sha
    if ($LASTEXITCODE -ne 0 -or $head -cnotmatch '^[a-f0-9]{40}$') {
        $failures++
        $status = 'Lookup failed'
        $short = '-'
    } else {
        $short = $head.Substring(0, 8)
        $status = if ($head -eq $pin) { 'Unchanged' } else { "[Review changes]($url/compare/$pin...$head)" }
    }
    $rows += "| [$repo]($url) | $($entry.issues) | [$($pin.Substring(0,8))]($url/commit/$pin) | $short | $status |"
}
$rows
if ($env:GITHUB_STEP_SUMMARY) {
    $rows | Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY -Encoding utf8
}
if ($failures) { throw "$failures upstream lookups failed" }
