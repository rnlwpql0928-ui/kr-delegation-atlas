[CmdletBinding()]
param(
    [string]$RepoRoot = "",
    [string]$SitegenBin = "",
    [string]$OutDir = "",
    [string]$ScreenshotDir = "",
    [string]$ReceiptOut = ""
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($RepoRoot)) {
    $RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
}
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-Path $RepoRoot "site"
}
if ([string]::IsNullOrWhiteSpace($SitegenBin)) {
    $cand = Join-Path $RepoRoot "tools\sitegen\target\release\sitegen.exe"
    if (Test-Path $cand) {
        $SitegenBin = $cand
    } else {
        $candDebug = Join-Path $RepoRoot "tools\sitegen\target\debug\sitegen.exe"
        if (Test-Path $candDebug) {
            $SitegenBin = $candDebug
        }
    }
}
if ([string]::IsNullOrWhiteSpace($SitegenBin) -or -not (Test-Path $SitegenBin)) {
    throw "sitegen binary not found. Pass -SitegenBin <path> or build via 'cargo build --release --manifest-path tools/sitegen/Cargo.toml'."
}

function Resolve-BoteyeBin {
    $cmd = Get-Command "boteye" -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $candidates = @(
        (Join-Path $env:USERPROFILE "bin\boteye.exe"),
        (Join-Path $env:USERPROFILE ".cargo\bin\boteye.exe")
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) { return $c }
    }
    throw "boteye CLI not found on PATH or standard user bin directories."
}

$boteyeBin = Resolve-BoteyeBin

$tmpBase = Join-Path ([System.IO.Path]::GetTempPath()) ("verify_learning_map_" + [System.Guid]::NewGuid().ToString("N").Substring(0, 12))
$gen1 = Join-Path $tmpBase "gen1"
$gen2 = Join-Path $tmpBase "gen2"
$portFile = Join-Path $tmpBase "server_port.txt"
$serverScript = Join-Path $tmpBase "serve.py"
$serverProc = $null
$serverStartTime = $null

try {
    New-Item -ItemType Directory -Path $tmpBase -Force | Out-Null

    # 1. Deterministic double generation + byte-exact site/ check
    $b1Out = & $SitegenBin build --root $RepoRoot --out $gen1
    if ($LASTEXITCODE -ne 0) { throw "sitegen build #1 failed (exit $LASTEXITCODE)" }
    $b2Out = & $SitegenBin build --root $RepoRoot --out $gen2
    if ($LASTEXITCODE -ne 0) { throw "sitegen build #2 failed (exit $LASTEXITCODE)" }

    $m1 = (& $SitegenBin manifest --dir $gen1) -join "`n"
    if ($LASTEXITCODE -ne 0) { throw "sitegen manifest #1 failed" }
    $m2 = (& $SitegenBin manifest --dir $gen2) -join "`n"
    if ($LASTEXITCODE -ne 0) { throw "sitegen manifest #2 failed" }

    if ($m1 -ne $m2) {
        throw "Deterministic double-generation MISMATCH between gen1 and gen2!"
    }
    if ($m1 -match "TREE_SHA256=([0-9a-f]{64})") {
        $treeSha = $Matches[1]
    } else {
        throw "Failed to parse TREE_SHA256 from manifest output"
    }

    $chkOut = & $SitegenBin check --root $RepoRoot --out $OutDir
    if ($LASTEXITCODE -ne 0) {
        throw "sitegen check failed against $OutDir (exit $LASTEXITCODE): $chkOut"
    }

    # 2. Cold-launch ephemeral local HTTP server on 127.0.0.1:0
    $pyServe = @'
import http.server, socketserver, sys
root_dir, port_file = sys.argv[1], sys.argv[2]
class QuietHandler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=root_dir, **kwargs)
    def log_message(self, format, *args):
        pass
class QuietServer(socketserver.ThreadingTCPServer):
    allow_reuse_address = True
    daemon_threads = True
with QuietServer(("127.0.0.1", 0), QuietHandler) as httpd:
    port = httpd.server_address[1]
    with open(port_file, "w", encoding="utf-8") as f:
        f.write(str(port))
    httpd.serve_forever()
