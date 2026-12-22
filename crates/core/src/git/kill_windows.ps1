# repose's Cancel sweep (crates/core/src/git/kill_windows.rs), run by Windows PowerShell 5.1
# after the spawned child was killed and its exit confirmed. That child is git itself, or Git's
# cmd\git.exe launcher with the real git under it. Inputs come from the environment:
#   REPOSE_KILL_PID   the spawned child's pid
#   REPOSE_KILL_FROM  FILETIME just before it was spawned
#   REPOSE_KILL_TO    FILETIME just after it was killed
#   REPOSE_KILL_SECS  this sweep's deadline, in seconds
#   REPOSE_KILL_TEST_UNPINNABLE  tests only: pids whose pin is made to fail
# A direct child counts only if it was created between FROM and TO, so a reused pid's
# children are never taken; a deeper process counts only if created no earlier than its parent.
# Each process is pinned by an open handle, so its pid cannot be reused, and is killed only when
# the pinned process's start time matches the listed creation time. A listed descendant that
# can't be checked (no creation time, or no handle) is uncertain: it is retried on every pass and
# keeps the answer from being STOPPED while it is still listed (Roger #112397). Processes are
# killed one tree level at a time, top first, each level only once the one above has exited.
# Prints exactly one line: STOPPED <n>, LEFT <pids>, or ERROR <reason>.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
try {
	$root = [int]$env:REPOSE_KILL_PID
	$from = [DateTime]::FromFileTimeUtc([long]$env:REPOSE_KILL_FROM)
	$to = [DateTime]::FromFileTimeUtc([long]$env:REPOSE_KILL_TO)
	$deadline = [DateTime]::UtcNow.AddSeconds([int]$env:REPOSE_KILL_SECS)
	$unpinnable = @("$env:REPOSE_KILL_TEST_UNPINNABLE" -split ',' | Where-Object { $_ } |
		ForEach-Object { [int]$_ })
	$found = @{}
	$born = @{}
	$depth = @{}
	$passes = 0
	while ($true) {
		$before = $found.Count
		$uncertain = @{}
		$rows = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CreationDate)
		$queue = New-Object System.Collections.Queue
		$queue.Enqueue($root)
		foreach ($known in @($found.Keys)) { $queue.Enqueue($known) }
		while ($queue.Count -gt 0) {
			$parent = [int]$queue.Dequeue()
			foreach ($row in $rows) {
				if ([int]$row.ParentProcessId -ne $parent) { continue }
				$id = [int]$row.ProcessId
				$level = if ($parent -eq $root) { 1 } else { $depth[$parent] + 1 }
				if ($id -eq $root -or $found.ContainsKey($id)) { continue }
				if ($null -eq $row.CreationDate) {
					$uncertain[$id] = $level
					continue
				}
				$made = $row.CreationDate.ToUniversalTime()
				if ($parent -eq $root) {
					if ($made -lt $from -or $made -gt $to) { continue }
				} elseif ($made -lt $born[$parent]) {
					continue
				}
				$proc = $null
				try {
					if ($unpinnable -contains $id) { throw 'unpinnable (test)' }
					$proc = [System.Diagnostics.Process]::GetProcessById($id)
					$null = $proc.Handle
				} catch {
					if ($proc) { $proc.Dispose() }
					$uncertain[$id] = $level
					continue
				}
				$gap = [math]::Abs(($proc.StartTime.ToUniversalTime() - $made).TotalMilliseconds)
				if ($gap -gt 2) {
					$proc.Dispose()
					continue
				}
				$found[$id] = $proc
				$born[$id] = $made
				$depth[$id] = $level
				$queue.Enqueue($id)
			}
		}
		$alive = @($found.Values | Where-Object { -not $_.HasExited })
		$settled = $alive.Count -eq 0 -and $uncertain.Count -eq 0 -and $found.Count -eq $before
		if ($passes -gt 0 -and $settled) {
			"STOPPED $($found.Count)"
			exit 0
		}
		if ([DateTime]::UtcNow -gt $deadline) {
			$left = @($alive | ForEach-Object { $_.Id }) + @($uncertain.Keys)
			'LEFT ' + ($left -join ',')
			exit 0
		}
		# Top level first, and nothing deeper while anything above is alive or uncertain: behind
		# Git's cmd\git.exe launcher the real git is one of these, and its hook must not end
		# before it does (Morticia #112407).
		$levels = @($alive | ForEach-Object { $depth[$_.Id] }) + @($uncertain.Values)
		$top = ($levels | Measure-Object -Minimum).Minimum
		$now = @($alive | Where-Object { $depth[$_.Id] -eq $top })
		foreach ($proc in $now) {
			try { $proc.Kill() } catch { }
		}
		foreach ($proc in $now) {
			$null = $proc.WaitForExit(500)
		}
		$passes++
		Start-Sleep -Milliseconds 100
	}
} catch {
	'ERROR ' + ($_.Exception.Message -replace '\s+', ' ')
	exit 0
}
