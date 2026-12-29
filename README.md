# repose

A fast, lightweight desktop viewer for many Git repositories at once, written in Rust. It brings
the parts of VS Code's Source Control view that matter when you keep sixty or more repositories
on one machine: a list of every repository with its branch and state, the changes in the selected
one, a commit history with the files each commit touched (linear, or with every branch's lanes
when you turn Lanes on), read-only diffs with syntax
highlighting, and staging and committing from the same window. It is not an editor and it is not
Electron.

Status: built with eframe/egui. `CHANGELOG.md` gives the current version and what each version
changed; the GitHub releases are the published ones. The specification is in
`docs/specs/2026-11-01-repose-v1/` and the project's aidd records (local only, under `.aidd/`).

## Prerequisites

- Windows 11 x64 for the first release. Nothing in the design blocks Linux or macOS later.
- Git 2.45 or later on `PATH`. repose drives the same `git` you already use, so hooks, ignore
  rules and config behave exactly as they do in the terminal. repose sets `GIT_NO_LAZY_FETCH` so
  a partial clone never fetches missing objects; a Git build without support for that variable
  would. 2.45 is the supported minimum, and repose is tested with 2.56.
- rustup, to build from source: it installs the exact Rust release `rust-toolchain.toml` pins
  (1.100.0) on the first build. Also Microsoft's C++ build tools (the MSVC linker
  and the Windows SDK, from the "Desktop development with C++" workload of Visual Studio or its
  Build Tools), which Rust's Windows target links with. No runtime is bundled or downloaded.
- For the gate scripts only: PowerShell 7 (`pwsh`), and cargo-audit installed per user with
  `cargo install cargo-audit --version 0.22.2 --locked`, matching CI. Running repose needs neither.
  Both tools are used by `.github/workflows/qc.yml`, which runs `scripts/qc.ps1 -SkipMeasure` on
  windows-latest for every push and pull request to main: the runner image has `pwsh` and
  rustup, and the workflow installs cargo-audit.

## Build, run and install

- After cloning, run `git config core.hooksPath scripts/smokestack/hooks` once. It turns on the
  leak guard: a pre-commit hook that refuses a commit whose staged changes look like a secret.
  The hooks are copies delivered by smokestack, and a clone does not set the path by itself.
- `pwsh scripts/qc.ps1` runs the full gate (the 300-line check, which counts every line including
  blank ones; the leak guard's self-test that smokestack delivers,
  `scripts/smokestack/check-leak-guard.sh`, under Git's bash; format, clippy, tests, cargo audit,
  release build and the notices check) and stages the release files in `target/dist`: `repose.exe`,
  `repose.exe.sha256`, `LICENSE`, `THIRD-PARTY-NOTICES.md` and `RUST-STD-COPYRIGHT.html`. Staging
  fails if `repose.exe` names a Visual C++ runtime DLL (`scripts/check-no-vc-runtime.ps1`), since a
  clean Windows install doesn't have one and the C runtime is linked into the exe. It then prints
  the executable size, startup time and idle memory as `MEASURE` lines, which are reported
  against targets and never fail the gate (`-SkipMeasure` skips the startup and memory runs).
  When every step passed, the tree is clean and you are on `main`, it also refreshes a per-user
  install's files with `scripts/refresh-install.ps1`, or says why it left them alone. Its last line is
  `QC_EXIT=<code>`.
- The gate remembers passes, never failures, in `target/gate-cache`. A step that passed with
  exactly the same inputs prints `CACHED` with the time of that pass instead of running again.
  This covers the leak guard's self-test, format, clippy, tests, the release build, the 300-line
  check, the notices check and the startup and idle measurements. The self-test's inputs are the
  delivered `scripts/smokestack` folder, the gate scripts, the Git version and the bash beside Git
  (its path and hash); with no such bash the step fails, never cached. The other inputs are
  the files under `crates`, the manifests, the
  lockfile, the tool configuration and the gate scripts, plus `assets/icon` for clippy, the tests
  and the release build, the three steps that compile the executable with its icon. They also include the Rust tool versions
  and the cargo environment variables, the Git version and a hash of the global and system Git
  configuration for the tests (the code under test runs Git with them), and the license inputs
  for the notices. The release build's inputs also include the commit and whether tracked files are
  edited, because the build stamps both into the executable, so a new commit always rebuilds. A
  cached release build also needs `target/release/repose.exe` to still be the executable that
  pass produced. Reused measurements are tied to the executable's bytes and the
  measurement script, and each one says when it was measured. The advisory audit and the release
  staging always run. `-NoCache` runs every step anyway. A step whose command cannot start (cargo
  missing from `PATH`, say) fails, like one that exits non-zero. `scripts/gate-cache-test.ps1`,
  run by every gate, checks the cache's hits and misses and that failure.
- A full uncached gate includes the idle memory run's 60-second sample. Give it at least 600
  seconds before calling it stuck. How long a run takes depends on the machine and on what is
  cached, so no timing here is a guarantee. On the development machine on 2026-11-08, the test
  step took 54 seconds on a warm build. Before the log tests built their 101 commits with one
  `git fast-import`, it took about 105. A command limit for `cargo test --workspace` should still
  sit well above a minute, and higher when the tests have to compile.
