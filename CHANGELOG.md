# Changelog

All notable changes to repose are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the version follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.6.0] - 2026-12-28

### Known at release

- repose's code audits were last run on 2026-11-22 and not again for this release. Its commits were
  reviewed one by one.
- This version's installer had not been run on any machine when it was published. Its setup script is
  unchanged from 2.3.0, whose installer was installed by hand on a Windows 11 PC.
- In Progress, dragging across a chart to look at a part of the time was tested only by repose's own
  tests, not yet with a real mouse. Marking the part with Shift+Left or Shift+Right and Enter is a way
  of its own, without the mouse.
- In Progress, the lines of code of a repository can be slightly off where a file changed between text
  and binary at some time, because git gives no numbers for the binary side.
- Progress has no zoom by touch: a finger scrolls.
- In a few rare cases Cancel can miss git or a program that git started. Then the commit can still
  land, although you canceled it. The cases are listed in `crates/core/src/git/kill_windows.rs`; none
  has been seen in use.
- In one extremely unlikely case Cancel could stop a program that has nothing to do with the commit.
  It is in the same list, and hasn't been seen in use either.

### Added

- **Progress**, a new screen beside Activity, shows how all your repositories have grown: the commits
  of all of them per week as a line with its 4-week average, and below it one row per repository with
  its lines of code, its commits and a mark for every version, over 30 days, 90 days, a year or
  everything. Tests and documents can be left out of the lines. Sort by size or growth, or see it all
  as a table. Point at a week for its numbers, drag across a chart to look at a part of the time, and
  click a mark to see when that version came and what its changelog says; when several versions share
  a day, each further click opens the next. repose reads the histories offline and keeps the counts in
  `progress` beside your `config.toml`. When it can go on from there, it reads only new commits;
  otherwise it reads that history again.

### Changed

- The hint in "Find a repository" says "name…" instead of "name or path…", because the box finds names
  only.
- repose's words are in American English: "Commit canceled", "Start minimized to the tray", and the
  same spelling in the README and the notices.
- repose is built with egui 0.38, notify 9, two-face 0.5 and the current similar and serde. COBOL
  and CUE files now have syntax colors, Rust's `async` and `await` are colored as keywords, and in
  a CSV file each column has its own color, text in quotes included.
- When very many files change at once, repose now reads every repository again instead of missing
  some of the changes: once right away, then at most once every 10 seconds until it's over.

### Fixed

- Enter in Activity opens the repository you moved to with the keyboard. Before, it opened the one under
  the pointer if the pointer rested on the grid.

## [2.5.0] - 2026-12-26

### Known at release

- repose's code audits were last run on 2026-11-22, and were not run again for the 12 commits in
  this release. It was accepted on its full gate and code reviews.
- This installer had not been run on any machine when it was published. Its setup script is
  unchanged from 2.3.0, whose installer was installed by hand on a Windows 11 PC.
- Cancel can still miss a program in a few rare cases, and in one extremely unlikely case it could
  stop a program that has nothing to do with the commit. All are listed in
  `crates/core/src/git/kill_windows.rs`. None has been seen in use.

### Changed

- When repose is asked to open a folder and cannot, the reason is now in a notice across the top of
  the window, not in the small grey text under the search box. The notice stays until you dismiss it
  or select another repository, and a scan does not clear it.

### Fixed

- Cancel now also stops a program a hook started when the one that started it ended just before
  repose reached it. Before, repose could say that everything had stopped while that program was
  still running.
- A push repose refuses, a commit message file it cannot write and a file size it cannot read are no
  longer reported as "git could not start". A disabled Push button and a refused push now give a
  branch that is behind its upstream the same reason.
- One press of Up or Down in the Branches tab moves one row. Before, it moved two, so every other
  branch could not be reached with the arrows. They also stop at the first and last branch now.

## [2.4.0] - 2026-12-23

### Added

- Each release now has a `.sha256` file beside `repose.exe` and `repose-setup.exe`, so you can
  check a download with `sha256sum -c`.
- Dependabot opens weekly pull requests for the Rust crates and the GitHub Actions the repository
  uses. Nothing is merged automatically.

### Changed

- The gate checks file lengths before it formats, lints, tests or builds, so a file over 300 lines
  is reported at the start of a run instead of after the release build.

### Fixed

- Moving keyboard focus with Tab, Shift+Tab or the arrow keys scrolls the row or control it reaches
  fully into view. Before, focus could land on something scrolled out of sight. This covers the
  repository list, the Changes, History, Files and Branches tabs, the Activity grid and Settings.
  The list moves only when focus does, so the wheel still scrolls it freely.
- The focus outline in the Activity grid is drawn whole. On a repository's name it was missing its
  left edge, and on the last row most of its bottom edge.
- Refresh stops an Activity walk left over from before it: a repository whose history isn't being
  read yet is skipped, so the old walk no longer holds up the repository status checks. Activity
  is read again once they finish.

### Known at release

- repose's code audits were last run on 2026-11-22, and were not run again for the 12 commits in
  this release. It was accepted on its full gate and code reviews.
- This installer had not been run on any machine when it was published. Its setup script is
  unchanged from 2.3.0, whose installer was installed by hand on a Windows 11 PC.

## [2.3.0] - 2026-12-22

### Added

- Activity's loading glyphs can be paused. While they fall with Windows' animation effects on, a
  "Pause motion" button at the right end of the screen's title holds them still, and "Play
  motion" lets them fall on; time spent paused does not count toward their 30-second limit. The
  choice lasts until repose closes. Pausing during the closing fade, or the last read arriving
  while paused, shows the finished grid at once.
- A changed file can be staged, unstaged or discarded from its row's menu, which the Menu key
  opens on a focused row, so the keyboard reaches them without opening the file's diff. The menu
  follows the row's own buttons: Stage waits while a conflicted file still holds conflict
  markers, a discard git would refuse is not offered, and while another write runs these items
  are disabled with why while Open and the copy items still work.
- `--select` takes any folder and opens on the repository or worktree that holds it, at start-up
  or handed to a running repose. A repository repose doesn't list, because it is outside every
  root, deeper than `depth` or under an excluded folder, has its folder added to the roots, saved
  as Settings saves them, and the status line says so; one that is a whole drive or share is
  not added, since every scan would then walk all of it. A folder inside a submodule opens its
  parent repository; a folder in no repository, or whose `.git` repose can't read, opens nothing,
  and the status line says why. If saving the new root fails, nothing changes but the status
  line.
