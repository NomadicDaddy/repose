# repose's Cancel sweep (crates/core/src/git/kill_windows.rs), run by Windows PowerShell 5.1
# after git was killed and its exit confirmed. Inputs come from the environment:
#   REPOSE_KILL_PID   git's pid
#   REPOSE_KILL_FROM  FILETIME just before git was spawned
#   REPOSE_KILL_TO    FILETIME just after git was killed
#   REPOSE_KILL_SECS  this sweep's deadline, in seconds
# A direct child of git counts only if it was created between FROM and TO, so a reused pid's
# children are never taken; a deeper process counts only if created no earlier than its parent.
# Each process is pinned by an open handle, so its pid cannot be reused, and is killed only when
# the pinned process's start time matches the listed creation time. Prints exactly one line:
# STOPPED <n>, LEFT <pids>, or ERROR <reason>.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
try {
	$root = [int]$env:REPOSE_KILL_PID
	$from = [DateTime]::FromFileTimeUtc([long]$env:REPOSE_KILL_FROM)
	$to = [DateTime]::FromFileTimeUtc([long]$env:REPOSE_KILL_TO)
	$deadline = [DateTime]::UtcNow.AddSeconds([int]$env:REPOSE_KILL_SECS)
	$found = @{}
	$born = @{}
	$passes = 0
	while ($true) {
		$before = $found.Count
		$rows = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CreationDate)
		$queue = New-Object System.Collections.Queue
		$queue.Enqueue($root)
		foreach ($known in @($found.Keys)) { $queue.Enqueue($known) }
		while ($queue.Count -gt 0) {
			$parent = [int]$queue.Dequeue()
			foreach ($row in $rows) {
				if ([int]$row.ParentProcessId -ne $parent) { continue }
				$id = [int]$row.ProcessId
				if ($id -eq $root -or $found.ContainsKey($id) -or $null -eq $row.CreationDate) {
					continue
				}
				$made = $row.CreationDate.ToUniversalTime()
				if ($parent -eq $root) {
					if ($made -lt $from -or $made -gt $to) { continue }
				} elseif ($made -lt $born[$parent]) {
					continue
				}
				try {
					$proc = [System.Diagnostics.Process]::GetProcessById($id)
					$null = $proc.Handle
				} catch {
					continue
				}
				$gap = [math]::Abs(($proc.StartTime.ToUniversalTime() - $made).TotalMilliseconds)
				if ($gap -gt 2) {
					$proc.Dispose()
					continue
				}
				$found[$id] = $proc
				$born[$id] = $made
				$queue.Enqueue($id)
			}
		}
		$alive = @($found.Values | Where-Object { -not $_.HasExited })
		if ($passes -gt 0 -and $alive.Count -eq 0 -and $found.Count -eq $before) {
			"STOPPED $($found.Count)"
			exit 0
		}
		if ([DateTime]::UtcNow -gt $deadline) {
			'LEFT ' + (($alive | ForEach-Object { $_.Id }) -join ',')
			exit 0
		}
		foreach ($proc in $alive) {
			try { $proc.Kill() } catch { }
		}
		$passes++
		Start-Sleep -Milliseconds 100
	}
} catch {
	'ERROR ' + ($_.Exception.Message -replace '\s+', ' ')
	exit 0
}
