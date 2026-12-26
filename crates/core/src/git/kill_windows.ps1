# repose's Cancel sweep (crates/core/src/git/kill_windows.rs), run by Windows PowerShell 5.1
# after the spawned child was killed and its exit confirmed. That child is git itself, or Git's
# cmd\git.exe launcher with the real git under it. Inputs come from the environment:
#   REPOSE_KILL_PID   the spawned child's pid
#   REPOSE_KILL_FROM  FILETIME just before it was spawned
#   REPOSE_KILL_TO    FILETIME just after it was killed
#   REPOSE_KILL_SECS  this sweep's deadline, in seconds
#   REPOSE_KILL_TEST_FAULTS  tests only: pid=fault pairs, comma-separated; see Open-Listed
# A direct child counts only if it was created between FROM and TO, so a reused pid's
# children are never taken; a deeper process counts only if created no earlier than its parent.
# Each process is pinned by an open handle, so its pid cannot be reused, and is killed only when
# the pinned process's start time matches the listed creation time. A listed descendant that
# can't be checked (no creation time, or no handle) is uncertain: it is retried on every pass and
# keeps the answer from being STOPPED while it is still listed (Roger #112397). One with a creation
# time stays in the tree even when it exits, or its pid is reused, before it could be pinned, so
# its children are still found (Morticia #112701); only those made before it was known to be gone
# count, since its pid may be another process's by then, and that process is never killed.
# Processes are killed one tree level at a time, top first, each level only once the one above has
# exited.
# Prints exactly one line: STOPPED <n>, LEFT <pids>, or ERROR <reason>.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
try {
	$root = [int]$env:REPOSE_KILL_PID
	$from = [DateTime]::FromFileTimeUtc([long]$env:REPOSE_KILL_FROM)
	$to = [DateTime]::FromFileTimeUtc([long]$env:REPOSE_KILL_TO)
	$deadline = [DateTime]::UtcNow.AddSeconds([int]$env:REPOSE_KILL_SECS)
	$faults = @{}
	foreach ($pair in ("$env:REPOSE_KILL_TEST_FAULTS" -split ',' | Where-Object { $_ })) {
		$id, $fault = $pair -split '='
		$faults[[int]$id] = $fault
	}
	# A listed process by its id, pinned, with the start time of whatever holds that id now. Throws
	# when it can't be opened. A test's fault makes the open fail ('locked'), ends the process just
	# before it ('gone'), or moves the start time on by that many ms, as a reused id would.
	function Open-Listed([int]$id) {
		$fault = $faults[$id]
		if ($fault -eq 'gone') { Stop-Process -Id $id -Force }
		if ($fault -in 'locked', 'gone') { throw "$fault (test)" }
		$proc = [System.Diagnostics.Process]::GetProcessById($id)
		try {
			$null = $proc.Handle
			$start = $proc.StartTime.ToUniversalTime()
		} catch {
			$proc.Dispose()
			throw
		}
		if ($fault) { $start = $start.AddMilliseconds([int]$fault) }
		@{ Proc = $proc; Start = $start }
	}
	# The tree under the root, by "<id> <creation ticks>". Proc is the pinned process, or null when
	# it was never opened; Until is then the time its id was known to be free or reused.
	$tree = @{}
	$passes = 0
	while ($true) {
		$before = $tree.Count
		$uncertain = @{}
		$rows = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CreationDate)
		$listed = [DateTime]::UtcNow
		foreach ($lost in @($tree.Values | Where-Object { -not $_.Proc -and -not $_.Until })) {
			$row = $rows | Where-Object { [int]$_.ProcessId -eq $lost.Id } | Select-Object -First 1
			if ($null -eq $row -or $null -eq $row.CreationDate) {
				$lost.Until = $listed
			} elseif ($row.CreationDate.ToUniversalTime() -ne $lost.Born) {
				$lost.Until = $row.CreationDate.ToUniversalTime()
			}
		}
		$queue = New-Object System.Collections.Queue
		$queue.Enqueue(@{ Id = $root; Born = $from; Until = $to; Depth = 0 })
		foreach ($known in @($tree.Values)) { $queue.Enqueue($known) }
		while ($queue.Count -gt 0) {
			$parent = $queue.Dequeue()
			foreach ($row in $rows) {
				if ([int]$row.ParentProcessId -ne $parent.Id) { continue }
				$id = [int]$row.ProcessId
				if ($id -eq $root) { continue }
				if ($null -eq $row.CreationDate) {
					$uncertain[$id] = $parent.Depth + 1
					continue
				}
				$made = $row.CreationDate.ToUniversalTime()
				if ($made -lt $parent.Born) { continue }
				if ($parent.Until -and $made -gt $parent.Until) { continue }
				$key = "$id $($made.Ticks)"
				$entry = $tree[$key]
				if (-not $entry) {
					$entry = @{ Id = $id; Born = $made; Until = $null; Depth = $parent.Depth + 1 }
					$tree[$key] = $entry
					$queue.Enqueue($entry)
				}
				if ($entry.Proc) { continue }
				# Listed again as itself, so it was not gone: a listing can lack its creation time.
				$entry.Until = $null
				try {
					$open = Open-Listed $id
				} catch {
					$uncertain[$id] = $entry.Depth
					continue
				}
				if ([math]::Abs(($open.Start - $made).TotalMilliseconds) -gt 2) {
					$open.Proc.Dispose()
					$entry.Until = $open.Start
					continue
				}
				$entry.Proc = $open.Proc
			}
		}
		$alive = @($tree.Values | Where-Object { $_.Proc -and -not $_.Proc.HasExited })
		$settled = $alive.Count -eq 0 -and $uncertain.Count -eq 0 -and $tree.Count -eq $before
		if ($passes -gt 0 -and $settled) {
			"STOPPED $($tree.Count)"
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
		$levels = @($alive | ForEach-Object { $_.Depth }) + @($uncertain.Values)
		$top = ($levels | Measure-Object -Minimum).Minimum
		$now = @($alive | Where-Object { $_.Depth -eq $top } | ForEach-Object { $_.Proc })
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