- "Open in Repose" on Explorer's right-click menu, for a folder and for the empty space inside an
  open folder. The installer adds it for your user, with no administrator prompt, through a task
  that is checked by default, and removing the task or uninstalling takes it away. On Windows 11
  it is on the older, full menu, which opens with Shift + right-click or "Show more options", and
  not on the short menu that opens first. Choosing it runs `--select` on that folder, so a
  running repose comes forward and opens it. A drive or share root passed this way, such as
  `D:\`, now reaches `--select` as the root rather than as a folder ending in a stray quote.

### Fixed

- Cancel during a commit hook stops git before the hook. Before, the hook could be stopped first
  and report success, so a commit cancelled during its pre-commit hook could still land. If git
  doesn't stop within 2 seconds, Cancel leaves the hook alone. When Cancel can't confirm that git
  and its hooks stopped, it says they may still be running. If repose also can't see that the
  commit landed, it reports the outcome as unknown, not as cancelled, since git may still finish.
  Before, it could say they were still running when nothing was. On Windows the check runs through
  Windows PowerShell; where that can't run, a Cancel that had to stop a running git can't be
  confirmed.
- Two launches that hand off to the running repose at nearly the same moment both reach it.
  Before, the second launch's request replaced the first's if the window hadn't read it yet, and
  one written while the window was reading could be cleared unread.
- `--file` and `--open` open only on the repository they were asked for. Before, a later launch
  that selected another repository could have the earlier launch's file open there instead.
  Asked for with a `--select` outside every root, they now wait for the scan that adds its root.
- After Cancel in the discard confirmation, keyboard focus now stays on the row or button that
  opened it. Before, it came back for a moment and was then lost.
- A repository at the root of a drive or share, such as E:\ itself, now reads, stages and commits
  like any other. Before, its row said a folder above it had a semicolon in its name and repose
  ran no git there.
- The README now describes which diffs Suggest message leaves out over 64 KiB. It said the
  larger files' diffs were left out; in fact diffs go in git's order until the next would exceed
  the remaining budget, and that one and every later one are left out, whatever their size.
- The Activity screen fits a 1440x900 window at 150% scale. The filter cards keep each word and
  count whole, the day labels above the grid no longer run together (when the columns are too
  narrow for all thirty, only as many show as fit, always including today's), and the grid's
  header and first row show without scrolling. A row's name and branch now stop short of its
  change and ahead/behind badges, and on the narrowest grids the rows leave those badges out;
  the list rows and the cards above still show the counts.
- A count of one now takes the singular. The Activity screen says "1 repository"; a repository
  row's pill, hover text and screen-reader name say "1 conflict", not "1 conflicts"; and its
  hover text says "1 submodule".
- A screen reader now hears failures and notices as they appear, with the reason: a pane that
  cannot be read, a file too large to show or diff, a failed status read, fetch, pull, push or
  commit (with git's message, said once), a leftover lock file, a hook's warning, a settings error
  and Suggest's note about left-out files. Before, most were silent and the rest said only their
  heading, such as "Pull failed".
- The Activity grid does less work on each repaint. Each row now holds only the name, branch,
  path and counts it draws, where before it copied the repository's whole file list and
  worktrees, and the thirty day names are worked out once per repaint instead of once per cell.
  Row and cell names for screen readers read as before.
- Activity now starts its fresh commit-history reads once the status pass has finished, at
  start-up and on Refresh. Before, its four history reads started alongside the status reads and
  could hold half of git's eight read slots while the statuses were still being read.
- When every repository that matches the Activity filter is quiet and folded into the row under
  the grid, the empty grid now says "Quiet repositories are folded." Before, it said "No
  repository matches." above the very row that listed them, and a screen reader heard the same.
- Turning "Close to tray" off and on again no longer leaves the new tray icon unresponsive. Before,
  clicking it did nothing and its menu's Open repose and Quit did nothing either, until repose was
  restarted.

### Security

- `tray-icon` is now 0.28 (from 0.26), which moves the lockfile's `glib` from 0.18.5 to 0.22.11,
  outside the range of GHSA-wrw7-89jp-8q8g (RUSTSEC-2024-0429). repose for Windows never contained
  `glib`; only a Linux build of the tray icon uses it.

### Known limitations

- On Windows, Cancel can say git stopped while something it started is still running. Examples are
  a process that starts just as Cancel finishes checking, one whose own parent exited before the
  check, and processes hidden by a change to the system clock. After a clock change that can be git
  itself, so check History if a cancelled commit matters.
- "Open in Repose" hasn't been tested on Windows 10.

### Development

- The shared gate scripts are at smokestack 1.3.13, through 1.3.12. The hooks are delivered copies;
  repose's own gate, `scripts/qc.ps1`, is unchanged by them.

### Known at release

- repose's code audits were last run on 2026-11-22, and were not run again for the 54 commits in
  this release. It was accepted on its full gate and code reviews.
- This installer has not been tested on a clean Windows machine. On one Windows 11 PC, the build
  before this one was installed, checked, uninstalled and reinstalled by hand, and this one was
  then installed over it and its tray icon checked.

## [2.2.0] - 2026-12-19

### Added

- The build line at the bottom right of the window is a link to repose's project page,
  https://beazley.org/projects/repose/, which links on to the repository. It looks as before until
  the pointer is over it, then brightens and underlines, with the address as its tooltip. A click,
  or Enter or Space once Tab reaches it, opens that page in your browser. Tab reaches it after
  everything above it. The address is fixed in repose, never read from a repository or settings.

### Changed

- The installer's publisher link, shown for repose in Settings > Apps, opens repose's
  page at https://beazley.org/projects/repose/, which links on to the repository. The support
  link still opens the repository's issues.
- The word highlights in a diff come from similar 3.2.1, up from 2.7.0. The same words
  are marked as before, within the same 20 ms limit, and THIRD-PARTY-NOTICES.md lists the new
  version under its Apache-2.0 licence.

### Fixed

- A linked worktree whose folder has been deleted no longer shows two raw git failures
  with "os error 267". Its row reads "missing" in amber, in place of "error", and its detail
  says "This worktree's folder no longer exists. Refresh to remove it from the list." Its menu
  keeps Copy path and turns off what needs the folder, saying why, and repose runs no git for
  it. Refresh drops the row and selects its main repository. A main repository whose folder is
  gone still shows "error", now with "This folder no longer exists. Refresh to remove it from
  the list." and no remotes line. A folder whose drive or network share can't be found says so
  instead. Whether a folder is gone is read from the disk, not from git's error text.
- git started by repose acts only on the repository in the row's own folder. A folder
  that has lost its `.git` shows "This folder is no longer a git repository. Refresh to remove it
  from the list.", with no counts from before, and no git runs for it. A `.git` folder without a
  HEAD fails instead of reaching a repository around the folder, so Stage all and Commit can no
  longer change that outer repository. Starting repose with GIT_DIR or another setting that
  points git at a repository, as a hook or a shell can, no longer sends every row there, nor the
  terminal and editor repose opens. Where a folder above a repository has a semicolon in its
  name, git can't be kept below it, so repose runs no git there and says why.
- Staging, unstaging, discarding, committing, fetching, pulling and pushing no longer
  pass repose's literal-pathspec setting to the hooks git runs, so a hook that runs
  `git check-ignore` or a similar command works from repose as it does from a terminal. A commit
  in a repository with smokestack's pre-commit hook had failed with "pathspec magic not supported
  by this command: literal". Each path repose hands git is still matched as written, including
  when repose itself was started with a case-insensitive or glob pathspec setting.
- In the dark theme, the D and C letters of deleted and conflicted files are readable on
  a selected row. The danger colour is a shade lighter (#f18383, from #f07878), which brings it to
  4.63:1 on the selected fill, where it was 4.26:1, under the 4.5:1 needed for 13 px text.
- An Activity filter card that has keyboard focus now shows the same one-pixel accent
  outline as a focused row, so you can see which card Enter or Space will press. A card that is
  lit and focused shows both.
- An empty Activity grid, with no repositories listed or a filter that matches none,
  now tells a screen reader what it shows ("No repositories listed yet." or "No repository
  matches.") and shows a focus ring when Tab lands on it, instead of being a silent, unmarked stop.
- Activity's day cells no longer show their commit count by shade alone, which was too
  close to tell apart. Each cell with commits carries one to four small marks, for 1–3, 4–7, 8–15
  and 16 or more commits, in an ink that reads clearly on its shade. Days with commits have a
  green outline, and empty days keep their faint one. The legend under the grid shows the same
  marks and outlines.
- repose's own icon no longer carries the date and time it was drawn. The window icon
  and the icon compiled into repose.exe had ImageMagick's creation and change times written into
  them; both are now redrawn without any text or time data, and look the same.
- The 256-pixel image in repose.exe's icon is stored as a compressed PNG rather than an
  uncompressed bitmap, as Windows allows at that size. The icon file shrinks from 306 KB to 75 KB,
  and the smaller sizes are unchanged.
- THIRD-PARTY-NOTICES.md now carries Ubuntu Light's own copyright line, "Copyright 2011
  Canonical Ltd. Licensed under the Ubuntu Font Licence 1.0", read from the font repose embeds and
  printed above the font's licence text. The notices generator fails if the font stops carrying
  it. Notices already attached to published releases are unchanged.

### Security

- url moves to 2.5.9, which fixes RUSTSEC-2026-0592, a stack overflow in
  `Url::origin()` on nested `blob:` URLs. repose never reached it: url comes in only through the
  webbrowser crate behind Open remote page, which calls `Url::parse` and not `origin()`.
  form_urlencoded moves to 1.2.3 with it, since url 2.5.9 requires that.
- serde_json moves to 1.0.157, which fixes RUSTSEC-2026-0649 (deserializing `RawValue`
  from a map skips JSON validation) and RUSTSEC-2026-0650 (a stack overflow parsing `Value` from
  untrusted input). repose is not known to reach either: serde_json comes in only through syntect,
  which reads the settings of the syntax and theme sets built into repose, never JSON from a
  repository or the user.

### Development

- The gate's notices step now keys on `scripts/font-copyright.ps1`, the helper the notices
  generator loads, so editing that helper reruns the check instead of replaying a cached pass.
  The gate's self-test now also finds helpers the generator loads from its own folder, and fails
  if the notices step leaves one out.
- The sign-in tests no longer write to the developer's global git config. Git Credential
  Manager probed each test's local listener and saved a
  `credential.http://127.0.0.1:<port>.provider` entry, two per run, which piled up and made the
  gate's test step miss its cache on every run.
  The tests now name the provider in their own repositories, so GCM still refuses to prompt but
  saves nothing, and each test checks that no entry was saved for its port.
