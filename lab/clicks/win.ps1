param([string]$Side)
$ErrorActionPreference = "Stop"
$t = $env:RUNNER_TEMP
Get-ChildItem $env:AGENT_DOWNLOADS -Recurse -File | ForEach-Object { "$($_.FullName) $($_.Length)" }
$bins = (Get-ChildItem $env:AGENT_DOWNLOADS -Recurse -Filter ardia_app_host.dll.zst | Select-Object -First 1).Directory.FullName
$jobs = @(
  Start-ThreadJob { if (-not (Get-Command zstd -ErrorAction SilentlyContinue)) { choco install -y zstandard --no-progress --limit-output } }
  Start-ThreadJob { python -m pip install -q psutil websocket-client }
)
if ($Side -eq "before") { & scripts/windows/fetch-engine.ps1 -Cpu x64 -Out "$t/engine" }
else {
  $archive = Get-ChildItem $env:AGENT_DOWNLOADS -Recurse -File | Where-Object { $_.FullName -match 'engine-dev-win-x64' -and $_.Name -match '\.(zip|tar\.xz)$' -and $_.Name -notmatch 'symbols|source' } | Select-Object -First 1
  New-Item -ItemType Directory "$t/unpacked", "$t/engine" -Force | Out-Null
  & "$env:SystemRoot\System32\tar.exe" -xf $archive.FullName -C "$t/unpacked"; if ($LASTEXITCODE) { throw "unpack" }
  $launcher = Get-ChildItem "$t/unpacked" -Recurse -Filter chrome.exe | Select-Object -First 1
  Get-ChildItem $launcher.Directory.FullName -Force | Move-Item -Destination "$t/engine"
}
$jobs | Receive-Job -Wait
$env:PATH += ";C:\ProgramData\chocolatey\bin"
zstd -dq "$bins/ardia_app_host.dll.zst"; if ($LASTEXITCODE) { throw "zstd" }
& scripts/windows/assemble-gpui.ps1 -Engine "$t/engine" -AppDll "$bins/ardia_app_host.dll" -LauncherName Ardia.exe -TestBuild -Out "$t/app"
"IO engine chrome.dll $((Get-FileHash "$t/engine/chrome.dll" -Algorithm SHA256).Hash)"
New-Item -ItemType Directory "$t/run", proof -Force | Out-Null
python lab/clicks/win_clicks.py "$t/app" "$t/run" $Side
$code = $LASTEXITCODE
Copy-Item "$t/run/ardia.log" proof -ErrorAction SilentlyContinue
exit $code
