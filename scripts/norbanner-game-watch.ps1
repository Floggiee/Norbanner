[CmdletBinding()]
param(
    [ValidateSet('status', 'arm', 'disarm', 'toggle', 'watch', 'edit')]
    [string]$Action = 'status',

    [string]$NorbannerExe = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$TaskName = 'NorbannerGameWatch'
$MutexName = 'Local\NorbannerGameWatch'
$DataDir = Join-Path $env:LOCALAPPDATA 'Norbanner'
$ConfigPath = Join-Path $DataDir 'game-watch.json'
$LogPath = Join-Path $DataDir 'game-watch.log'
$MaxLogBytes = 102400
$ScriptPath = $MyInvocation.MyCommand.Path

function Ensure-DataDir {
    if (-not (Test-Path -LiteralPath $DataDir)) {
        New-Item -ItemType Directory -Path $DataDir -Force | Out-Null
    }
}

function Write-Utf8NoBom {
    param(
        [string]$Path,
        [string]$Content
    )
    $utf8 = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($Path, $Content, $utf8)
}

function Write-WatchLog {
    param([string]$Message)
    try {
        Ensure-DataDir
        if (Test-Path -LiteralPath $LogPath) {
            $info = Get-Item -LiteralPath $LogPath
            if ($info.Length -gt $MaxLogBytes) {
                $backup = "$LogPath.bak"
                Move-Item -LiteralPath $LogPath -Destination $backup -Force
            }
        }
        $stamp = (Get-Date).ToString('yyyy-MM-dd HH:mm:ss')
        Add-Content -LiteralPath $LogPath -Value "[$stamp] $Message" -Encoding UTF8
    } catch {
        # Logging must never break the watcher loop.
    }
}

function Get-DefaultConfig {
    return [ordered]@{
        services = @(
            'HoYoKProtect',
            'ACE-GAME',
            'EasyAntiCheat',
            'EasyAntiCheat_EOS',
            'BEService',
            'BEDaisy',
            'xhunter1'
        )
        processes = @(
            'SilverPalace',
            'ZenlessZoneZero',
            'HYP',
            'HoYoPlay',
            'SGuard64',
            'SGuardSvc64',
            'EasyAntiCheat',
            'EasyAntiCheat_EOS',
            'BEService',
            'BEDaisy'
        )
        pollSeconds = 2
        restartDelaySeconds = 5
        norbannerExe = ''
    }
}

function Ensure-Config {
    Ensure-DataDir
    if (-not (Test-Path -LiteralPath $ConfigPath)) {
        $json = (Get-DefaultConfig) | ConvertTo-Json -Depth 4
        Write-Utf8NoBom -Path $ConfigPath -Content ($json + "`r`n")
    }
}

function Read-Config {
    $defaults = Get-DefaultConfig
    if (-not (Test-Path -LiteralPath $ConfigPath)) {
        return [pscustomobject]$defaults
    }
    try {
        $raw = Get-Content -LiteralPath $ConfigPath -Raw -Encoding UTF8
        $parsed = $raw | ConvertFrom-Json
    } catch {
        Write-WatchLog "Failed to parse config, using defaults: $($_.Exception.Message)"
        return [pscustomobject]$defaults
    }

    $services = @($defaults.services)
    if ($null -ne $parsed.PSObject.Properties['services'] -and $null -ne $parsed.services) {
        $services = @($parsed.services | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | ForEach-Object { $_.Trim() })
    }

    $processes = @($defaults.processes)
    if ($null -ne $parsed.PSObject.Properties['processes'] -and $null -ne $parsed.processes) {
        $processes = @($parsed.processes | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | ForEach-Object { $_.Trim() })
    }

    $pollSeconds = [int]$defaults.pollSeconds
    if ($null -ne $parsed.PSObject.Properties['pollSeconds'] -and $null -ne $parsed.pollSeconds) {
        $pollSeconds = [int]$parsed.pollSeconds
    }
    $pollSeconds = [Math]::Max(1, [Math]::Min(30, $pollSeconds))

    $restartDelaySeconds = [int]$defaults.restartDelaySeconds
    if ($null -ne $parsed.PSObject.Properties['restartDelaySeconds'] -and $null -ne $parsed.restartDelaySeconds) {
        $restartDelaySeconds = [int]$parsed.restartDelaySeconds
    }
    $restartDelaySeconds = [Math]::Max(0, [Math]::Min(60, $restartDelaySeconds))

    $exe = ''
    if ($null -ne $parsed.PSObject.Properties['norbannerExe'] -and $null -ne $parsed.norbannerExe) {
        $exe = ([string]$parsed.norbannerExe).Trim()
    }

    return [pscustomobject]@{
        services = $services
        processes = $processes
        pollSeconds = $pollSeconds
        restartDelaySeconds = $restartDelaySeconds
        norbannerExe = $exe
    }
}

function Resolve-NorbannerExe {
    param(
        [pscustomobject]$Config,
        [string]$CachedPath = ''
    )

    if (-not [string]::IsNullOrWhiteSpace($NorbannerExe) -and (Test-Path -LiteralPath $NorbannerExe -PathType Leaf)) {
        return (Resolve-Path -LiteralPath $NorbannerExe).Path
    }
    if (-not [string]::IsNullOrWhiteSpace($Config.norbannerExe) -and (Test-Path -LiteralPath $Config.norbannerExe -PathType Leaf)) {
        return (Resolve-Path -LiteralPath $Config.norbannerExe).Path
    }

    $running = @(Get-Process -Name 'norbanner' -ErrorAction SilentlyContinue)
    foreach ($proc in $running) {
        try {
            if (-not [string]::IsNullOrWhiteSpace($proc.Path) -and (Test-Path -LiteralPath $proc.Path -PathType Leaf)) {
                return $proc.Path
            }
        } catch {
            # Ignore inaccessible process metadata.
        }
    }

    if (-not [string]::IsNullOrWhiteSpace($CachedPath) -and (Test-Path -LiteralPath $CachedPath -PathType Leaf)) {
        return $CachedPath
    }

    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Norbanner\norbanner.exe'),
        (Join-Path $env:ProgramFiles 'Norbanner\norbanner.exe'),
        (Join-Path $PSScriptRoot '..\target\release\norbanner.exe')
    )
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return (Resolve-Path -LiteralPath $candidate).Path
        }
    }
    return ''
}