- The gate's leak guard self-test passes when `qc.ps1` runs from a plain Windows
  terminal, not only from a Git Bash session. It runs Git's own bash, which found no `dirname` and
  failed the gate, because that terminal's PATH holds only Git's `cmd` folder. The step now puts
  the bash's own folder first on PATH, and the gate's self-test checks that it does.
- `rust-toolchain.toml` pins Rust 1.100.0 instead of "stable", so the local gate and
  GitHub's runner build, format and lint with the same release. The runner had moved to 1.100.0 on
  its own and failed 2.1.0's run. Two `let` chains are rewrapped by the newer rustfmt, and
  THIRD-PARTY-NOTICES.md is regenerated under the pin.
- Nine source files that were within four lines of the gate's 300-line limit are split,
  each now 280 lines or fewer, so the next edit to any of them doesn't fail the gate. Their code
  moves unchanged into new files beside them: the Activity grid's row helpers, the row menu's
  actions, the detail header's path and remotes lines, the Verb list, startup, the settings form,
  the repository list's keys, and the merge and diff state tests. The app is unchanged.
- Three more files that had crept to within eight lines of that limit are split the same
  way: the application state moves out of the state module, the History pane's background reads
  move beside it, and a Changes row moves into its own file. The app is unchanged.
- The refresh test no longer fails now and then when the detail header's read of the
  remote lands during it. It still fails if a refresh sends a new diff, and its test repository
  pins `core.autocrlf` off. The diff highlighter's colour field is spelled the way the theme
  spells it.
- The shared gate scripts under `scripts/smokestack/` are at smokestack 0.8.0. The delivery adds a
  pre-push hook and the aidd-history, force-push and screenshot guards beside the leak guard, and
  updates the leak guard's self-test.
- The leak guard and its self-test are at smokestack 1.0.7. Its private tier now warns about a
  private name instead of refusing the commit, through the new `leak-guard-private.sh` (1.0.6),
  and it runs under bash 3.2, which macOS ships, without stopping on an empty pattern list (1.0.7).
- Smokestack 1.0.8 makes the leak guard self-test report which test process left missing or
  incomplete results and include its exit status in the failure output.
- Later deliveries bring the shared gate scripts to smokestack 1.3.10 (1.1.2, 1.1.4, 1.1.11,
  1.1.16 and 1.3.6 on the way). The hooks and guards are delivered copies; repose's own gate,
  `scripts/qc.ps1`, is unchanged by them.
- Three of 2.1.0's known gate gaps are closed:
  - Clippy, the tests and the release build run with `--locked`, so a lockfile that doesn't match
    the manifests fails the gate instead of being rewritten.
  - Those three steps' cache keys include `assets/icon`, which the build embeds, and the gate's
    self-test checks that they keep it.
  - The leak guard's self-test, about 55 seconds, is cached on the delivered scripts, the gate
    scripts, the Git version and the bash that runs it. With no bash beside Git it fails instead
    of reporting a cached pass.
- The technical spec and task order describe 2.1.0. The technical spec's allowed verbs now
  include pull and push with their exact arguments and no-prompt settings, its hooks include the
  pre-push and its three guards, and its test cache key includes a hash of the global and system
  git config. The task order says v1.6 to v2.1 are implemented on main, with 2.1.0 the release
  candidate. The app is unchanged.

### Known at release

- repose's code audits were last run on 2026-11-22, before the 57 commits in this release, and
  were not run again for it. The release was accepted on its full gate, its two code reviews, and
  an install, upgrade and uninstall test on a clean Windows machine.

## [2.1.0] - 2026-11-21

### Added

- Match recent subjects, beside Message suggestions in Settings, lets Suggest message follow the
  repository's own commit style. With it on, the request also carries the subject lines of the
  last 10 commits on the current branch, newest first. It sends no bodies, authors, dates,
  hashes or branch name, and a repository with no commits adds none. It's off by default, it's
  its own setting (`suggest_style_hints`), and it can be ticked only once Claude Code is picked.
  The subjects go before the diff and count inside the 64 KiB, so the cap still holds.

### Known limitations

These come from the full audit run before release. The first four are in the app and were already
in 1.5.0. The fixes are planned for 2.1.1, before work on repose pauses.

- Activity's filter cards show no keyboard focus.
- An empty Activity grid takes keyboard focus without a label.
- The Activity heat map's shades are too close to tell apart at 3:1 contrast. While the loading
  glyphs play, the cells are briefly fainter still.
- In the dark theme, the D (deleted) and C (conflicted) letters fail AA contrast on a selected row.
- For developers, not in the app: the gate builds and tests without `--locked`; the release,
  clippy and test cache keys leave out `assets/icon`; the leak-guard self-test isn't cached; and
  nine source files sit within five lines of the 300-line limit.
- Six of the 33 applicable audits aren't current for this release: data architecture, hygiene,
  logic and tech debt didn't finish, and feasibility and Lighthouse couldn't run.

## [2.0.3] - 2026-11-19

### Added