- To install, run `repose-setup.exe` from a release. It installs for your user only, with no
  administrator prompt, to `%LOCALAPPDATA%\Programs\repose`, adds a Start menu shortcut, and adds
  that folder to your user PATH when it isn't there already. It upgrades an earlier install in
  place and stops if repose is running. Uninstall it from Settings > Apps: that removes the files,
  the shortcut and the PATH entry it added, and leaves your settings in `%APPDATA%\repose`.
- From 2.4.0, each executable on a GitHub Release has a `.sha256` file beside it. With both in one
  folder, `sha256sum -c repose-setup.exe.sha256` in Git Bash prints `repose-setup.exe: OK` when the
  download is intact; `repose.exe.sha256` does the same for `repose.exe`.
- The installer's task for Explorer's right-click menu, checked by default, puts "Open in Repose"
  on the menu of a folder and of the empty space inside an open folder (not of a drive in This
  PC). On Windows 11 it is on the older, full menu: hold Shift and right-click, or choose "Show
  more options" where the first menu has it. Newer versions of Windows 11 can leave that entry
  out; where Settings > Personalization > Context menu has a "Show more options" switch, turning
  it on puts the entry back. On Windows 10 it should be on the menu itself, which hasn't been
  tested. It runs `repose.exe --select` on that folder, from the folder the installer used, so a
  `repose.exe` moved by hand needs the installer run again. Running the installer again with the
  task unchecked removes the item, and so does uninstalling.
- `pwsh scripts/build-installer.ps1` builds `target\installer\repose-setup.exe` from the staged
  files when a release is cut. It needs `REPOSE_ISCC` set to the Inno Setup 7.1.1 `ISCC.exe`;
  the gate itself does not.
- `repose` lists the repositories under the roots in `%APPDATA%\repose\config.toml` (created with
  defaults on first run), within its configured depth (3 folders by default) and skipping its
  exclude folders. Submodules are counted on their parent rather than listed as rows.
- Settings, beside Refresh in the repository list, edits the roots, the folder names to skip, the
  scan depth, the theme, the tray options, message suggestions and the editor and terminal
  commands, and saves them to the config file
  in use. Only the settings you changed are rewritten. Other keys, pins and the lines you didn't
  change stay as they are, and a changed setting keeps the comment lines above it. A changed
  setting's value is written fresh, though: a comment after it on the same line is dropped, and a
  changed list is written on one line, losing any comments inside it. A saved root that is
  missing now, such as an unplugged drive, is kept with a note. You can still edit config.toml by
  hand.
- Close to tray, in Settings, is off by default. With it on, closing the window keeps repose
  running in the notification area, where it goes on refreshing. Click its icon to reopen the
  window, or choose Quit from the icon's menu to end it. Start minimized to the tray, available
  while Close to tray is on, opens repose with only the icon.
- Keys: Up and Down move through the repositories, and typing letters jumps to the first name that
  starts with them. Enter opens the selected repository's folder in Explorer, Ctrl+F goes to Find a
  repository, and Ctrl+Enter in the message box commits.
- Stage stays off for a conflicted file while it still has conflict markers. If repose can't check
  the file, as with a binary one, Stage stays on and its hover text says so.
- Activity, beside Refresh and Settings, shows every listed repository at once, and repose opens
  on it when started outside any repository with no `--select`. An "All repositories" card shows
  how many are listed, and four more count those with uncommitted changes, ahead of or behind
  their upstream, and quiet for 60 days or more; choosing one of the four shows only those, and
  All repositories shows every one again. Below, each repository has a row of its commits per day
  over the last 30 days, read offline from local and saved remote-tracking branches. Choose a day
  or a repository name, by click or Enter, to open its History.
- Progress, beside Activity, shows how every listed repository has grown over 30 days, 90 days, a
  year or its whole life: all commits per week as one line with its 4-week average, and below it a
  row per repository with its lines of code, its commits and a mark for each version, or the same as
  a table that sorts by every column. Point at a week for its numbers. Click a mark for that version's
  day and the first entries of its changelog; when several versions share a day, each further click
  opens the next. Drag across a chart with the mouse to look at a part of the time, or focus a chart,
  mark the part with Shift+Left or Shift+Right and press Enter; Escape leads back.
- In Progress, lines are those of all text files on the main branch, blank ones included, with or
  without tests and documents; lock files, minified files and the folders `node_modules`, `vendor` and
  `dist` don't count. A version is the first day a new `X.Y.Z` stood in the root's `package.json`,
  `Cargo.toml`, `VERSION`, `*.csproj` or `Directory.Build.props`, or a tag `vX.Y.Z` or `X.Y.Z`. The
  main branch is `main`, else `master`, else the branch checked out. Histories are read offline; the
  counts and versions found, but no commit text or author, are kept in `progress` beside config.toml.
  You can delete that folder at any time; repose then reads everything again.
