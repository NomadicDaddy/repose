# Self-test of the gate's step cache (quality-gate-cache clause 6), run by qc.ps1 on every gate.
# Works in a fresh folder under the temp directory and removes only that folder. Prints one
# PASS/FAIL line per check and exits 1 when any check fails.
$ErrorActionPreference = 'Stop'
$GateRoot = Join-Path ([System.IO.Path]::GetTempPath()) "repose-gate-cache-$([guid]::NewGuid().ToString('N'))"
[System.IO.Directory]::CreateDirectory($GateRoot) | Out-Null
. (Join-Path $PSScriptRoot 'gate-cache.ps1')
$failures = 0
function Check([string] $what, [bool] $ok) {
    if ($ok) { Write-Host "PASS $what" } else { Write-Host "FAIL $what"; $script:failures++ }
}
# Runs a step whose body counts its runs and exits with $code; returns whether the step passed.
$script:runs = 0
function Run([int] $code, [string[]] $facts = @('tool 1'), [string] $artifact = '', [switch] $NoCache) {
    Invoke-GateStep -Name 'demo step' -Paths @('src', 'Cargo.lock') -Facts $facts -Artifact $artifact -NoCache:$NoCache -Body {
        $script:runs++
        $global:LASTEXITCODE = $code
    } 6>$null
}
try {
    New-Item -ItemType Directory -Path (Join-Path $GateRoot 'src') | Out-Null
    Set-Content -LiteralPath (Join-Path $GateRoot 'src\a.rs') -Value 'fn a() {}'
    Set-Content -LiteralPath (Join-Path $GateRoot 'Cargo.lock') -Value 'lock 1'

    $ok = Run 0; Check 'a first pass runs the step' ($ok -and $runs -eq 1)
    $ok = Run 0; Check 'the same inputs are a hit: the step does not run again' ($ok -and $runs -eq 1)
    $ok = Run 0 -NoCache; Check '-NoCache runs the step anyway' ($ok -and $runs -eq 2)

    Set-Content -LiteralPath (Join-Path $GateRoot 'src\a.rs') -Value 'fn a() { 1; }'
    $ok = Run 0; Check 'a changed source file is a miss' ($ok -and $runs -eq 3)
    Set-Content -LiteralPath (Join-Path $GateRoot 'src\b.rs') -Value 'fn b() {}'
    $ok = Run 0; Check 'an added source file is a miss' ($ok -and $runs -eq 4)
    Remove-Item -LiteralPath (Join-Path $GateRoot 'src\b.rs')
    $ok = Run 0; Check 'a removed source file is a miss' ($ok -and $runs -eq 5)
    $ok = Run 0 @('tool 2'); Check 'a changed tool version or setting is a miss' ($ok -and $runs -eq 6)
    Set-Content -LiteralPath (Join-Path $GateRoot 'Cargo.lock') -Value 'lock 2'
    $ok = Run 0 @('tool 2'); Check 'a changed lockfile or script input is a miss' ($ok -and $runs -eq 7)
    # The release build's key carries the commit build.rs stamps: same bytes, new commit, a miss.
    $ok = Run 0 @('tool 2', 'build stamp HEAD aaa dirty False'); Check 'a build with a stamp records it' ($ok -and $runs -eq 8)
    $ok = Run 0 @('tool 2', 'build stamp HEAD bbb dirty False'); Check 'the same bytes at a new commit are a miss' ($ok -and $runs -eq 9)
    $ok = Run 0 @('tool 2', 'build stamp HEAD bbb dirty True'); Check 'the same commit with tracked edits is a miss' ($ok -and $runs -eq 10)
    $ok = Run 0 @('tool 2'); Check 'back to the unstamped facts runs again' ($ok -and $runs -eq 11)

    # New inputs, so the step runs (the old pass does not cover them) and fails.
    Set-Content -LiteralPath (Join-Path $GateRoot 'src\a.rs') -Value 'fn a() { broken'
    $ok = Run 1 @('tool 2'); Check 'a failing step reports failure' (-not $ok -and $runs -eq 12)
    Check 'a failure leaves no record' (-not (Test-Path -LiteralPath (Get-GateCacheFile 'demo step')))
    $ok = Run 1 @('tool 2'); Check 'a failed step reruns on the next gate' (-not $ok -and $runs -eq 13)
    $ok = Run 0 @('tool 2'); Check 'once it passes it is recorded' ($ok -and $runs -eq 14)
    $ok = Run 0 @('tool 2'); Check '...and then hits' ($ok -and $runs -eq 14)

    Set-Content -LiteralPath (Get-GateCacheFile 'demo step') -Value '{ not json'
    $ok = Run 0 @('tool 2'); Check 'an unparseable record is a miss' ($ok -and $runs -eq 15)
    $record = Get-Content -LiteralPath (Get-GateCacheFile 'demo step') -Raw | ConvertFrom-Json
    $record.result = 'fail'
    $record | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Get-GateCacheFile 'demo step')
    $ok = Run 0 @('tool 2'); Check 'a record that does not say pass is a miss' ($ok -and $runs -eq 16)

    Set-Content -LiteralPath (Join-Path $GateRoot 'out.exe') -Value 'binary 1'
    $ok = Run 0 @('tool 2') 'out.exe'; Check 'a step with an artifact records it' ($ok -and $runs -eq 17)
    $ok = Run 0 @('tool 2') 'out.exe'; Check 'the same artifact is a hit' ($ok -and $runs -eq 17)
    Set-Content -LiteralPath (Join-Path $GateRoot 'out.exe') -Value 'binary 2'
    $ok = Run 0 @('tool 2') 'out.exe'; Check 'a changed artifact is a miss' ($ok -and $runs -eq 18)
    Remove-Item -LiteralPath (Join-Path $GateRoot 'out.exe')
    $ok = Run 0 @('tool 2') 'out.exe'; Check 'a missing artifact is a miss, and a pass that produced none fails' (-not $ok -and $runs -eq 19)
    Check '...and leaves no record' (-not (Test-Path -LiteralPath (Get-GateCacheFile 'demo step')))

    # A body whose command cannot start (cargo off PATH, say) raises an error and sets no exit
    # code. The step must still fail, record nothing and run again on the next gate
    # (audit-qc-pipeline-1794018419). It runs in a child pwsh as qc.ps1 runs its steps: with
    # ErrorActionPreference Continue and outside any try, which would catch the error itself.
    $probe = Join-Path $GateRoot 'unstarted-probe.ps1'
    Set-Content -LiteralPath $probe -Value @'