- Suggest message, in the commit box, asks the installed Claude Code for a commit message for
  the staged changes. It is off until you choose Claude Code under Message suggestions in
  Settings, and it sends nothing until you press it. Only the staged diff is sent, with every
  staged path listed; over 64 KiB the larger files' diffs are left out and named under the box.
- Claude Code runs in an empty temporary folder with no tools, MCP servers, hooks, plugins or
  saved session, under its own sign-in. repose never reads, stores or shows a key and doesn't
  bundle Claude Code. A missing or signed-out `claude`, a timeout or an error shows its reason
  under the box, and Cancel stops a suggestion that is running.
- A suggestion fills an empty message at once. Over a message you typed, it asks whether to
  replace yours. Nothing is committed until you press Commit.

## [2.0.2] - 2026-11-19

### Added

- Check visibility, in a repository row's menu, asks GitHub whether origin is public or private.
  The answer shows under the remotes in the repository header as "Visibility: Public",
  "Private" or "Unknown", with the time it was read in its tooltip. It is kept for the session
  per remote URL and read again only when you choose Check visibility again. Refresh keeps it.
- The check uses the installed GitHub CLI (`gh`) and its own sign-in, with no prompt and no
  update check. repose never reads, stores or shows a token. Only github.com remotes (https or
  `git@github.com:`) are asked. Any other origin, a missing or signed-out `gh`, a network failure
  or a repository GitHub can't find shows Unknown, with the reason in the tooltip.

## [2.0.1] - 2026-11-19

### Added

- Pull and Push, on request. They sit beside Fetch in the History header and in a repository
  row's menu, and run only when clicked. One fetch, pull or push runs per repository at a time,
  the row shows which one is running, and Cancel stops it.
- Pull only fast-forwards. A branch with local commits that its upstream doesn't have is refused,
  and the branch, index and working tree stay as they were, so a pull never starts a merge or a
  rebase. Like Fetch, it still brings in the remote's new refs first. Pull is off while tracked
  files have uncommitted changes. Untracked files alone don't hold it.
- Push sends only the checked-out branch to the upstream it already tracks, named explicitly, so
  a configured push refspec, push remote or mirror setting can't send anything else. It never
  forces, never pushes tags, and never creates a remote branch. The server takes it only while
  its branch still holds the commit repose last fetched, so a branch deleted or moved on the
  server since then is refused, not recreated or overwritten. Pull and Push are both off when
  the branch has no upstream, or when its upstream branch is gone from the remote, and Push is
  off while the branch is behind its upstream.
- A sign-in request, a diverged branch or a rejected push shows git's own message under
  "Pull failed" or "Push failed". Neither opens a sign-in window or a prompt. If Cancel stops a
  pull mid-checkout and git leaves its lock file, the message names it, as a failed commit does.

## [1.9.2] - 2026-11-18

### Changed

- Activity's loading glyphs no longer sit in boxes. While history is first read, each glyph
  stands on its own, with no fill or outline behind it, and the day boxes fade in as the glyphs
  fade out once the last row has loaded.
- The falling glyphs now leave dark gaps instead of filling every cell. Each column's bright head
  and trail still fall; off the trail only about 3 cells in 10 show a dim glyph at a time, and
  which ones changes every few cycles.

## [1.9.1] - 2026-11-17

### Changed

- The build line at the bottom of the window now reads like Summon's:
  `repose v1.9.1 cb72b8a · build 3f2a9c01de · 2026-11-17 12:21:04 CST`. The version carries a
  `v`, and the commit follows it directly. The new build id is a short fingerprint of everything
  the executable is built from, meant to tell builds of different content apart even at the same
  commit. The build time now has seconds and is shown in your local zone: by its abbreviation for
  the main North American zones and Hawaii, and as an offset such as `UTC+01:00` elsewhere. Until
  the first scan has read the zone, or when it can't be read, the time is shown in UTC and says so.

## [1.8.1] - 2026-11-16

### Fixed

- Activity's days are local from the first frame. Before, until the first scan finished, the grid
  counted from the UTC date, so in the evening west of UTC it ended on tomorrow and then jumped a
  column. repose now reads the clock offset alongside its first walk of the roots and has it
  before any row appears. If that read fails, Activity settles on UTC when the scan ends, as the
  clocks already do.

## [1.7.1] - 2026-11-16

### Changed

- While Activity first reads each repository's history, its day cells show falling glyphs, digits
  and half-width katakana in the accent green, instead of empty boxes. Rows that finish early keep
  theirs, including repositories with no recent commits, and once the last row has loaded every
  glyph fades into its day's box together, in about a third of a second. A failed row shows plain
  boxes, and a later refresh shows none. With Windows animation effects off, and until repose has
  read that setting, the glyphs stand still and the boxes appear at once; after 30 seconds of
  loading they stand still too. The katakana come from Windows' Yu Gothic, which repose reads in
  the background when the glyphs first appear; until then, or without it, the glyphs are digits.

## [1.6.2] - 2026-11-16

### Changed

- A submodule's line in Files no longer suggests opening it as its own repository, which repose
  can't do: it counts submodules on the repository's row and doesn't list them. Its hover text now
  says so and points to the repository's right-click actions (Open folder in Explorer, Open in VS
  Code, Open a terminal here), and a screen reader names the line as a submodule.

## [1.6.1] - 2026-11-16

### Added

- Close to tray, in Settings under Window, off by default. With it on, closing the window (the
  title bar or Alt+F4) keeps repose running in the notification area, still watching and
  refreshing your repositories. Click its icon to reopen the window where it was. The icon's menu
  has Open repose and Quit. Quit asks first if a commit message is unsaved, as closing always
  has. The first close to tray says once, in repose's own window, where it went. With the option
  off, closing still ends repose and no icon is shown.
- Start minimised to the tray, available while Close to tray is on: repose opens with only its
  icon, no window. It adds no autostart.
- One repose at a time for each config folder. Launching it again hands what that launch asked
  for (`--select`, a `--view` it was given, `--file` with `--inline`, `--open` and `--lanes`) to
  the running repose, which comes to the front and acts on it as a fresh start would. If the
  hand-off can't be written, the launch exits with code 2 and says why. The startup measurements
  always run on their own.

### Changed

- Stage on a file in Merge Changes waits until its conflict markers are gone. While the working
  copy still holds a `<<<<<<<` or `>>>>>>>` line, Stage is disabled and its hover text says to
  resolve them in your editor first (with Open). A lone `=======` doesn't count, since it's also a
  Markdown or reStructuredText heading underline. Once the markers are removed, the next refresh
  enables Stage and it stages exactly as before. A binary or unreadable file can't be checked, so
  Stage stays enabled for it, with hover text that says so. Before, Stage recorded the file with
  its markers as the resolution.

### Fixed

- A disabled action on a change row shows its own reason on hover. The row's path tooltip used to
  cover it, so the reason a Discard was refused never appeared.

## [1.5.0] - 2026-11-12

### Added

- A per-user installer, `repose-setup.exe`. It installs for your user only, with no administrator
  prompt, to `%LOCALAPPDATA%\Programs\repose`, where earlier versions were copied, so it upgrades
  them in place. It adds a Start menu shortcut with the program icon, an entry in Settings > Apps
  to uninstall it, and the folder to your user PATH when it isn't there already. It stops if
  repose is running. Uninstalling removes the files, the shortcut and only a PATH entry the
  installer added itself, and leaves your settings. `scripts/build-installer.ps1` builds it with
  Inno Setup 7.1.1 when a release is cut; the gate doesn't need Inno Setup.

