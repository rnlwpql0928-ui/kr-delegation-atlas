# Git for Windows hook: runs unified Lean build on oldlap via pcompute when installed,
# or falls back cleanly to local lake build for external contributors.
$ErrorActionPreference = 'Stop'

$root = & git rev-parse --show-toplevel
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Set-Location -LiteralPath $root

& git diff --cached --quiet -- lean/lean-toolchain lean/lakefile.toml lean/common
switch ($LASTEXITCODE) {
    0 { exit 0 }
    1 { }
    default { exit $LASTEXITCODE }
}

$tree = & git write-tree
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$nonce = [Guid]::NewGuid().ToString('N')
$scratch = Join-Path ([IO.Path]::GetTempPath()) "law-atlas-pro-lean-$nonce"
$snapshot = Join-Path $scratch 'snapshot'
$archive = Join-Path $scratch 'index.tar'
New-Item -ItemType Directory -Path $snapshot | Out-Null
try {
    & git archive --format=tar --output=$archive $tree -- lean/lean-toolchain lean/lakefile.toml lean/common lean/taxcus lean/bldfire lean/housing lean/local lean/osh lean/envfood
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    & (Join-Path $env:SystemRoot 'System32/tar.exe') -xf $archive -C $snapshot
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $build = @'
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$pin = (Get-Content -LiteralPath 'lean/lean-toolchain' -Raw).Trim()
if ($pin -notmatch '^leanprover/lean4:(v[0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.-]+)?)$') {
    throw "지원하는 Lean 도구 체인 형식이 아닙니다. $pin"
}
$lake = Join-Path ([Environment]::GetFolderPath('UserProfile')) ('.elan/toolchains/leanprover--lean4---' + $Matches[1] + '/bin/lake.exe')
if (-not (Test-Path -LiteralPath $lake -PathType Leaf)) {
    $cmdLake = Get-Command lake -CommandType Application -ErrorAction SilentlyContinue
    if ($null -ne $cmdLake) {
        $lake = $cmdLake.Source
    } else {
        $elanLake = Join-Path ([Environment]::GetFolderPath('UserProfile')) '.elan/bin/lake.exe'
        if (Test-Path -LiteralPath $elanLake -PathType Leaf) {
            $lake = $elanLake
        } else {
            throw "Lean 도구 체인(lake)을 찾지 못했습니다. $pin"
        }
    }
}
$env:LEAN_NUM_THREADS = '2'
& $lake --version
Write-Output 'LEAN_UNIFIED_BUILD_START'
$warnCount = 0
Push-Location -LiteralPath 'lean'
try {
    $ErrorActionPreference = 'Continue'
    & $lake --no-cache --no-ansi --rehash build 2>&1 | ForEach-Object {
        $s = $_.ToString()
        if ($s -match '(?i)\bwarning:') { $warnCount++ }
        Write-Output $s
    }
    $code = $LASTEXITCODE
} finally {
    $ErrorActionPreference = 'Stop'
    Pop-Location
}
if ($code -eq 0 -and $warnCount -gt 0) {
    Write-Output "LEAN_BUILD_WARNINGS count=$warnCount"
    $code = 1
}
$libs = @('LawKr', 'TaxCus', 'BldFire', 'Housing', 'LawProLocal', 'Osh', 'EnvFood')
$missing = @()
if ($code -eq 0) {
    foreach ($lib in $libs) {
        $artifact = "lean/.lake/build/lib/lean/$lib.olean"
        if (-not (Test-Path -LiteralPath $artifact -PathType Leaf)) { $missing += $lib }
    }
    if ($missing.Count -gt 0) {
        Write-Output ("LEAN_MISSING_OLEANS " + ($missing -join ','))
        $code = 1
    }
}
Write-Output "LEAN_UNIFIED_BUILD_END exit=$code warnings=$warnCount libs=$($libs.Count)"
if (Test-Path -LiteralPath 'lean/.lake/build') {
    Remove-Item -LiteralPath 'lean/.lake/build' -Recurse -Force -ErrorAction SilentlyContinue
}
if ($code -ne 0) { exit $code }
exit 0
'@
    [IO.File]::WriteAllText((Join-Path $snapshot 'run-lean-build.ps1'), $build, [Text.UTF8Encoding]::new($true))

    $compute = Get-Command pcompute.exe -CommandType Application -ErrorAction SilentlyContinue
    if ($null -eq $compute) {
        Write-Host "Lean 통합 전체 빌드 (로컬 lake 폴백) · staged tree $tree"
        Push-Location -LiteralPath $snapshot
        try {
            $ErrorActionPreference = 'Continue'
            & powershell.exe -NoLogo -NoProfile -NonInteractive -File (Join-Path $snapshot 'run-lean-build.ps1')
            $buildExit = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = 'Stop'
            Pop-Location
        }
    } else {
        Write-Host "Lean 통합 전체 빌드 (oldlap pcompute) · staged tree $tree"
        $remoteCommand = '& .\run-lean-build.ps1; exit $LASTEXITCODE'
        $waiting = $false
        $deadline = [DateTime]::UtcNow.AddMinutes(25)
        while ($true) {
            do {
                $doctor = & $compute.Source doctor --node oldlap | Out-String
                if ($LASTEXITCODE -ne 0) { throw '구노트북의 연산 상태를 확인하지 못했습니다.' }
                $slots = [regex]::Match($doctor, 'active=(\d+)/(\d+)')
                if (-not $slots.Success) { throw '구노트북의 작업 자리 수를 읽지 못했습니다.' }
                if ([int]$slots.Groups[1].Value -lt [int]$slots.Groups[2].Value) { break }
                if (-not $waiting) {
                    Write-Host '구노트북에서 Lean 통합 빌드를 실행할 자리를 기다립니다.'
                    $waiting = $true
                }
                Start-Sleep -Seconds 10
            } while ([DateTime]::UtcNow -lt $deadline)
            if ([int]$slots.Groups[1].Value -ge [int]$slots.Groups[2].Value) {
                throw '구노트북 작업 자리가 비지 않아 Lean 통합 빌드를 실행하지 못했습니다.'
            }
            $dispatched = $false
            $gateRejected = $false
            $ErrorActionPreference = 'Continue'
            try {
                & $compute.Source run --node oldlap --ws "lawpro_lean_$nonce" --sync $snapshot --shell powershell --threads 4 --timeout 3600 --cmd $remoteCommand 2>&1 |
                    ForEach-Object {
                        $line = $_.ToString()
                        if ($line -match '\[pcompute\] dispatched job=') { $dispatched = $true }
                        if ($line -match 'F-GATE-CONCURRENCY') { $gateRejected = $true }
                        Write-Host $line
                    }
                $buildExit = $LASTEXITCODE
            } finally {
                $ErrorActionPreference = 'Stop'
            }
            # Retry only a reported admission rejection before any job was created.
            if ($buildExit -eq 0 -or $dispatched -or -not $gateRejected -or [DateTime]::UtcNow -ge $deadline) { break }
            Start-Sleep -Seconds 10
        }
    }
    if ($buildExit -ne 0) { exit $buildExit }
    $currentTree = & git write-tree
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    if ($currentTree -cne $tree) { throw '빌드 이후 스테이징 내용이 달라졌습니다. 커밋을 다시 실행하세요.' }
    exit 0
} finally {
    try {
        $owned = Get-Item -LiteralPath $scratch
        if ($owned.FullName -ne [IO.Path]::GetFullPath($scratch) -or ($owned.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "만든 임시 폴더와 정리 경로가 다릅니다. $scratch"
        }
        Add-Type -AssemblyName Microsoft.VisualBasic
        [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory(
            $owned.FullName, [Microsoft.VisualBasic.FileIO.UIOption]::OnlyErrorDialogs,
            [Microsoft.VisualBasic.FileIO.RecycleOption]::SendToRecycleBin)
    } catch {
        Write-Warning "Lean 임시 사본을 휴지통으로 옮기지 못했습니다. $scratch"
    }
}