'@
    [System.IO.File]::WriteAllText($serverScript, $pyServe, (New-Object System.Text.UTF8Encoding($false)))

    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = "python"
    $psi.Arguments = "`"$serverScript`" `"$OutDir`" `"$portFile`""
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $serverProc = [System.Diagnostics.Process]::Start($psi)
    $serverStartTime = $serverProc.StartTime

    $port = 0
    for ($i = 0; $i -lt 50; $i++) {
        if (Test-Path $portFile) {
            $raw = (Get-Content -Raw $portFile).Trim()
            if ($raw -match "^\d+$") {
                $port = [int]$raw
                break
            }
        }
        if ($serverProc.HasExited) {
            throw "Local HTTP server exited prematurely (exit $($serverProc.ExitCode))"
        }
        Start-Sleep -Milliseconds 150
    }
    if ($port -le 0) {
        throw "Timed out waiting for ephemeral HTTP server port"
    }
    $baseUrl = "http://127.0.0.1:$port"

    # 3. End-to-end headless Chromium user journey
    $browserPy = Join-Path $PSScriptRoot "verify_browser.py"
    $pyArgs = @($browserPy, "--base-url", $baseUrl, "--site-dir", $OutDir)
    if (-not [string]::IsNullOrWhiteSpace($ScreenshotDir)) {
        $pyArgs += @("--screenshot-dir", $ScreenshotDir)
    }
    $browserJsonRaw = & python @pyArgs
    if ($LASTEXITCODE -ne 0) {
        throw "Headless browser verification failed (exit $LASTEXITCODE): $browserJsonRaw"
    }
    $browserReceipt = ($browserJsonRaw -join "`n") | ConvertFrom-Json

    # 4. Local boteye RLVR checks (static dir + live Chrome BVR X-Ray)
    $boteyeCheckRaw = (& $boteyeBin check $OutDir --min-bvr 0.85 --max-script-ratio 0.85 --format json) -join "`n"
    if ($LASTEXITCODE -ne 0) {
        throw "boteye check FAILED (exit $LASTEXITCODE): $boteyeCheckRaw"
    }
    $boteyeCheck = $boteyeCheckRaw | ConvertFrom-Json

    $xrayTargets = @(
        @{ path = "/"; expect = @("kr-delegation-atlas", "불일치 후보", "사람 미확인") },
        @{ path = "/chains.html"; expect = @("상위 범위", "숫자 사슬 띠") },
        @{ path = "/candidates.html"; expect = @("사람 미확인", "불일치 후보") },
        @{ path = "/lean.html"; expect = @("v4.35.0", "음성 대조") },
        @{ path = "/domains/housing/index.html"; expect = @("공인중개사", "한정 있음") }
    )
    if (Test-Path (Join-Path $OutDir "domains\osh\index.html")) {
        $xrayTargets += @{ path = "/domains/osh/index.html"; expect = @("산업안전기사", "산업안전보건법") }
    }
    if (Test-Path (Join-Path $OutDir "domains\envfood\index.html")) {
        $xrayTargets += @{ path = "/domains/envfood/index.html"; expect = @("대기환경보전법", "식품위생법") }
    }
    $xrayResults = @()
    foreach ($t in $xrayTargets) {
        $url = $baseUrl + $t.path
        $bArgs = @("xray", $url, "--allow-local", "--render-chrome", "--min-bvr", "0.85", "--max-script-ratio", "0.85", "--format", "json")
        foreach ($ex in $t.expect) {
            $bArgs += @("--expect", $ex)
        }
        $xrObj = $null
        for ($attempt = 1; $attempt -le 2; $attempt++) {
            $xrRaw = (& $boteyeBin @bArgs) -join "`n"
            if ($LASTEXITCODE -ne 0) {
                throw "boteye xray FAILED on $($t.path) (exit $LASTEXITCODE): $xrRaw"
            }
            $xrObj = $xrRaw | ConvertFrom-Json
            if ($null -ne $xrObj.metrics.bvr) { break }
            Start-Sleep -Milliseconds 500
        }
        $xrayResults += @{
            path = $t.path
            verdict = $xrObj.verdict
            bvr = $xrObj.metrics.bvr
            script_ratio = $xrObj.metrics.script_ratio
            llms_txt = $xrObj.experimental.llms_txt_status
            gates = $xrObj.gates
        }
    }

    $receipt = [ordered]@{
        status = "PASS"
        double_gen_match = $true
        tree_sha256 = $treeSha
        build_stdout = ($b1Out -join " ")
        check_stdout = ($chkOut -join " ")
        ephemeral_port = $port
        browser = $browserReceipt
        boteye_check = $boteyeCheck
        boteye_xray = $xrayResults
    }
}
finally {
    if ($null -ne $serverProc) {
        $pidToStop = $serverProc.Id
        try {
            if (-not $serverProc.HasExited) {
                $live = Get-Process -Id $pidToStop -ErrorAction SilentlyContinue
                if ($null -ne $live -and $live.StartTime -eq $serverStartTime) {
                    Stop-Process -Id $pidToStop -Force -ErrorAction SilentlyContinue
                }
                $serverProc.WaitForExit(5000) | Out-Null
            }
        } catch {}
        $serverProc.Dispose()
        $orphan = Get-Process -Id $pidToStop -ErrorAction SilentlyContinue
        if ($null -ne $orphan -and $orphan.StartTime -eq $serverStartTime) {
            throw "Orphan HTTP server process remained alive: PID $pidToStop"
        }
    }
    if (Test-Path $tmpBase) {
        Add-Type -AssemblyName Microsoft.VisualBasic
        [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory(
            $tmpBase,
            [Microsoft.VisualBasic.FileIO.UIOption]::OnlyErrorDialogs,
            [Microsoft.VisualBasic.FileIO.RecycleOption]::SendToRecycleBin
        )
    }
}

$receiptJson = $receipt | ConvertTo-Json -Depth 12
if (-not [string]::IsNullOrWhiteSpace($ReceiptOut)) {
    $parent = Split-Path -Parent $ReceiptOut
    if (-not [string]::IsNullOrWhiteSpace($parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    [System.IO.File]::WriteAllText($ReceiptOut, $receiptJson + "`n", (New-Object System.Text.UTF8Encoding($false)))
}
Write-Output $receiptJson