### Fixed

- repose now starts on a Windows install that lacks the Visual C++ runtime. Every earlier release
  needed `VCRUNTIME140.dll` and stopped with "The code execution cannot proceed" on a clean
  machine. The C runtime is now linked into `repose.exe`, so nothing else has to be installed.

### Changed

- `scripts/install-user.ps1` is gone; the installer replaces it. A green gate on a clean `main`
  still refreshes an installed copy's files, now through `scripts/refresh-install.ps1`, which only
  copies over an existing install and never changes the user PATH.
- The gate now fails if the staged `repose.exe` names a Visual C++ runtime DLL (`vcruntime*`,
  `msvcp*` or `api-ms-win-crt-*`), through `scripts/check-no-vc-runtime.ps1`, so a build that
  would not start on a clean Windows install can't be staged. Its cached Rust steps are also keyed
  on `.cargo`, so a change to the build flags there is never served from an older cached pass.

- Activity has an "All repositories" card first in its row, with the number of listed
  repositories. It is lit while no filter is on, and selecting it brings back every repository
  after one of the four filter cards. It replaces the "Showing" line and its Clear button, which
  appeared only once a filter was on. Selecting a filter card again still clears it.

## [1.4.0] - 2026-11-11

### Added

- Activity, beside Refresh and Settings in the repository list, shows every listed repository at
  once, and repose opens on it when started with no repository named and outside any repository.
  Four tiles count the repositories with uncommitted changes, ahead of their upstream, behind it,
  and quiet for 60 days or more; choosing a tile shows only those, and Clear or choosing it again
  shows all. Below them, each repository has a row of its commits per day over the last 30 days,
  newest activity first, in five shades with a legend that names each step. Commits are counted
  once each from local and saved remote-tracking branches, on the day they were made in local
  time, read offline with no fetch. Repositories with no commit in those days fold into one row
  that opens into the grid. A repository whose history is too long to read in full says so, and
  its days read "at least" the count. Every row name and day has a tooltip and an accessible
  name; the grid is one Tab stop, the arrow keys, Home and End move within it, and Enter or a
  click opens that repository's History.
- repose has its own icon: a branch mark in the accent colour on a dark rounded tile. The
  executable carries it, so Explorer, the taskbar, Alt+Tab and the Start menu show it, and the
  window's title bar shows it too. Before, Windows showed its generic program icon.

### Changed

- The gate's leak-guard self-test is now the one smokestack delivers with the guard,
  `scripts/smokestack/check-leak-guard.sh` with its cases and setup, run under Git's own bash.
  repose's own `scripts/check-leak-guard.sh` is removed. The delivered test covers far more
  cases than the five repose's copy had, and it is kept in step with the guard by smokestack.

## [1.3.0] - 2026-11-11

### Added

- Settings, beside Refresh in the repository list, edits the roots, the folder names to skip,
  the scan depth, the theme and the editor and terminal commands without opening config.toml.
  A newly added root that does not exist, a name with a slash, or a command that is not a
  program name or absolute path is marked under its box, and Save waits until each is fixed. A
  root already in the config that is missing now (an unplugged drive) is only noted and kept.
  Save also waits while a New box holds text that was never added. Save rewrites only the
  settings that changed, keeping the other lines and their comments, pins and any key repose
  does not know. A changed setting keeps the comment lines above it, but its value is written
  fresh: a comment after the old value on the same line is dropped, and a changed list is
  written on one line. The changes then apply at once: the theme switches and new roots are scanned
  without a restart. A depth outside 1 to 8 that the file already held is kept unless changed.
  Cancel or Escape drops the edits; a click outside the screen does nothing.

### Fixed

- A worktree is listed under its repository when the root is written another way than git
  writes the folder, such as an 8.3 short name or a path through a junction. Before, it got a row
  of its own, and a change to its index refreshed the main repository's row instead of its own.
- With Lanes on, the current branch's line runs straight down its own lane to the first commit.
  Before, when a branch forked from an early commit that main later moved on from, main bent into
  that branch's lane on the way down, so the early commits read as the branch's. Now the branch
  keeps its own lane and joins main at the commit it forked from.
- A configured root that doesn't exist, such as an unplugged drive, is named once in the list's
  status line, as not found. Before, it was named a second time as "Not watching <path>: Input
  watch path is neither a file nor a directory", the file watcher's own error. A root that exists
  but can't be watched is still reported, in plain words: "Windows refused a watch on it; the
  60 s timer refreshes it".

### Development

- The status-line width test no longer depends on which folders exist on the machine running
  it. On the CI runner, where none of the default roots exist, every case carried "6 roots not
  found" and wrapped, so the first push gate on 1.2.0 failed (run 42903300911) while the gate on
  the development machine passed. The app itself is unchanged.
- The gate runs every test binary even after one fails (`cargo test --workspace
  --no-fail-fast`), so a red gate names every failing test at once; the step still fails. The
  cancel test now says why when a commit ends before its hook's child appears, instead of
  waiting out its 20 seconds, after the second CI run (42907194932) failed there with no reason.
- The tests' repositories carry their own committer identity. repose runs git with the
  machine's global config, and the CI runner has no identity there, so eight tests that commit
  were refused with "Author identity unknown" (run 42920036918). The same run's other two
  failures were the worktree fix above: the runner's temp folder is a short name.
- The shared gate scripts under `scripts/smokestack/` are at smokestack 0.7.3: the 0.7.2 and
  0.7.3 deliveries add the leak guard's self-test there, its entry script
  `scripts/smokestack/check-leak-guard.sh` with its cases, binary cases and setup, and 0.7.3
  makes the self-test check the refusal of an unreadable staged file on Linux git without
  depending on the machine's own git settings. repose's gate still runs its own
  `scripts/check-leak-guard.sh`; moving it to the delivered entry script is later work.

### Known limitations

- Changes, History and Files still lay out every row, not only the rows on screen. At 5,000
  rows a frame takes 11.5 to 20.9 ms (median), and up to 30 ms in Files, as measured for 1.2.0.
  Drawing only the visible rows is planned for v2.0.

### Accepted at this release

The release-readiness table for 1.3.0 had these lines Red or not checked, and Phillip accepted
each one:

