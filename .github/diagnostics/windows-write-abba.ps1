$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$benchmark = 'reference_fixture_capture_and_workbench_p95_stay_within_local_budgets'
$output = Join-Path $env:RUNNER_TEMP 'windows-write-abba'
New-Item -Type Directory -Force $output | Out-Null

function Check-Native($exitCode, $description) {
    if ($exitCode -ne 0) { throw "$description exited $exitCode" }
}

$environment = [ordered]@{
    baseline = $env:BASELINE_SHA
    candidate = $env:CANDIDATE_SHA
    runnerOS = $env:RUNNER_OS
    runnerArch = $env:RUNNER_ARCH
    imageOS = $env:ImageOS
    imageVersion = $env:ImageVersion
    cpuCount = [Environment]::ProcessorCount
    temp = [IO.Path]::GetTempPath()
    powerShell = $PSVersionTable.PSVersion.ToString()
    node = (& node --version)
    rust = (& rustc +stable --version)
    cargo = (& cargo +stable --version)
}
$environment | ConvertTo-Json | Tee-Object -FilePath (Join-Path $output 'environment.json')

$revisions = [ordered]@{ baseline = $env:BASELINE_SHA; candidate = $env:CANDIDATE_SHA }
$injector = Join-Path $PSScriptRoot 'inject-windows-write-stages.mjs'
Get-FileHash -LiteralPath $injector -Algorithm SHA256 |
    Select-Object Algorithm, Hash | ConvertTo-Json |
    Set-Content (Join-Path $output 'injector.json')
$binaries = @{}
$binaryHashes = @{}
foreach ($label in $revisions.Keys) {
    $source = Join-Path $env:GITHUB_WORKSPACE $label
    Push-Location $source
    try {
        $actualSha = (& git rev-parse HEAD).Trim()
        Check-Native $LASTEXITCODE "$label git rev-parse"
        if ($actualSha -cne $revisions[$label]) { throw "Unexpected $label SHA: $actualSha" }
        & node $injector $source
        Check-Native $LASTEXITCODE "$label stage diagnostic injection"
        $env:CARGO_TARGET_DIR = Join-Path $env:RUNNER_TEMP "windows-write-target-$label"
        Write-Host "Building $label $actualSha with target $env:CARGO_TARGET_DIR and local dist $source/dist"
        & npm ci
        Check-Native $LASTEXITCODE "$label npm ci"
        & npm run build:desktop
        Check-Native $LASTEXITCODE "$label desktop assets"
        $cargoOutput = Join-Path $output "$label-cargo.jsonl"
        & cargo +stable test --locked --manifest-path src-tauri/Cargo.toml --test application_commands --no-run --message-format=json > $cargoOutput
        Check-Native $LASTEXITCODE "$label cargo test --no-run"
        $testExecutables = @(Get-Content $cargoOutput | ForEach-Object {
            $entry = $_ | ConvertFrom-Json
            if ($entry.reason -eq 'compiler-artifact' -and
                $entry.target.name -eq 'application_commands' -and
                $entry.profile.test -and $entry.executable) {
                $entry.executable
            }
        } | Select-Object -Unique)
        if ($testExecutables.Count -ne 1 -or !(Test-Path -LiteralPath $testExecutables[0] -PathType Leaf)) {
            throw "Expected one application_commands test executable for $label"
        }
        $binaries[$label] = $testExecutables[0]
        $binaryHashes[$label] = (Get-FileHash -LiteralPath $testExecutables[0] -Algorithm SHA256).Hash
    } finally {
        Pop-Location
    }
}

