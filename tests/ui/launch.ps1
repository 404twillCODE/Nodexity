param([string]$exe, [string]$name, [int]$single, [int]$times = 5, [int]$seconds = 12)
$s = $PSScriptRoot
for ($i = 1; $i -le $times; $i++) {
  $root = "$s\$name$i"
  New-Item -ItemType Directory -Force "$root\data" | Out-Null
  [IO.File]::WriteAllText("$root\data\servers.json", '{"_setupComplete":true,"_appSettings":{"autoBackup":false,"showBootSequence":false}}')
  $env:NODEXITY_DATA_DIR = "$root\data"
  $env:NODEXITY_TEST_WINDOW = "1600,-940,1280,800"
  $env:WEBVIEW2_USER_DATA_FOLDER = "$root\wv"
  $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--mute-audio"
  if ($single) { $env:NODEXITY_TEST_SINGLE_INSTANCE = "1" } else { $env:NODEXITY_TEST_SINGLE_INSTANCE = $null }
  $p = Start-Process $exe -PassThru
  Start-Sleep -Seconds $seconds
  $views = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($p.Id)" | Where-Object Name -eq 'msedgewebview2.exe').Count
  "$name run $i alive=$(-not $p.HasExited) webviews=$views"
  if (-not $p.HasExited) { $p.CloseMainWindow() | Out-Null; if (-not $p.WaitForExit(5000)) { Stop-Process -Id $p.Id -Force -Confirm:$false; "  had to kill" } }
  Start-Sleep -Seconds 2
}