function Get-ActiveGameTrigger {
    param([pscustomobject]$Config)

    if ($Config.processes.Count -gt 0) {
        $wanted = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
        foreach ($name in $Config.processes) {
            $clean = $name -replace '\.exe$', ''
            if (-not [string]::IsNullOrWhiteSpace($clean)) {
                [void]$wanted.Add($clean)
            }
        }
        $procs = Get-Process -ErrorAction SilentlyContinue
        foreach ($proc in $procs) {
            if ($wanted.Contains($proc.ProcessName)) {
                return "process:$($proc.ProcessName)"
            }
        }
    }

    foreach ($svc in $Config.services) {
        $serviceObj = Get-Service -Name $svc -ErrorAction SilentlyContinue
        if ($null -ne $serviceObj -and $serviceObj.Status -eq 'Running') {
            return "service:$svc"
        }
    }

    return $null
}

function Test-WatcherMutexHeld {
    $existing = $null
    try {
        $existing = [System.Threading.Mutex]::OpenExisting($MutexName)
        return $true
    } catch [System.Threading.WaitHandleCannotBeOpenedException] {
        return $false
    } catch {
        return $false
    } finally {
        if ($null -ne $existing) {
            $existing.Dispose()
        }
    }
}

function Test-TaskArmed {
    $task = Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
    return ($null -ne $task)
}