- **A4, review findings** (#41943): the gate still self-tests the leak guard with repose's own
  `scripts/check-leak-guard.sh`, not the copy smokestack delivers at
  `scripts/smokestack/check-leak-guard.sh`. The guard itself is tested either way. Switching is
  the record remediation-20261111-gate-runs-the-delivered-leak-guard-self-test.
- **C3, audits current** (#41915): of the 28 audits aidd counts as applicable, 17 are fresh. Seven
  (CODE_QUALITY, DOCUMENTATION, FRONTEND, HYGIENE, SECRET_HANDLING_RETENTION, TESTING and
  WEB_DESIGN_GUIDELINES) went stale when this release's changes touched the code after their
  reports, and the same four as at 1.2.0 have no report.
- **C5, roadmap and priorities** (#41916): the records and roadmap entries reconcile, but `.aidd`
  is untracked, so no history shows whether a priority changed since 1.2.0.
- **F5, installer and first run** (#41942): `scripts/install-user.ps1` is unchanged since 1.2.0,
  whose install was watched on the development machine; there is no clean-machine install record.

## [1.2.0] - 2026-11-08

### Added

- A light theme. The window follows the Windows app mode and switches when you change it; an
  open diff keeps its scroll and selection. `theme = "dark"` or `theme = "light"` in config.toml
  keeps one theme, and the default is `system`. Every text colour, placeholder text included,
  reads at 4.5:1 or more on every light background, and the selection and focus outlines at 3:1.
  Diffs and the file view use a light syntax theme in light mode.
- Branch lanes in History. A Lanes toggle in the History header, off by default, lists the
  commits of every local and remote branch and tag in topological order. It draws each line of
  history as a lane, with accent connectors where a merge brings a branch in and where a branch
  forked. A stash or notes ref is left out. Each commit shows its branch and tag names, which a
  screen reader hears too. An opened commit's details sit between rows, and the lanes break
  around them. The setting lasts until repose closes, and `--lanes` starts a session with it
  on. With Lanes off, History is the linear view of the current branch, as before.
- `--measure-lanes <file>` measures History with lanes on. It records the first page's time,
  split into `git log` and layout, then scrolls 100 rows with the mouse wheel and writes each
  frame's interval (from one frame's start to the next) and its CPU time, with a pass verdict.
  Any real input ends the run as failed. The branch-lanes record is measured with it.
- Each group in Changes (Merge Changes, Staged Changes and Changes) folds to its header with a
  click on the header or its triangle, and unfolds the same way. The count and Stage all or
  Unstage all stay on the header while it is folded. Each repository keeps its folds until repose
  closes.
- Pinned repositories. Pin or Unpin from a row's menu (right-click or the Menu key) keeps a
  repository at the top of the list, marked "pinned", in name order among the pinned ones. A
  worktree's menu pins its parent. Pins are saved as `pinned_repositories` in the config file
  in use, and only that key is rewritten, so other keys and comments are kept. A pin whose
  repository isn't found stays saved. If a save fails, the error shows and nothing changes.

### Fixed

- A remote URL too long for the header wraps only after a "/" or "\", as the path above it does,
  never inside a folder or host name. The origin link stays one link across its lines.
- File sizes of a gibibyte or more read in GB, so a 4 GiB file shows "4.0 GB", not "4096.0 MB".
  The Files pane and the "File too large" notices share the same tiers.
- A long file name in Changes, and a long branch name in Branches, is now cut with an ellipsis
  before the row's letter or pills. Before, it ran under them and was clipped at the row's edge.
  The full path or name shows on hover.
- The Find box's hint reads "name or path…" with an ellipsis, as the rest of the app does, not
  three full stops.
- A screen reader now hears each pane's loading text: Reading diff, Laying out, Reading tree,
  Reading file, Reading history, Reading branches, a commit's Reading files, and Load more's
  Loading. Before, only the status line and the commit messages were announced.
- Escape on the discard confirmation or the unsaved-message question now closes only that
  dialog. Before, the same key press also closed the diff or file open behind it.
- Reveal in Explorer on a file too large to diff, a changed file's Open, and Enter on the
  repository list now say when Windows couldn't open the folder. The reason shows under the
  repository header, as it already did from the right-click menu. Before, a failed click did
  nothing visible.
- When repose can't create its config file on first run, the error now says "could not write"
  and names the file. Before, it said "could not read". A failed pin save says the same.

### Development

- The Branches header's count uses the shared singular and plural rule, and a test pins its
  wording. The Cargo.toml comment on syntax colouring now cites that decision as resolved.
- The technical spec now describes what ships:
  - the Outgoing group comes from one extra `git log <upstream>..HEAD` read, not the ahead count;
  - git runs through two pools of eight, one for reads and one for writes;
  - the smokestack hooks live under `scripts/smokestack/hooks`;
  - History also has the lanes read.
- The gate now fails a step whose command can't start, such as cargo missing from `PATH`. Before,
  that step was recorded as a pass. The gate's self-test checks this.
- The test step's cache key now includes a hash of the machine's global and system Git
  configuration, which the tests run Git with. A change to either now reruns the tests.
- The log tests build their 101 commits with one `git fast-import` instead of 101 `git commit`
  calls. On a warm build the test step now takes about 54 seconds, down from about 105.
- A test checks that a screen reader can read every path in the discard confirmation, and that
  none of them is a Tab stop. The app already did this, so nothing changes in how it behaves.
- A GitHub Actions workflow, `.github/workflows/qc.yml`, runs the gate (`scripts/qc.ps1
  -SkipMeasure`) on windows-latest for every push to main and every pull request to main. It
  installs the toolchain `rust-toolchain.toml` names and cargo-audit, and keeps the gate's
  output as the `qc-log` artifact. It installs nothing on the runner beyond those.
- The UI tests draw every frame through one function in `state/ui_frame.rs`, instead of five
  test files each building their own, and share one row-rectangle finder and one
  three-changes fixture.
- A core test reads a branch whose remote-tracking branch is one commit ahead as 0 ahead and 1
  behind, from saved refs.
- An ignored test, `list_frame_times`, times a detail-pane frame for Changes, History and Files
  at 30, 1,000 and 5,000 rows. At 5,000 rows the median frame is 11.5 to 20.9 ms. On those
  numbers, row virtualisation moved to v2.0 instead of this release.
- The gate now tests the leak guard on every run, whether or not the hooks are installed.
  `scripts/check-leak-guard.sh` runs the delivered guard in a scratch repository: a clean
  staging passes; a token shape, a PEM key block and a private literal from a fixture pattern
  file are refused without being printed; and a configured pattern file that is missing refuses
  even clean content. It runs under Git's own bash, found beside git. The scratch repository
  has its own empty hooks folder, so hooks set in the global Git configuration don't run there.

### Known limitations

- Changes, History and Files lay out every row, not only the rows on screen. At 5,000 rows a
  frame takes 11.5 to 20.9 ms (median), and up to 30 ms in Files. Drawing only the visible rows
  is planned for v2.0.

### Accepted at this release

The release-readiness table for 1.2.0 had these lines Red or not checked, and Phillip accepted
each one:

- **C3, audits current** (#40476): of the 28 audits aidd counts as applicable, 24 are fresh.
  ASSERTIONS, AUDIT_METHODOLOGY, FEASIBILITY and SEVERITY_CLASSIFICATION have no report in the
  current audit-report folder, the same four as at 1.1.2.
- **C5, roadmap and priorities** (#40478): the records and roadmap entries reconcile, but `.aidd`
  is untracked, so no history shows whether a priority changed since 1.1.2.
- **F5, installer and first run** (#40479): `scripts/install-user.ps1`, unchanged since 1.1.2, has
  still been run only on the development machine; there is no clean-machine install record.

## [1.1.2] - 2026-11-07

### Development

- The gate's licence-notices check now runs again when `LICENSE` or the vendored PowerShell
  grammar's `LICENSE.txt` changes. Before, editing only those files kept the step cached, so a
  stale `THIRD-PARTY-NOTICES.md` could pass the gate. The gate's self-test now checks that the
  step's input list covers every file the notices generator reads from the repository.
- Tests pin what Enter and Space each do on every painted row that Tab reaches: a changed file
  opens its diff, a commit opens and closes, a commit's file opens that file's diff at the
  commit, a file-view line becomes the current line, and a repository becomes the selection
  without opening anything.

### Correction to 1.1.1's notes

- 1.1.1's known limitations said Enter doesn't open a changed file, commit or repository that
  Tab has reached. That was wrong: in 1.1.1 as released, Enter and Space already do what a click
  does on each of them, and the tests above pass on its unchanged app code.

### Known limitations

- Development: the other findings from 1.1.1's QC_PIPELINE draft are still open for a later
  release. A gate step whose command can't start is recorded as a pass; the test step's cache key
  leaves out the machine's global git configuration; the warm test suite takes about 105 s; and
  pushes to the public repository run no checks. None of them changes what repose does.

### Accepted at this release

The release-readiness table for 1.1.2 had these lines Red or not checked, and Phillip accepted
each one:

- **C3, audits current** (#39397): of the 28 audits aidd counts as applicable, 24 are fresh.
  ASSERTIONS, AUDIT_METHODOLOGY and SEVERITY_CLASSIFICATION have no report in the current
  audit-report folder, and FEASIBILITY's report says it could not run (no pending proposal or
  decision). 1.1.2 changes no app code.
- **C5, roadmap and priorities** (#39398): the records and roadmap entries reconcile, but `.aidd`
  is untracked, so no history shows whether a priority changed since 1.1.1.
- **F5, installer and first run** (#39399): `scripts/install-user.ps1` has still been run only on
  the development machine; there is no clean-machine install record.

## [1.1.1] - 2026-11-07

### Added

- With a filter typed in Find a repository, the list's status line says how many repositories
  match ("1 of 4 match"). When the filter hides the repository the right pane is showing, the
  pane says so under its name ("Hidden from the list by the filter").

### Fixed

- A diff whose first change is at the top of the file no longer opens with a
  "0 unchanged lines" separator; a separator shows only when it hides lines.
- Counts read correctly for one: "1 file", "1 line", "1 unchanged line", "1 path",
  "1 worktree", "1 repository".
- The list's status line stays on one line after a fetch; it now reads "1 fetched, last HH:MM"
  once something has been fetched, and "Saved refs; no fetch" before.
- The worktree chevron beside "1 worktree" is drawn to the text's size and sits on its line;
  it had been a small character above it.
- In an expanded commit, the change letter ("R", "M") sits on the same line as its file's path.
- The question shown when closing with an unsaved commit message has room around its text and
  buttons, and names each repository first, with its path below.
- A long repository path in the header wraps at a folder separator rather than inside a folder
  name.
- A remote written the scp way (`git@host:path`) no longer shows a `?` or `#` part in the header,
  where a token such as `?access_token=` could ride. A local path is still shown whole, since
  those characters are legal in a folder name.

### Development

- Commits are checked by a leak guard (a pre-commit hook delivered by smokestack) that refuses
  staged changes that look like secrets. After cloning, run
  `git config core.hooksPath scripts/smokestack/hooks` once to turn it on (README, "Build, run
  and install").
- `.records/` is no longer ignored: repose keeps its records under `.aidd/`.
- Tests lay out the list's status line with repose's own fonts and check its exact wording and
  that it stays on one line, at three-digit counts and with a filter typed.

### Known limitations

- Changed files, commits and repositories can be reached with Tab, but Enter doesn't open them;
  only a click does. This has been so since 1.0.0; a fix is planned for 1.1.2.
- Development: the gate's licence-notices check is cached on a key that leaves out `LICENSE`
  and the vendored PowerShell licence, so editing only those files can leave
  `THIRD-PARTY-NOTICES.md` stale on a passing gate. 1.1.1 changes neither file. It is to be
  fixed after 1.1.1.
- Development: the release audit run completed 7 of its 8 audits; QC_PIPELINE, which checks the
  gate itself, did not complete. Its draft findings are filed for after 1.1.1.

## [1.1.0] - 2026-11-05

### Added

- Screen readers can read the painted rows. Repository, change and commit rows and file-view
  lines are buttons named from what they show, with their selected, open or current state. The
  worktree chevron is named by its action ("Expand 1 worktree"), and branch rows are list items.
- Diff lines, side-by-side pairs, hunk separators and group counts are readable text for
  assistive technology, without becoming Tab stops.
- The origin line in the repository header is a link to the repository's web page, the same
  page Open remote page opens. It shows the page as its tooltip and opens it with a click, or
  with Enter once Tab reaches it. Other remotes, and an origin with no web page, stay plain
  text.
- `--help` (or `-h`) lists every command-line flag and exits.
- Fetch, in a repository row's menu and the History header, brings the remote's commits in so
  the ahead and behind counts are current. It is the one action that reaches the network, and
  only on your click. It never asks for a sign-in: git's prompt and Git Credential Manager's
  window are both off, so a remote that wants one fails under "Fetch failed" with git's message.
  The row shows the fetch while it runs, and the repository's line then says "Fetched HH:MM".
- repose follows Windows' Animation effects setting (Settings > Accessibility > Visual
  effects). With it off, fades stop and scrolling jumps instead of gliding. The setting is read
  once, a couple of seconds after the first rows appear, so the read does not delay them; there
  is no setting of repose's own for it.

### Fixed

- A commit subject too long for its row in History is cut to one line with an ellipsis, and its
  tooltip shows it whole. It used to wrap inside the row and show stray fragments of its second
  line.
- Commits whose hooks run for a long time no longer hold up everything else. Reads and writes
  now have separate limits of eight git processes each, so status, diffs, history, branches and
  files keep loading while up to eight commits wait on their hooks.
- Open in VS Code passes the path with backslashes even when a root in `config.toml` is
  written with forward slashes, as Explorer's paths already were.
- A `--view` value that names no pane, or none at all, is refused with a message naming the
  four panes and exit code 2, as a bad `--scale` is, instead of quietly opening Changes.
- Change rows, commit rows and file-view lines show the one-pixel accent outline when they
  hold keyboard focus, over their selected, open or current fill, like repository and branch
  rows. This resolves the first 1.0.0 known limitation.
- The 1.0.0 limitation that painted rows and diff lines had no accessible names is resolved by
  the additions above.
- A branch row's accessible name says "upstream gone" only when the row itself does, when
  neither the ahead nor the behind count is known, not when just one of them is missing.
- Copy branch name opens from the Menu key on the focused branch row, as every other row's
  menu does, not only from a secondary click.
- Closing the window with an unsaved commit message asks first. It names the repositories, with
  Keep editing (the default, also Escape) or Close without committing; drafts live only in
  memory, so the close used to drop them silently.
- Syntax colours read at 4.5:1 or better on every background they're drawn over, including
  added and removed lines and their word marks. A colour that falls short is lightened toward
  the text colour just enough. Comments, which fell to 1.83:1 on an added word mark, now read
  as a lighter grey.
- Screen readers announce the repository scan and status line, the commit box's progress and
  outcome ("Committed.", "Commit failed" and the like), and "Reading status…" as they change.
  The status line's announcement leaves out its clock, so the minute-by-minute check doesn't
  repeat it when nothing else changed.
- Open remote page works for a remote on a bracketed IPv6 host, such as
  `ssh://git@[2001:db8::1]:2222/repo.git` or `git@[2001:db8::1]:group/repo.git`. It opens
  `https://[2001:db8::1]/…` instead of a page cut at the address's first colon. A bracket that
  never closes gets no page.
- When Open remote page is unavailable for a URL origin repose refuses (an unsupported scheme or
  an unsafe form such as `http://localhost?who=a@b`), its tooltip now says so. It no longer
  claims the origin is a local path, which stays the reason only for a real path or `file://`
  origin. This resolves a 1.0.0 known limitation.
- THIRD-PARTY-NOTICES.md lists only the crates linked into the executable. It no longer lists
  13 that a disabled feature leaves out (egui_glow, the glutin crates and an image-decoding
  chain among them), so its crate count drops from 208 to 195.
- A file event whose path goes up and back down (`thing\..\thingamajig\x`) refreshes the
  repository the path really lands in, not the one its spelling starts with.

### Changed

- The gate's 300-line check counts every line, blank ones included, as the fleet's check does.
  Six files over that limit were split along existing seams, with no change in behaviour.
- The README and technical spec describe every gate step: the measurements are reported
  against targets and never fail the gate, `-SkipMeasure` skips the startup and memory runs,
  and a green run on a clean `main` refreshes an existing per-user install.
- The repository ignores a local `AGENTS.md`, as the other repositories in the workspace do.
- The gate's idle memory sample is taken with a diff open, as its target assumes. It runs in a
  throwaway fixture repository and config, never a user checkout. The new `--measure-diff
  <file>` flag reports when the diff has loaded.
- The gate no longer reruns a step that already passed with exactly the same inputs. It prints
  `CACHED` with the time of that pass. This covers format, clippy, tests, the release build, the
  file-length check, the notices check and the startup and idle measurements. Failures are never
  cached, the advisory audit and the release staging always run, and `-NoCache` forces every
  step. Reused measurements say when they were measured. A self-test of the cache runs in every
  gate.
- An internal tidy-up with no change in behaviour: the command-line flags are read from the same
  table `--help` prints, so a flag can't be added without its help line; the commit box, an
  expanded commit in History and the repository list are split into smaller pieces; the screens'
  text sizes and row heights are named theme values; the Changes and History panes share one
  colour map for a change's letter; and one helper turns a Git path into a file path. New tests drive the commit box's outcomes, an expanded commit's files, the worktree
  chevron and the filter's worktree rows through the real window code.
- The technical spec describes the platform module and the theme as they ship.

## [1.0.0] - 2026-11-04

The first release: a native Windows viewer for every Git repository under your roots, built
with eframe/egui (ADR-001, chosen from measured prototypes).

### Added

- Repository list: the repositories and worktrees under the roots, within the configured depth
  (3 folders by default) and skipping the configured exclude folders, with branch, short hash and
  state badges. A worktree is grouped under its main repository when that main is also found, and
  otherwise is its own row; submodules are counted on their parent rather than listed. The list
  has a Find box that filters as you type (Escape clears it), type-ahead selection and a Refresh
  button. The
  header lists the selected repository's configured remotes under its path, and shows ahead and
  behind against the upstream, or names an upstream that is gone.
- Changes tab: Staged Changes and Changes groups with counts, folder paths and letter badges, as
  VS Code's Source Control view shows them. Stage, unstage, discard (a confirmation lists every
  path) and commit with a message, all through the installed `git`, so hooks run as they do in a
  terminal. A commit whose hooks run long can be cancelled. The discard confirmation takes
  keyboard focus on Cancel and returns it to the Discard button that opened it.
- Diff viewer: read-only side-by-side and inline diffs for working-tree, staged and commit
  changes, with line numbers, hunk separators, word-level highlights, syntax colouring
  (PowerShell included) and a breadcrumb naming the repository, folder and file.
- History tab: the current branch's commits newest first, an Outgoing changes group for commits
  not yet on the upstream, each commit expanding to the files it changed, and Load more. If the
  outgoing read fails, the tab says so and keeps the last known outgoing commits. A commit whose
  files can't be read says so in its own block and tries again when reopened.
- Files tab: the repository's tree at HEAD or at a selected commit, any file opened read-only in
  the same highlighted viewer.
- Branches tab: local branches with the current one marked, each with its short hash, upstream
  and ahead/behind from saved refs. Read-only; nothing is switched, created, deleted or fetched.
- Live refresh: a file-system watcher on each root refreshes only the repository that changed,
  debounced so a build produces one refresh, with a 60-second backstop. Your selection is kept.
- External actions: open a folder in Explorer, a file in VS Code at the line, or a pwsh
  terminal in the folder; copy a path, hash or remote URL; open the remote's page.
- Dark theme from named tokens, Segoe UI for interface text and Cascadia Code for names, hashes
  and code. A bottom row shows the version, commit and build time.
- Command-line flags: `--select`, `--view` (changes, history, files or branches), `--file`,
  `--inline`, `--open`, `--scale`, `--config` and `--measure-startup`, listed in the README.
  `--select` accepts a relative path, a trailing separator and any letter case.
- Configuration in `%APPDATA%\repose\config.toml`, created with defaults on first run. Folder
  names in its exclude list match without regard to case.
- The Find box and the commit message field have visible labels, which are also their
  accessible names.
- repose is MIT-licensed; `LICENSE` ships beside the executable.
- `THIRD-PARTY-NOTICES.md` ships beside the executable with the licence texts of its Cargo
  dependency crates, the vendored PowerShell grammar, and the acknowledgements for the syntax
  definitions and themes compiled in through two-face. `RUST-STD-COPYRIGHT.html`, the Rust
  toolchain's own notice for the standard library linked into the executable, ships beside it.

### Security

- Every `git` command the installed app runs, stage, discard and commit included, disables the
  repository's `core.fsmonitor` setting, so reading or changing a repository never starts the
  file-system monitor program that repository's config names. Commit hooks still run, as they
  do in a terminal.
- The `git` commands repose runs to read a repository never fetch from a remote: with Git 2.45 or
  later, an object missing from a partial clone is reported as an error instead of being fetched,
  and `git remote` runs only as `remote --verbose`. Your own commit hooks still run as written and
  may use the network.
- A remote URL shown in the header does not paint its userinfo, so a token or password stored in
  an ordinary remote URL stays off the screen. Copy still copies the URL exactly as configured.
  Some malformed forms, none of which Git can use as a remote, can still show part of the
  userinfo: a dotted username with a raw slash or hash in its password, token-only userinfo with
  a raw question mark or slash (`https://tok?en@host/x` shows `https://tok`), and a password of
  digits followed by a slash.
- For ordinary remote URL forms, Open remote page hands the browser the remote's host and path
  only: the userinfo, any query and any fragment are left out, for scheme URLs and the
  `host:path` form alike. A URL with an at-sign after a raw question mark or hash, before its
  path begins, gets no page. The malformed forms with a raw slash in the userinfo can still pass
  part of it through.

### Known limitations

The first five were accepted for 1.0.0 by the owner (Phillip, #32993); the first three are on the
v1.1 roadmap. A sixth, the development machine's host name in early commits, was resolved before
publication by rewriting the history, so no published commit carries it.

- Changes, History and file-view rows show no keyboard focus outline.
- Painted rows and diff lines have no accessible names, so a screen reader cannot read them.
- The gate reruns every step on each run; there is no cache for unchanged checks.
- The ASSERTIONS audit could not run for this release; it is scheduled again for v1.1.
- `scripts/install-user.ps1` has been run only on the development machine; there is no
  clean-machine install record and no uninstall script yet.

Found later by the release's native check, and accepted for 1.0.0 by the owner (Phillip, in
session, recorded at #33446); the fix is on the v1.1 roadmap:

- When Open remote page is disabled because a URL origin has no page (for example
  `http://localhost?who=a@b`), its tooltip still says the origin is a local path.
