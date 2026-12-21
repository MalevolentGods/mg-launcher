$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$name = "MG-Fixtures-$pair"
$action = New-ScheduledTaskAction -Execute 'cmd.exe' -WorkingDirectory (Get-Location).Path -Argument "/d /c tests\fixtures\overnight.cmd $pair"
$user = [System.Security.Principal.WindowsIdentity]::GetCurrent().Name
$principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
Register-ScheduledTask -TaskName $name -Action $action -Principal $principal | Out-Null
try {
    Start-ScheduledTask -TaskName $name
    Start-Sleep 3
    while ((Get-ScheduledTask -TaskName $name).State -eq 'Running') { Start-Sleep 3 }
    if (Test-Path overnight.log) { Get-Content overnight.log -Tail 16 }
    if ((Get-ScheduledTaskInfo -TaskName $name).LastTaskResult -ne 0) { throw 'Windows suite failed' }
    $report = Get-Content artifacts/regression/win32/full.json -Raw | ConvertFrom-Json
    if (!$report.passed -or $report.pairId -ne $pair) { throw 'No fresh Windows pass' }
} finally {
    Unregister-ScheduledTask -TaskName $name -Confirm:$false
}