function Invoke-Watch {
    Ensure-Config
    $createdNew = $false
    $mutex = New-Object System.Threading.Mutex($false, $MutexName, [ref]$createdNew)
    $acquired = $false
    try {
        try {
            $acquired = $mutex.WaitOne(0)
        } catch [System.Threading.AbandonedMutexException] {
            $acquired = $true
        }
        if (-not $acquired) {
            return
        }

        Write-WatchLog 'Watcher started.'
        $config = Read-Config
        $configMtime = (Get-Item -LiteralPath $ConfigPath).LastWriteTimeUtc
        $stoppedByWatcher = $false
        $cachedExe = Resolve-NorbannerExe -Config $config
        $clearSince = $null

        while ($true) {
            try {
                if (Test-Path -LiteralPath $ConfigPath) {
                    $mtime = (Get-Item -LiteralPath $ConfigPath).LastWriteTimeUtc
                    if ($mtime -ne $configMtime) {
                        $config = Read-Config
                        $configMtime = $mtime
                        Write-WatchLog "Reloaded config (poll=$($config.pollSeconds)s, restartDelay=$($config.restartDelaySeconds)s)."
                    }
                } else {
                    Ensure-Config
                    $config = Read-Config
                    $configMtime = (Get-Item -LiteralPath $ConfigPath).LastWriteTimeUtc
                }

                $trigger = Get-ActiveGameTrigger -Config $config
                if ($null -ne $trigger) {
                    $clearSince = $null
                    $running = @(Get-Process -Name 'norbanner' -ErrorAction SilentlyContinue)
                    if ($running.Count -gt 0) {
                        $exe = Resolve-NorbannerExe -Config $config -CachedPath $cachedExe
                        if (-not [string]::IsNullOrWhiteSpace($exe)) {
                            $cachedExe = $exe
                            Write-WatchLog "Trigger active ($trigger); closing Norbanner via --quit."
                            Start-Process -FilePath $exe -ArgumentList '--quit' -WindowStyle Hidden | Out-Null
                        } else {
                            Write-WatchLog "Trigger active ($trigger); Norbanner is running but executable path could not be resolved."
                        }

                        $deadline = [DateTime]::UtcNow.AddSeconds(6)
                        while ([DateTime]::UtcNow -lt $deadline) {
                            $still = @(Get-Process -Name 'norbanner' -ErrorAction SilentlyContinue)
                            if ($still.Count -eq 0) {
                                break
                            }
                            Start-Sleep -Milliseconds 500
                        }
                        $stoppedByWatcher = $true
                    }
                } elseif ($stoppedByWatcher) {
                    if ($null -eq $clearSince) {
                        $clearSince = [DateTime]::UtcNow
                    }
                    $elapsed = ([DateTime]::UtcNow - $clearSince).TotalSeconds
                    if ($elapsed -ge $config.restartDelaySeconds) {
                        $running = @(Get-Process -Name 'norbanner' -ErrorAction SilentlyContinue)
                        if ($running.Count -eq 0) {
                            $exe = Resolve-NorbannerExe -Config $config -CachedPath $cachedExe
                            if (-not [string]::IsNullOrWhiteSpace($exe)) {
                                $cachedExe = $exe
                                Start-Process -FilePath $exe -WindowStyle Hidden | Out-Null
                                Write-WatchLog "Trigger cleared; restarted Norbanner ($exe)."
                            } else {
                                Write-WatchLog 'Trigger cleared, but Norbanner executable could not be found to restart.'
                            }
                        }
                        $stoppedByWatcher = $false
                        $clearSince = $null
                    }
                }
            } catch {
                Write-WatchLog "Watcher tick error: $($_.Exception.Message)"
            }

            Start-Sleep -Seconds $config.pollSeconds
        }
    } finally {
        if ($acquired) {
            $mutex.ReleaseMutex()
        }
        $mutex.Dispose()
    }
}