- The window follows the Windows app mode (Settings > Personalization > Colors), light or dark,
  and switches when you change it. To keep one theme, choose Dark or Light in Settings, or set
  `theme = "dark"` or `theme = "light"` in config.toml. The default is `theme = "system"`.
- Pin a repository from its row's menu (right-click or the Menu key) to keep it at the top of
  the list. A worktree row's menu pins its parent. Pins are saved as `pinned_repositories` in
  the config file in use, `--config` included. Only that key is rewritten, so your other keys and
  comments stay as they are. A pinned repository that isn't found stays saved, and returns pinned
  when it is.
- Ahead and behind counts come from the refs already on disk. repose reaches the network only
  when you click Fetch, Pull or Push, choose Check visibility, or press Suggest message. None of
  them asks for a sign-in. If a remote wants one, the fetch fails under "Fetch failed" with git's
  message, and you sign in from a terminal. After a fetch, that repository's line says "Fetched
  HH:MM".
- Suggest message is off until you choose Claude Code under Message suggestions in Settings
  (`suggest_messages = "claude"`). It needs Claude Code (`claude`) installed and signed in, which
  repose doesn't install or bundle. Pressing it sends the staged changes, and nothing else, to
  Claude Code, which runs with no tools in an empty folder. The name of every staged file is
  sent, and each file's whole diff follows in git's order until the next one would take the
  diffs and any recent subjects past 64 KiB; that file's diff and every later one are left out,
  whatever their size, and those files are named under the box. The suggestion fills an empty
  message, or asks before replacing yours, and nothing is committed until you press Commit.
- Match recent subjects, beside Message suggestions, is off until you check it
  (`suggest_style_hints = true`). With it on, Suggest message also sends the subject lines of
  the last 10 commits on the current branch, so the suggestion follows your style. It sends no
  commit bodies, authors, dates or branch name, and the subjects count inside the 64 KiB.

## Command-line flags

- `--config <path>`: read this config file instead of `%APPDATA%\repose\config.toml`.
- `--select <folder>`: open on the repository or worktree that holds this folder. When it isn't
  listed, because it is outside every root, deeper than `depth` or under an excluded folder, its
  folder is added to the roots (you can remove it again in Settings) and the status line says
  so; a repository that is a whole drive or share is not added, since every scan would then walk
  all of it. A folder inside a submodule opens its parent repository; a folder in no repository,
  or one whose `.git` repose can't read, opens nothing, and a notice across the top of the window
  says why until you dismiss it or select another repository. Without `--select`, starting from
  inside a listed repository selects that one, and starting anywhere else opens on Activity.
- `--view changes|history|files|branches`: open on this tab. Any other value, or none, is
  refused with a message naming the four, and repose exits with code 2.
- `--file <path>`: open this file's working-tree diff; `--inline` shows it inline.
- `--lanes`: start with branch lanes on in History, as the Lanes toggle would, for the session.
- `--open <path>`: open this file read-only as HEAD holds it.
- `--scale <factor>`: zoom on top of the desktop's scaling, from 0.5 to 4. Any other value is
  refused and repose exits with code 2.
- `--measure-startup [file]`: write the milliseconds to the first frame with repository rows into
  the file (default `repose-startup-ms.txt`), print them, then exit.
- `--measure-diff <file>`: once the open diff has loaded, write one tab-separated line to the
  file (`diff-loaded`, the repository, the path, the hunk count and the milliseconds since
  start), and keep running. The gate's idle memory sample uses it.
- `--measure-lanes <file>`: with `--select <repo> --view history`, turn lanes on and wait for the
  first page. Then take 60 idle frames to find the refresh interval, and turn the mouse wheel
  over History one row a frame, 50 rows down and 50 back up. Only frames in which the view
  moved are counted. The tab-separated file holds:
  - the first-page time, split into `git log` and layout;
  - the widest lane count;
  - how many wheel frames moved;
  - the frame intervals (from one `ui()` start to the next) and the CPU time inside `ui()`
    (p50, p95, max);
  - the missed frames, and whether the run passed.

  Any real key, button, wheel turn or pointer movement during the run ends it with a failed
  report. repose then exits, non-zero when the run failed or the file could not be written.
  The pass rule is in `crates/app/src/measure_lanes.rs`.

- `--help` or `-h`: print these flags and exit with code 0.

Only one repose runs for each config folder. Starting it again hands `--select`, `--view`, `--file`
with `--inline`, `--open` and `--lanes` to the running window, which comes forward, and the second
one exits with code 0. If it can't hand them over, it exits with code 2 and says why. The
`--measure-` runs always start their own.

Refusals and the help are written to stderr. The release build is a windowed program with no
console, so a refused value is also shown in a small window. To read the help from a terminal,
redirect it, for example `repose --help 2>&1 | Out-Host` in PowerShell.

## Layout

- `docs/specs/2026-11-01-repose-v1/`: technical specification, task order and decisions.
- `CONTEXT.md`: the domain glossary.
- `.aidd/`: specification, assertions, structure, roadmap and feature records (not tracked).