param([string] $GateRoot, [string] $Library)
$ErrorActionPreference = 'Continue'
. $Library
$script:runs = 0
foreach ($gate in 1, 2) {
    $ok = Invoke-GateStep -Name 'unstarted step' -Paths @('src') -Facts @('tool 1') -Body {
        $script:runs++
        repose-gate-cache-test-no-such-command
    } 6>$null 2>$null
    "UNSTARTED $gate ok=$ok runs=$($script:runs) record=$(Test-Path -LiteralPath (Get-GateCacheFile 'unstarted step'))"
}
'@
    $seen = @(pwsh -NoProfile -File $probe $GateRoot (Join-Path $PSScriptRoot 'gate-cache.ps1') 2>$null | Where-Object { "$_" -like 'UNSTARTED *' })
    Check 'a body whose command cannot start fails the step and leaves no record' ($seen[0] -ceq 'UNSTARTED 1 ok=False runs=1 record=False')
    Check '...and runs again on the next gate' ($seen[1] -ceq 'UNSTARTED 2 ok=False runs=2 record=False')

    # The input list alone decides a hit: a file named by itself in the list misses when it
    # changes, and a file the list leaves out does not. The cache never looks at what the
    # step's body reads, which is how a body could read a file its key misses.
    $script:sibling = 0
    function RunSibling([string[]] $paths) {
        Invoke-GateStep -Name 'sibling step' -Paths $paths -Facts @('tool 1') -Body {
            $script:sibling++
            $global:LASTEXITCODE = 0
        } 6>$null
    }
    Set-Content -LiteralPath (Join-Path $GateRoot 'LICENSE') -Value 'licence 1'
    $ok = RunSibling @('src', 'LICENSE'); Check 'a step keyed on a named file runs first' ($ok -and $sibling -eq 1)
    Set-Content -LiteralPath (Join-Path $GateRoot 'LICENSE') -Value 'licence 2'
    $ok = RunSibling @('src', 'LICENSE'); Check 'a changed file the list names by itself is a miss' ($ok -and $sibling -eq 2)
    $ok = RunSibling @('src'); Check 'dropping a file from the list is a new key' ($ok -and $sibling -eq 3)
    Set-Content -LiteralPath (Join-Path $GateRoot 'LICENSE') -Value 'licence 3'
    $ok = RunSibling @('src'); Check 'a sibling the list leaves out does not change the key' ($ok -and $sibling -eq 3)

    # So qc.ps1's notices list must cover every path the generator reads under the repository
    # root, by name or by a folder above it (audit-qc-pipeline-1794018419). The read paths are
    # the literal part of each `Join-Path $root '...'` in the generator, and each helper it
    # dot-sources from its own folder (`. (Join-Path $PSScriptRoot '...')`, as scripts/<name>), since
    # a change to that helper changes the generator. A read written another way (a bare relative
    # path, which works after its `Set-Location $root`) escapes this check.
    $generator = Join-Path $PSScriptRoot 'third-party-notices.ps1'
    $rootReads = @(Select-String -LiteralPath $generator -Pattern 'Join-Path \$root [''"]([^''"$]+)' -AllMatches |
        ForEach-Object { $_.Matches } | ForEach-Object { $_.Groups[1].Value.TrimEnd('/') })
    $helpers = @(Select-String -LiteralPath $generator -Pattern '^\s*\.\s+\(Join-Path \$PSScriptRoot [''"]([^''"$]+)[''"]\)' -AllMatches |
        ForEach-Object { $_.Matches } | ForEach-Object { "scripts/$($_.Groups[1].Value)" })
    Check 'the generator dot-sources font-copyright.ps1, found as a helper' ($helpers -contains 'scripts/font-copyright.ps1')
    $reads = @(($rootReads + $helpers) | Sort-Object -Unique)
    $listLine = Select-String -LiteralPath (Join-Path $PSScriptRoot 'qc.ps1') -Pattern '^\$noticeInputs = @\(([^)]*)\)' | Select-Object -First 1
    $listed = @($listLine.Matches[0].Groups[1].Value -split ',' | ForEach-Object { $_.Trim().Trim("'") })
    Check 'the generator read paths are found, LICENSE among them' ($reads.Count -ge 4 -and $reads -contains 'LICENSE')
    $uncovered = @($reads | Where-Object { $r = $_; -not ($listed | Where-Object { $r -eq $_ -or $r.StartsWith("$_/") }) })
    $missing = if ($uncovered) { " (missing: $($uncovered -join ', '))" } else { '' }
    Check "qc.ps1's notices list covers every path the generator reads$missing" ($uncovered.Count -eq 0)

    # The three steps that compile the executable must key on assets/icon, by name or by a folder
    # above it, since build.rs embeds the icon and folds the folder into the build id
    # (audit-qc-pipeline-1795320110).
    $qc = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'qc.ps1')
    $compileLine = $qc | Where-Object { $_ -match '^\$compileInputs = ' } | Select-Object -First 1
    $coversIcon = $compileLine -match "'assets/icon'" -or $compileLine -match "'assets'"
    Check 'qc.ps1 defines compile inputs that cover assets/icon' ([bool] $coversIcon)
    foreach ($step in @('cargo clippy', 'cargo test', 'cargo build --release')) {
        $line = $qc | Where-Object { $_ -like "CachedStep '$step' *" } | Select-Object -First 1
        Check "qc.ps1's $step step keys on the compile inputs" ($line -like "CachedStep '$step' `$compileInputs *")
    }
    # Git's bash needs its own folder on PATH, or a plain Windows shell's gate fails the leak guard
    # self-test with "dirname: command not found" (Phillip, 2026-11-26).
    $prepends = @($qc | Where-Object { $_ -match '^\s*\$env:PATH = "\$\(Split-Path -Parent \$gitBash\);\$callerPath"' })
    Check "qc.ps1's leak guard step puts Git's bash folder first on PATH" ($prepends.Count -eq 1)
} finally {
    Remove-Item -LiteralPath $GateRoot -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Host "gate cache self-test: $failures failure(s)"
exit [int] ($failures -gt 0)