function Invoke-Arm {
    Ensure-Config
    $taskArgs = "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$ScriptPath`" -Action watch"
    if (-not [string]::IsNullOrWhiteSpace($NorbannerExe)) {
        $taskArgs = "$taskArgs -NorbannerExe `"$NorbannerExe`""
    }
    $taskAction = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument $taskArgs
    $trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
    $settings = New-ScheduledTaskSettingsSet `
        -AllowStartIfOnBatteries `
        -DontStopIfGoingOnBatteries `
        -ExecutionTimeLimit ([TimeSpan]::Zero) `
        -MultipleInstances IgnoreNew `
        -RestartCount 0

    Register-ScheduledTask `
        -TaskName $TaskName `
        -Action $taskAction `
        -Trigger $trigger `
        -Settings $settings `
        -Description 'Closes Norbanner while configured games or anti-cheat services are running, then restarts it.' `
        -Force | Out-Null

    if (-not (Test-WatcherMutexHeld)) {
        $startArgs = @(
            '-NoProfile',
            '-WindowStyle', 'Hidden',
            '-ExecutionPolicy', 'Bypass',
            '-File', "`"$ScriptPath`"",
            '-Action', 'watch'
        )
        if (-not [string]::IsNullOrWhiteSpace($NorbannerExe)) {
            $startArgs += @('-NorbannerExe', "`"$NorbannerExe`"")
        }
        Start-Process -FilePath 'powershell.exe' -ArgumentList $startArgs -WindowStyle Hidden | Out-Null
    }

    Write-WatchLog 'Game watcher armed.'
    Write-Host 'Norbanner game watcher: ARMED (enabled at logon and started).'
    Write-Host "Config: $ConfigPath"
}

function Invoke-Disarm {
    $task = Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
    if ($null -ne $task) {
        Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false
    }

    try {
        $watchers = Get-CimInstance Win32_Process -Filter "Name='powershell.exe' OR Name='pwsh.exe'" -ErrorAction SilentlyContinue
        foreach ($proc in $watchers) {
            if ($proc.ProcessId -eq $PID) {
                continue
            }
            $cmd = [string]$proc.CommandLine
            if ($cmd -like '*norbanner-game-watch.ps1*' -and $cmd -match '-Action\s+watch') {
                Stop-Process -Id $proc.ProcessId -Force -ErrorAction SilentlyContinue
            }
        }
    } catch {
        Write-WatchLog "Failed to stop running watcher process: $($_.Exception.Message)"
    }

    Write-WatchLog 'Game watcher disarmed.'
    Write-Host 'Norbanner game watcher: DISARMED (logon task removed and watcher stopped).'
}

function Invoke-Toggle {
    if ((Test-TaskArmed) -or (Test-WatcherMutexHeld)) {
        Invoke-Disarm
    } else {
        Invoke-Arm
    }
}

function Invoke-Status {
    $armed = Test-TaskArmed
    $running = Test-WatcherMutexHeld
    $config = Read-Config
    $trigger = Get-ActiveGameTrigger -Config $config
    $norbannerProcs = @(Get-Process -Name 'norbanner' -ErrorAction SilentlyContinue)
    $exe = Resolve-NorbannerExe -Config $config

    $armedText = if ($armed) { 'ARMED' } else { 'DISARMED' }
    $runningText = if ($running) { 'RUNNING' } else { 'STOPPED' }
    $triggerText = if ($null -ne $trigger) { $trigger } else { 'none' }
    $nbText = if ($norbannerProcs.Count -gt 0) { "running ($($norbannerProcs.Count) process(es))" } else { 'not running' }
    $exeText = if (-not [string]::IsNullOrWhiteSpace($exe)) { $exe } else { '(not found)' }

    Write-Host "Task:       $armedText ($TaskName)"
    Write-Host "Watcher:    $runningText"
    Write-Host "Trigger:    $triggerText"
    Write-Host "Norbanner:  $nbText"
    Write-Host "Executable: $exeText"
    Write-Host "Config:     $ConfigPath"
    Write-Host "Log:        $LogPath"
}

function Invoke-Edit {
    Ensure-Config
    Start-Process -FilePath 'notepad.exe' -ArgumentList "`"$ConfigPath`"" | Out-Null
}

switch ($Action) {
    'status' { Invoke-Status }
    'arm'    { Invoke-Arm }
    'disarm' { Invoke-Disarm }
    'toggle' { Invoke-Toggle }
    'watch'  { Invoke-Watch }
    'edit'   { Invoke-Edit }
}
