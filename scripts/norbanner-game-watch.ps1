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
$PidPath = Join-Path $DataDir 'game-watch.pid'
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

function Build-TriggerSets {
    param([pscustomobject]$Config)

    $procSet = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($name in $Config.processes) {
        $clean = $name -replace '\.exe$', ''
        if (-not [string]::IsNullOrWhiteSpace($clean)) {
            [void]$procSet.Add($clean)
        }
    }

    $svcSet = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($svc in $Config.services) {
        if (-not [string]::IsNullOrWhiteSpace($svc)) {
            [void]$svcSet.Add($svc)
        }
    }

    return [pscustomobject]@{
        Processes = $procSet
        Services  = $svcSet
    }
}

function Read-Config {
    $defaults = Get-DefaultConfig
    if (-not (Test-Path -LiteralPath $ConfigPath)) {
        $cfg = [pscustomobject]$defaults
        return [pscustomobject]@{ Ok = $true; Config = $cfg; Sets = (Build-TriggerSets -Config $cfg) }
    }
    try {
        $raw = Get-Content -LiteralPath $ConfigPath -Raw -Encoding UTF8
        $parsed = $raw | ConvertFrom-Json
    } catch {
        Write-WatchLog "Failed to parse config: $($_.Exception.Message)"
        $cfg = [pscustomobject]$defaults
        return [pscustomobject]@{ Ok = $false; Config = $cfg; Sets = (Build-TriggerSets -Config $cfg) }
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

    $cfg = [pscustomobject]@{
        services = $services
        processes = $processes
        pollSeconds = $pollSeconds
        restartDelaySeconds = $restartDelaySeconds
        norbannerExe = $exe
    }
    return [pscustomobject]@{ Ok = $true; Config = $cfg; Sets = (Build-TriggerSets -Config $cfg) }
}

function Get-NorbannerProcessCount {
    $procs = $null
    try {
        $procs = [System.Diagnostics.Process]::GetProcessesByName('norbanner')
        return $procs.Length
    } catch {
        return 0
    } finally {
        if ($null -ne $procs) {
            foreach ($p in $procs) { $p.Dispose() }
        }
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

    $running = $null
    try {
        $running = [System.Diagnostics.Process]::GetProcessesByName('norbanner')
        foreach ($proc in $running) {
            try {
                $path = $proc.MainModule.FileName
                if (-not [string]::IsNullOrWhiteSpace($path) -and (Test-Path -LiteralPath $path -PathType Leaf)) {
                    return $path
                }
            } catch {
                # Ignore inaccessible process metadata.
            }
        }
    } catch {
        # Ignore transient process enumeration errors.
    } finally {
        if ($null -ne $running) {
            foreach ($proc in $running) { $proc.Dispose() }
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
    param([pscustomobject]$TriggerSets)

    if ($TriggerSets.Processes.Count -gt 0) {
        $procs = $null
        try {
            $procs = [System.Diagnostics.Process]::GetProcesses()
            foreach ($proc in $procs) {
                $name = $proc.ProcessName
                if ($TriggerSets.Processes.Contains($name)) {
                    return "process:$name"
                }
            }
        } catch {
            # Ignore transient process snapshot errors.
        } finally {
            if ($null -ne $procs) {
                foreach ($proc in $procs) { $proc.Dispose() }
            }
        }
    }

    if ($TriggerSets.Services.Count -gt 0) {
        $services = $null
        try {
            $services = [System.ServiceProcess.ServiceController]::GetServices()
            foreach ($svc in $services) {
                if ($TriggerSets.Services.Contains($svc.ServiceName) -and $svc.Status -eq [System.ServiceProcess.ServiceControllerStatus]::Running) {
                    return "service:$($svc.ServiceName)"
                }
            }
        } catch {
            # Ignore transient SCM enumeration errors.
        } finally {
            if ($null -ne $services) {
                foreach ($svc in $services) { $svc.Dispose() }
            }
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
        try {
            Write-Utf8NoBom -Path $PidPath -Content ([string]$PID)
        } catch {
            # Non-fatal; Invoke-Disarm still has a WMI fallback.
        }
        $loaded = Read-Config
        $config = $loaded.Config
        $triggerSets = $loaded.Sets
        $configMtime = if ($loaded.Ok) { (Get-Item -LiteralPath $ConfigPath).LastWriteTimeUtc } else { [DateTime]::MinValue }
        $stoppedByWatcher = $false
        $cachedExe = Resolve-NorbannerExe -Config $config
        $clearSince = $null
        $quitAttempts = 0
        $nextQuitRetryUtc = [DateTime]::MinValue
        $maxQuitAttempts = 3

        while ($true) {
            try {
                if (Test-Path -LiteralPath $ConfigPath) {
                    $mtime = (Get-Item -LiteralPath $ConfigPath).LastWriteTimeUtc
                    if ($mtime -ne $configMtime) {
                        $reloaded = Read-Config
                        if ($reloaded.Ok) {
                            $config = $reloaded.Config
                            $triggerSets = $reloaded.Sets
                            $configMtime = $mtime
                            Write-WatchLog "Reloaded config (poll=$($config.pollSeconds)s, restartDelay=$($config.restartDelaySeconds)s)."
                        }
                    }
                } else {
                    Ensure-Config
                    $reloaded = Read-Config
                    if ($reloaded.Ok) {
                        $config = $reloaded.Config
                        $triggerSets = $reloaded.Sets
                        $configMtime = (Get-Item -LiteralPath $ConfigPath).LastWriteTimeUtc
                    }
                }

                $trigger = Get-ActiveGameTrigger -TriggerSets $triggerSets
                if ($null -ne $trigger) {
                    $clearSince = $null
                    $runningCount = Get-NorbannerProcessCount
                    if ($runningCount -eq 0) {
                        $quitAttempts = 0
                        $nextQuitRetryUtc = [DateTime]::MinValue
                    } elseif ($quitAttempts -lt $maxQuitAttempts -and [DateTime]::UtcNow -ge $nextQuitRetryUtc) {
                        $exe = Resolve-NorbannerExe -Config $config -CachedPath $cachedExe
                        if ([string]::IsNullOrWhiteSpace($exe)) {
                            $quitAttempts++
                            $nextQuitRetryUtc = [DateTime]::UtcNow.AddSeconds(15 * $quitAttempts)
                            Write-WatchLog "Trigger active ($trigger); Norbanner is running but executable path could not be resolved (attempt $quitAttempts/$maxQuitAttempts)."
                        } else {
                            $cachedExe = $exe
                            $quitAttempts++
                            Write-WatchLog "Trigger active ($trigger); closing Norbanner via --quit (attempt $quitAttempts/$maxQuitAttempts)."
                            $quitHelper = $null
                            $started = $false
                            try {
                                $quitHelper = Start-Process -FilePath $exe -ArgumentList '--quit' -WindowStyle Hidden -PassThru
                                $started = ($null -ne $quitHelper)
                                if ($started) {
                                    [void]$quitHelper.WaitForExit(3000)
                                }
                            } catch {
                                Write-WatchLog "Failed to launch --quit helper: $($_.Exception.Message)"
                            } finally {
                                if ($null -ne $quitHelper) { $quitHelper.Dispose() }
                            }

                            if ($started) {
                                $exited = $false
                                $deadline = [DateTime]::UtcNow.AddSeconds(6)
                                while ([DateTime]::UtcNow -lt $deadline) {
                                    if ((Get-NorbannerProcessCount) -eq 0) {
                                        $exited = $true
                                        break
                                    }
                                    Start-Sleep -Milliseconds 500
                                }
                                if ($exited) {
                                    $stoppedByWatcher = $true
                                    $quitAttempts = 0
                                    $nextQuitRetryUtc = [DateTime]::MinValue
                                } else {
                                    $nextQuitRetryUtc = [DateTime]::UtcNow.AddSeconds(15 * $quitAttempts)
                                    Write-WatchLog "Norbanner did not exit within 6s after --quit (attempt $quitAttempts/$maxQuitAttempts)."
                                }
                            } else {
                                $nextQuitRetryUtc = [DateTime]::UtcNow.AddSeconds(15 * $quitAttempts)
                            }
                        }
                    }
                } else {
                    $quitAttempts = 0
                    $nextQuitRetryUtc = [DateTime]::MinValue
                    if ($stoppedByWatcher) {
                        if ($null -eq $clearSince) {
                            $clearSince = [DateTime]::UtcNow
                        }
                        $elapsed = ([DateTime]::UtcNow - $clearSince).TotalSeconds
                        if ($elapsed -ge $config.restartDelaySeconds) {
                            if ((Get-NorbannerProcessCount) -eq 0) {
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
                }
            } catch {
                Write-WatchLog "Watcher tick error: $($_.Exception.Message)"
            }

            Start-Sleep -Seconds $config.pollSeconds
        }
    } finally {
        if ($acquired) {
            try { Remove-Item -LiteralPath $PidPath -Force -ErrorAction SilentlyContinue } catch {}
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

    if (Test-Path -LiteralPath $PidPath) {
        try {
            $rawPid = (Get-Content -LiteralPath $PidPath -Raw -ErrorAction SilentlyContinue).Trim()
            $savedPid = 0
            if ([int]::TryParse($rawPid, [ref]$savedPid) -and $savedPid -gt 0 -and $savedPid -ne $PID) {
                $proc = Get-CimInstance Win32_Process -Filter "ProcessId=$savedPid" -ErrorAction SilentlyContinue
                if ($null -ne $proc -and ([string]$proc.CommandLine -like '*norbanner-game-watch.ps1*')) {
                    Stop-Process -Id $savedPid -Force -ErrorAction SilentlyContinue
                }
            }
        } catch {
            # Fall through to full scan below.
        }
        Remove-Item -LiteralPath $PidPath -Force -ErrorAction SilentlyContinue
    }

    try {
        $watchers = Get-CimInstance Win32_Process -Filter "Name='powershell.exe' OR Name='pwsh.exe'" -ErrorAction SilentlyContinue
        foreach ($proc in $watchers) {
            if ($proc.ProcessId -eq $PID) {
                continue
            }
            $cmd = [string]$proc.CommandLine
            if ($cmd -like '*norbanner-game-watch.ps1*' -and $cmd -match '(-Action\s+[''"]?watch[''"]?|\bwatch\b)') {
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
    $loaded = Read-Config
    $config = $loaded.Config
    $trigger = Get-ActiveGameTrigger -TriggerSets $loaded.Sets
    $nbCount = Get-NorbannerProcessCount
    $exe = Resolve-NorbannerExe -Config $config

    $armedText = if ($armed) { 'ARMED' } else { 'DISARMED' }
    $runningText = if ($running) { 'RUNNING' } else { 'STOPPED' }
    $triggerText = if ($null -ne $trigger) { $trigger } else { 'none' }
    $nbText = if ($nbCount -gt 0) { "running ($nbCount process(es))" } else { 'not running' }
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