# Both binaries are built before timing. Every invocation uses the normal
# Harness::new() and a fresh fixture on the same OS TEMP volume.
$order = @('baseline', 'candidate', 'candidate', 'baseline')
$results = @()
foreach ($label in $order) {
    $index = $results.Count + 1
    $log = Join-Path $output "$index-$label.log"
    Write-Host "ABBA sample ${index}: $label $($revisions[$label])"
    $binary = $binaries[$label]
    New-Item -Type File $log | Out-Null
    & $binary $benchmark --exact --nocapture --test-threads=1 2>&1 |
        ForEach-Object { $_.ToString() } | Tee-Object -FilePath $log
    $runExit = $LASTEXITCODE
    $content = [string](Get-Content -Raw $log)
    $metrics = [regex]::Matches($content, 'p95=\{capture:(?<capture>\d+\.\d+)ms,task:(?<task>\d+\.\d+)ms,workbench:(?<workbench>\d+\.\d+)ms\}')
    $stageLines = [regex]::Matches($content, 'write_stage_dominant op=(?<op>capture|task) phase=(?<phase>open|begin|mutation|commit|close|outer|none) samples=100')
    $captureTail = [regex]::Matches($content, 'write_stage_tail op=capture rank=').Count
    $taskTail = [regex]::Matches($content, 'write_stage_tail op=task rank=').Count
    $stageMap = @{}
    foreach ($stage in $stageLines) { $stageMap[$stage.Groups['op'].Value] = $stage.Groups['phase'].Value }
    $oneTest = [regex]::IsMatch($content, 'running 1 test\b')
    $complete = $oneTest -and $content.Contains($benchmark) -and $metrics.Count -eq 1 -and
        $stageLines.Count -eq 2 -and $stageMap.Count -eq 2 -and
        $captureTail -eq 10 -and $taskTail -eq 10
    $receipt = [ordered]@{
        index = $index
        revision = $label
        sha = $revisions[$label]
        executableSha256 = $binaryHashes[$label]
        exitCode = $runExit
        complete = $complete
        captureTailDominantPhase = $stageMap['capture']
        taskTailDominantPhase = $stageMap['task']
    }
    if ($complete) {
        foreach ($field in @('capture', 'task', 'workbench')) {
            $receipt["${field}P95ms"] = [double]::Parse(
                $metrics[0].Groups[$field].Value, [Globalization.CultureInfo]::InvariantCulture)
        }
    }
    $results += [pscustomobject]$receipt
    $results | ConvertTo-Json -AsArray | Set-Content (Join-Path $output 'results.json')
}

$summary = @(
    '## Windows write latency ABBA (diagnostic)'
    ''
    ('Same runner and TEMP volume: `{0}`' -f $environment.temp)
    ''
    '| Run | SHA | Capture p95 ms | Task p95 ms | Workbench p95 ms | Exit | Complete |'
    '| --- | --- | ---: | ---: | ---: | ---: | --- |'
)
foreach ($run in $results) {
    $summary += "| $($run.index) $($run.revision) | $($run.sha) | $($run.captureP95ms) | $($run.taskP95ms) | $($run.workbenchP95ms) | $($run.exitCode) | $($run.complete) |"
}
$summary += ''
$summary += '## Stop rule'
foreach ($operation in @('capture', 'task')) {
    $field = "${operation}TailDominantPhase"
    $phases = @($results | ForEach-Object { $_.$field } | Select-Object -Unique)
    if ($results.Count -eq 4 -and @($results | Where-Object { !$_.complete }).Count -eq 0 -and
        $phases.Count -eq 1 -and $phases[0] -notin @('none', 'outer', '')) {
        $summary += "$operation has consistent dominant phase $($phases[0]); review the same-request raw tail before proposing any fix."
    } else {
        $summary += "$operation is inconclusive (no consistent attributable phase across all four receipts). Stop blind CI reruns; leave release and durability gates unchanged."
    }
}
$summary | Tee-Object -FilePath (Join-Path $output 'summary.md')
$summary | Add-Content $env:GITHUB_STEP_SUMMARY

if ($results.Count -ne 4 -or @($results | Where-Object { !$_.complete -or $_.exitCode -ne 0 }).Count -gt 0) {
    throw 'One or more unchanged benchmark samples failed or were incomplete; review the ABBA artifact.'
}
