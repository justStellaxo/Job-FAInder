# Runs one build command with idle priority and two jobs, for example:
#   powershell -ExecutionPolicy Bypass -File packaging\windows\quiet.ps1 -Command "cargo test --locked"
# -Dir builds a worktree with the target folder of this checkout. Only one build runs at a time,
# and it waits for free memory first.
param(
    [Parameter(Mandatory)][string]$Command,
    [string]$Dir = (Get-Location).Path,
    [string]$Log = (Join-Path $env:TEMP 'jobfinder-build.log'),
    [string]$Target,
    [double]$NeedGB = 3,
    [int]$WaitMin = 10
)
# Windows PowerShell 5.1 does not know the script folder in a default value yet.
if (-not $Target) { $Target = Join-Path $PSScriptRoot '..\..\target' }
(Get-Process -Id $PID).PriorityClass = 'Idle'
$env:CARGO_BUILD_JOBS = '2'
$env:RUST_TEST_THREADS = '2'
$env:CARGO_TERM_COLOR = 'never'
$env:CARGO_TARGET_DIR = [IO.Path]::GetFullPath($Target)
function FreeGB { (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1MB }
$lock = New-Object System.Threading.Mutex($false, 'Global\jobfinder-build')
try { $null = $lock.WaitOne() } catch [System.Threading.AbandonedMutexException] { }
try {
    $end = (Get-Date).AddMinutes($WaitMin)
    while ((FreeGB) -lt $NeedGB -and (Get-Date) -lt $end) { Start-Sleep -Seconds 10 }
    if ((FreeGB) -lt $NeedGB) { $env:CARGO_BUILD_JOBS = '1'; $env:RUST_TEST_THREADS = '1' }
    $begin = Get-Date
    Set-Location $Dir
    cmd /c "$Command > `"$Log`" 2>&1"
    $code = $LASTEXITCODE
    "exit $code after {0:N0} s, log: $Log" -f ((Get-Date) - $begin).TotalSeconds
} finally { $lock.ReleaseMutex() }
exit $code
