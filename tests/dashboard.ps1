# Run after building the Windows release. The test isolates all profile data.
param([string]$Exe = "$PSScriptRoot\..\target\release\lazer.exe", [switch]$BladeIdle, [switch]$BladePower)
$ErrorActionPreference = 'Stop'
if (-not ('LazerProbe' -as [type])) {
Add-Type -TypeDefinition @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class LazerProbe {
    [DllImport("user32.dll")] public static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string title);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h,int m,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h,int m,IntPtr w,StringBuilder l);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageW")] public static extern IntPtr SetText(IntPtr h,int m,IntPtr w,string t);
    [DllImport("kernel32.dll")] public static extern bool GetProcessIoCounters(IntPtr p,[Out] ulong[] counters);
}
"@
}
function Read-LazerWrites {
    $counts = New-Object uint64[] 6
    if (![LazerProbe]::GetProcessIoCounters($app.Handle,$counts)) { throw 'Cannot read I/O counters' }
    return $counts[4]
}
function Send-LazerEvent([int]$Message,[int]$Value) {
    $null = [LazerProbe]::SendMessage($window,$Message,[IntPtr]$Value,[IntPtr]::Zero)
}
function Read-LazerModels {
    $count = [LazerProbe]::SendMessage($list,0x18B,[IntPtr]::Zero,[IntPtr]::Zero).ToInt32()
    for ($i=0; $i -lt $count; $i++) {
        $text = New-Object Text.StringBuilder 1024
        $null = [LazerProbe]::SendMessage($list,0x189,[IntPtr]$i,$text)
        $text.ToString()
    }
}
$previous = $env:LOCALAPPDATA
$root = Join-Path ([IO.Path]::GetTempPath()) ("lazer-" + [guid]::NewGuid())
try {
    $env:LOCALAPPDATA = $root
    # Keep the test from switching the panel's refresh rate.
    $env:LAZER_NO_DISPLAY_AUTO = '1'; $env:LAZER_NO_UPDATE_CHECK = '1'
    $app = Start-Process $Exe -PassThru -WindowStyle Hidden
} finally { $env:LOCALAPPDATA = $previous; Remove-Item Env:LAZER_NO_DISPLAY_AUTO, Env:LAZER_NO_UPDATE_CHECK -ErrorAction SilentlyContinue }
try {
    if (!$app.WaitForInputIdle(10000)) { throw 'Startup timed out' }
    [uint32]$owner = 0
    $window = [IntPtr]::Zero
    do {
        $window = [LazerProbe]::FindWindowEx([IntPtr]::Zero,$window,'LazerDashboard','Lazer')
        if ($window -eq [IntPtr]::Zero) { throw 'Missing dashboard' }
        $null = [LazerProbe]::GetWindowThreadProcessId($window,[ref]$owner)
    } until ($owner -eq $app.Id)
    $list = [LazerProbe]::GetDlgItem($window,1)
    $models = @(Read-LazerModels)
    if (!$models.Count) { throw 'Empty dashboard' }
    $models
    if ($BladeIdle -and !$BladePower) {
        Send-LazerEvent 0x111 34
        Send-LazerEvent 0x111 38
        function Get-KeepCaption {
            $b = New-Object Text.StringBuilder 128
            $null=[LazerProbe]::SendMessage([LazerProbe]::GetDlgItem($window,38),13,[IntPtr]128,$b)
            $b.ToString()
        }
        Start-Sleep -Seconds 4
        Get-KeepCaption
        if ((Get-KeepCaption) -ne "Keep Blade lit: On") {throw "Brightness timer did not start"}
        $before=Read-LazerWrites
        $cpu=$app.TotalProcessorTime
        Start-Sleep -Seconds 62
        Get-KeepCaption
        "CPU milliseconds: $(($app.TotalProcessorTime-$cpu).TotalMilliseconds)   write bytes: $((Read-LazerWrites)-$before)"
        if ((Get-KeepCaption) -ne "Keep Blade lit: On") {throw "Brightness timer stopped"}
        Send-LazerEvent 0x2B1 7
        if ((Get-KeepCaption) -ne "Keep Blade lit: Paused") { throw "Lock did not pause timer" }
        Send-LazerEvent 0x2B1 8
        if ((Get-KeepCaption) -ne "Keep Blade lit: On") { throw "Unlock did not resume timer" }
        Send-LazerEvent 0x111 38
        Send-LazerEvent 0x111 13
    }
    if ($BladePower) {
        # Standalone read-only path: never send a power-control command.
        $statusControl = [LazerProbe]::GetDlgItem($window,10)
        if ($statusControl -eq [IntPtr]::Zero) { throw 'Missing status control (ID 10)' }
        if ([LazerProbe]::GetDlgItem($window,40) -eq [IntPtr]::Zero) { throw 'Missing Power tab (ID 40)' }
        Send-LazerEvent 0x111 40
        if ([LazerProbe]::GetDlgItem($window,41) -eq [IntPtr]::Zero) { throw 'Missing Power refresh (ID 41)' }
        Send-LazerEvent 0x111 41
        Start-Sleep -Milliseconds 300
        $status = New-Object Text.StringBuilder 512
        $null = [LazerProbe]::SendMessage($statusControl,13,[IntPtr]512,$status)
        $statusText = $status.ToString()
        if ($statusText -notlike 'Blade 16 readings updated*') { throw "Failed to read Blade power: $statusText" }
        "Blade Power tab status after refresh: $statusText"
        Send-LazerEvent 0x111 13
        return
    }
    $initial = Read-LazerWrites
    Start-Sleep -Seconds 5
    if ((Read-LazerWrites) -ne $initial) { throw 'Idle write detected' }
    Send-LazerEvent 0x111 92
    # Select a preset, step up once, and switch tabs without touching the hardware.
    Send-LazerEvent 0x111 16
    Send-LazerEvent 0x111 27
    $dpi = [LazerProbe]::GetDlgItem($window,4)
    $entry = New-Object Text.StringBuilder 128
    $null = [LazerProbe]::SendMessage($dpi,13,[IntPtr]128,$entry)
    if ($entry.ToString() -ne '850') { throw 'Preset or step failed' }
    Send-LazerEvent 0x111 14
    Send-LazerEvent 0x111 20
    Send-LazerEvent 0x111 31
    Send-LazerEvent 0x111 (0x1000000 + 28)
    Send-LazerEvent 0x111 21
    Send-LazerEvent 0x111 (0x1000000 + 29)
    Send-LazerEvent 0x111 24
    $edit = [LazerProbe]::GetDlgItem($window,6)
    $null = [LazerProbe]::SetText($edit,12,[IntPtr]::Zero,'#123456')
    $value = New-Object Text.StringBuilder 128
    $null = [LazerProbe]::SendMessage($edit,13,[IntPtr]128,$value)
    if ($value.ToString() -ne '#123456') { throw "Edit failed: $value" }
    Send-LazerEvent 0x111 13
    # Clear the model list to prove each notification triggers a refresh.
    foreach ($event in @(@(0x219,7),@(0x218,18))) {
        $null = [LazerProbe]::SendMessage($list,0x184,[IntPtr]::Zero,[IntPtr]::Zero)
        1..5 | ForEach-Object { Send-LazerEvent $event[0] $event[1] }
        Start-Sleep -Milliseconds 1200
        if (!(Read-LazerModels)) { throw 'Automatic refresh failed' }
    }
    Send-LazerEvent 0x111 7
    if ((Read-LazerWrites) -ne $initial) { throw 'Editing or scanning triggered writes' }
    Send-LazerEvent 0x111 8
    $saved = Read-LazerWrites
    $file = Join-Path $root 'Lazer\profiles.json'
    if ((Get-Content $file -Raw | ConvertFrom-Json).items[0].color -ne '#123456') { throw 'Edit lost during refresh' }
    $preset = (Get-Content $file -Raw | ConvertFrom-Json).items[0]
    if ($preset.wheel -ne '#00E5FF' -or $preset.logo -ne '#FF3871') { throw 'Zone edits lost' }
    1..10 | ForEach-Object { Send-LazerEvent 0x111 8 }
    if ((Read-LazerWrites) -ne $saved) { throw 'Unchanged profile triggered writes' }
    # Save the same profile name on each available target in the isolated folder.
    $byPid = @{'0226'='huntsman'; '029f'='blade'; '0c00'='firefly'}
    for ($i=0; $i -lt $models.Count; $i++) {
        if ($models[$i] -match '1532:(0226|029f|0c00)') {
            $key=$byPid[$Matches[1]]
            $null=[LazerProbe]::SendMessage($list,0x186,[IntPtr]$i,[IntPtr]::Zero)
            Send-LazerEvent 0x111 65537
            Send-LazerEvent 0x111 8
            if ($key -notin (Get-Content $file -Raw | ConvertFrom-Json).items.target) { throw "Missing profile for $key" }
        }
    }
    Send-LazerEvent 0x111 34
    Send-LazerEvent 0x111 36
    Send-LazerEvent 0x111 (0x1000000 + 28)
    Send-LazerEvent 0x111 21
    Send-LazerEvent 0x111 35
    Send-LazerEvent 0x111 24
    Send-LazerEvent 0x111 8
    $sync = (Get-Content $file -Raw | ConvertFrom-Json).items | Where-Object target -eq 'all'
    if ($sync.color -ne '#FF3871' -or $sync.wheel -or $sync.logo) { throw 'Single-color sync saved extra zones' }
    if ('all' -notin (Get-Content $file -Raw | ConvertFrom-Json).items.target) { throw 'Missing shared profile' }
    Send-LazerEvent 0x111 13
    Send-LazerEvent 0x111 92
    $null=[LazerProbe]::SendMessage($edit,13,[IntPtr]128,$value)
    if ($value.ToString() -ne '#123456') { throw 'Basilisk draft was lost' }
    $beforeScene=Read-LazerWrites
    foreach ($id in 14,91,107) { Send-LazerEvent 0x111 $id }
    # Drag a marquee around several keyboard keys only.
    $null=[LazerProbe]::SendMessage($window,0x201,[IntPtr]::Zero,[IntPtr](398 + 315*65536))
    $null=[LazerProbe]::SendMessage($window,0x200,[IntPtr]::Zero,[IntPtr](453 + 341*65536))
    $null=[LazerProbe]::SendMessage($window,0x202,[IntPtr]::Zero,[IntPtr](453 + 341*65536))
    Send-LazerEvent 0x111 113
    # Leave the layer and return. Editing should now affect only its prior mask.
    foreach ($id in 134,133,116) { Send-LazerEvent 0x111 $id }
    if ((Read-LazerWrites) -ne $beforeScene) {throw 'Preview wrote to disk'}
    Send-LazerEvent 0x111 125
    $sceneWrites=Read-LazerWrites
    $scene=(Get-Content (Join-Path $root 'Lazer\scenes.json') -Raw | ConvertFrom-Json)[0]
    $keys=@($scene.layers[0].colors | Where-Object { $null -ne $_ })
    if ($scene.layers[0].effect -ne 2 -or $keys.Count -lt 2 -or $keys.Count -gt 40 -or ($keys | Where-Object { $_ -ne 0x7138ff })) {throw 'Marquee or layer recall failed'}
    if ($null -ne $scene.layers[0].colors[0] -or $null -ne $scene.layers[0].colors[216]) {throw 'Selection leaked to other devices'}
    Send-LazerEvent 0x111 125
    if ((Read-LazerWrites) -ne $sceneWrites) {throw 'Unchanged scene triggered a write'}
    Send-LazerEvent 0x10 0
    "Passed. Write bytes during save: $($saved-$initial). Idle, edits, rescans and unchanged saves: 0."
} finally {
    if (!$app.WaitForExit(500)) { $app.Kill(); $app.WaitForExit() }
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}
