# repose: decisions

## ADR-001: UI toolkit (accepted: eframe/egui)

Status: accepted 2026-11-01. Phillip chose eframe/egui (Room #30715) from the numbers and captures
below; the corrections in the next paragraph were posted to him at #30722 and he confirmed
"continue with egui" (#30724). Decided by the
`ui-toolkit-decision` record: two prototypes of the repository list, measured and screenshotted,
then Phillip's choice.

Corrections from Morticia's and Roger's reviews of the first table (02777d7): egui's three starts
ran during the last seconds of Alice's aidd gate and Tauri's on a quieter machine, so the toolkit
share column is partly load and the starts were warm, not cold; the Tauri working set sums seven
processes' working sets, which counts shared pages more than once, so it is an upper bound and the
172 against 335 ratio is not measured; and egui's 125% and 100% captures are 2304x1296 and
2880x1620 images (the window is 1920/scale points on a 150% display), not the same physical window
as its 150% capture. The smallest text in both prototypes is the 10.5 pt section label, which at
the 100% emulation is 10.5 px, under the spec's 11 px floor; the row meta line is 11.5 pt. Clause
3 of the record (captures at real Windows 100/125/150) is not met by this spike; the captures at
the display's own 150% are real, the other two are emulated, and Phillip chose with that stated.

Candidates: eframe/egui 0.37 and Tauri 2.9 (WebView2). Both prototypes list the 72 repositories
under `D:\applications` and `D:\applications.worktrees` with name, branch, short hash and grouped
worktrees, scan the roots synchronously before the first frame, and use the same palette and fonts.
Measured on the development machine (Windows 11, display at 150% scaling, AppliedDPI 144),
release builds, each start number the median of three consecutive warm starts (the executable
and its files were already cached) unless stated. Evidence: `.aidd/screenshots/toolkit-spike/`
(captures, measure JSON, prototype sources, scripts, SHA256SUMS).

| Measure                                          | eframe/egui                     | Tauri 2                                   |
| ------------------------------------------------ | ------------------------------- | ----------------------------------------- |
| Start to painted list (median of 3 warm starts)  | 1,559 ms (1,256 / 1,559 / 1,824) | 893 ms (877 / 893 / 896)                 |
| Of which the shared repository scan              | about 790 ms                    | about 740 ms                              |
| Toolkit share of start (start minus scan)        | about 770 ms                    | about 150 ms                              |
| Working set after 60 s                           | 172 MB, one process             | 26 MB app + 309 MB in 6 WebView2 processes = 335 MB |
| Executable size (release)                        | 18.8 MB                         | 7.9 MB, plus the OS WebView2 runtime      |
| Smallest text at 100% / 125% / 150%              | 10.5 / 13.1 / 15.75 px (computed from the 10.5 pt section label; the meta line is 11.5 pt) | the same, in CSS px |
| Captures                                         | `egui-150-native.png`, `egui-125-emulated.png`, `egui-100-emulated.png` | `tauri-150-native.png`, `tauri-125-emulated.png`, `tauri-100-emulated.png` |

How the scales were produced: the display runs at 150%, so the `-native` captures are what the
screen shows. The 125% and 100% captures are emulated: egui by setting pixels per point to 1.25 and
1.0 on the same physical window, Tauri by CSS zoom 0.8333 and 0.6667 at the native DPI. A real
change of the Windows setting was not made.

What the numbers do not say: the scan time belongs to the prototype, not the toolkit, and the real
app scans asynchronously after the first paint; neither prototype met the spec's 300 ms paint or
150 MB idle budgets as written, so those budgets are revisited once the toolkit is chosen. egui's
toolkit share is mostly GPU device and shader setup on first run; Tauri's working set is spread
over processes the app does not own and that the OS updates with Edge.

Decision and reason: eframe/egui, Phillip #30715. The reason he was given and chose on: one
process against a browser engine in seven, with text that held up at the display's scaling; the
start-time and memory-ratio columns are indicative only, as corrected above. Consequences: the
spec's 300 ms paint budget is re-measured on a quiet machine once the real app paints before it
scans; the idle budget is restated as private working set of one process; the Tauri prototype is
deleted from scratch and the egui one is kept as the starting point for `visual-theme`.

## ADR-002: git through the installed executable

Status: accepted 2026-11-01 (specification). All git reads and writes go through `git` with
machine-readable output; no libgit2 or gitoxide in v1.0. Reason: hooks, ignore rules, config and
long-path behavior match the terminal and VS Code, which is the experience being replicated.
Cost: process spawns, bounded by two pools of 8, one for reads and one for writes, and the 3 s
status budget. Revisit if the budget fails on the development machine after incremental refresh is
in place.

Amended 2026-11-01 after Morticia's review of e362aa7: every spawn sets `GIT_LITERAL_PATHSPECS=1`;
reads set `GIT_OPTIONAL_LOCKS=0` and `-c core.fsmonitor=false`; writes have no timeout; diffs pass
explicit `a/` and `b/` prefixes and both paths of a rename; a commit's files use
`--diff-merges=first-parent`. The parity claim now names what VS Code sets rather than assuming it.

Amended for 2.2.0 (stamped 2026-12-19): writes no longer set `GIT_LITERAL_PATHSPECS=1`, because the
hooks a commit runs inherited it and smokestack's pre-commit then failed; each write path carries
`:(literal)` instead, and the four `GIT_*_PATHSPECS` variables are removed from what writes
inherit (2026-12-02). Every spawn is also kept to the row's own repository with
`GIT_CEILING_DIRECTORIES`, and the variables that point git at a repository are cleared from
every spawn and from the terminal and editor repose opens (2026-12-17). The technical spec's git
section gives both.

## ADR-003: no network in v1.0

Status: accepted 2026-11-01 (Phillip, in session). Ahead and behind come from saved refs; the
status line says so. Fetch, pull and push are the `remote-sync` record in v1.1.

Revised for v1.1 (Phillip #35530 on #35488): Fetch only, on the user's click in a repository row's
menu or the History header, with git's terminal prompt and Git Credential Manager's interactive
mode both off, so a sign-in request fails with git's message rather than opening anything. Nothing
fetches on its own. Pull and push are `remote-pull-push`, v2.0.

Revised for v2.0 (Phillip #59749 on #59638): one read that is not git's. Check visibility in a
repository row's menu asks GitHub whether origin is public or private, through the installed `gh`
and its own sign-in, with no prompt and no update check. Only github.com remotes are asked; any
other is Unknown and nothing runs. The answer is kept in memory per remote URL for the session and
never polled (`remote-visibility`, A1).

Revised again for v2.0 (Phillip #59768, #59769, #59774 and #59782 on #59780): one outbound request
that is not a remote's. Suggest message in the commit box, offered only while Settings has Message
suggestions on, sends the staged diff (up to 64 KiB of whole-file diffs, with every staged path
listed) to the installed Claude Code on stdin. It runs in an empty temporary folder with no tools,
no MCP servers, no hooks and no saved session, under its own sign-in. Nothing else sends it
(`ai-commit-message-suggestions`, A1).

Shipped in 2.0.1: Pull and Push on request, each only from its own user action. Pull fast-forwards
only. Push sends only the checked-out branch to the upstream it tracks, under a lease on the commit
last seen there, so it is never forced and never recreates a branch deleted on the server
(`remote-pull-push`, A1).

Revised for v2.1 (Phillip #61712 on #61648, wording #61716 on #61714): style hints. With their own
Settings switch on (off by default), a suggestion request also carries the first line of each of
the last 10 commit messages on HEAD, newest first, and nothing else of them. They count inside the
64 KiB (`ai-commit-message-style-hints`, A1).
