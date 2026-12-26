# CONTEXT: repose

repose is a Rust desktop application that shows many Git repositories at once: a repository list
with branch and state, the selected repository's working-tree changes, its linear commit history,
read-only diffs and files, and staging and committing. It drives the installed `git` executable. Its
Git network operations are Fetch, Pull and Push, each only when the user chooses it. Check
visibility asks GitHub through the installed `gh`. Suggest message sends the staged diff, plus the
recent commit subjects when style hints are on, to the installed Claude Code, which sends it to
Anthropic under its own sign-in. Open remote page hands a remote URL to the browser on request. The
blueprint lives in `.aidd/` and `docs/specs/2026-11-01-repose-v1/`.

## Glossary

**Root**
: A folder repose scans for repositories, such as `D:\applications`. Roots are listed in the
config file and scanned to a fixed depth. A root is not itself a repository unless it has a
`.git` entry.

**Repository**
: A folder with a `.git` directory or a `.git` file (a worktree or submodule pointer). A
repository nested inside another repository's tree is its own repository row.
_Avoid_: "repo" in user-facing text; the screens say "repository" and "repositories".

**Worktree**
: A checkout linked to a main repository through a `.git` file whose `gitdir:` points into the
main repository's `.git/worktrees/`. Worktrees found under any root, including
`D:\applications.worktrees`, are listed beneath their main repository, collapsed by default.

**Submodule**
: A nested checkout registered in a parent's `.gitmodules`. Submodules are not rows; the parent
shows a count.

**Saved refs**
: The remote-tracking refs already in `.git` (`refs/remotes/...`). Ahead and behind counts compare
the current branch with its upstream using these refs. A count can be out of date until the user
chooses Fetch or Pull. The status line starts at "Saved refs; no fetch" and shows "Fetched HH:MM"
after a successful Fetch or Pull.

**State badges**
: The marks on a repository row: changed-file count, ahead `↑n`, behind `↓n`, detached HEAD,
conflicts, and an error badge when `git status` failed. A row with no badges is clean and in step
with its upstream as far as saved refs show.

**Changes**
: The selected repository's working tree, in groups like VS Code: Merge Changes (conflicted files,
shown above the others only while there are any), Staged Changes (the index differs from HEAD) and
Changes (the working tree differs from the index, plus untracked files). Each file carries a letter
badge: M modified, A added, D deleted, R renamed, T type changed, U untracked, C conflicted. A file
staged with `git add -N` (intent to add) shows A.

**History**
: The linear log of the current branch, newest first, with an Outgoing changes group at the top for
commits not yet on the upstream. Each commit expands to the files it changed. With **Lanes** on,
History instead lists every branch and tag in topological order and draws each line of history as
a lane, with connectors where branches fork and merge.

**Diff**
: A read-only comparison rendered from `git diff` output: working tree against index, index
against HEAD, or one commit against its first parent. It can be shown side by side or inline.

**Viewer**
: The read-only pane that shows a file at HEAD or at a commit, with syntax highlighting. Editing
happens in VS Code through the Open in VS Code action.

**Live refresh**
: The file-system watcher that re-reads a repository's status when its files or its `.git`
metadata change, debounced so a build writing thousands of files produces one refresh. The Refresh
button forces a full rescan.

**External action**
: A shortcut that leaves the app: Open folder in Explorer, Open in VS Code, Open a terminal here,
and Open remote page, which opens the page in the browser. The Copy items beside them (path,
hash, subject, remote URL) only fill the clipboard.

**Visibility**
: Whether origin's repository is Public or Private on its host, shown as a line in the repository
header only after the user chooses Check visibility in the row's menu. Git does not record it, so
repose asks GitHub through the installed `gh` and keeps the answer, with the time it was read, for
the session. Any other host, a missing or signed-out `gh`, or a failed read is Unknown, with the
reason in the tooltip.

**Suggestion**
: A commit message written by the installed Claude Code for the staged changes, asked for only
by Suggest message in the commit box while Settings has Message suggestions on. It fills an empty
message, or waits for the user to agree before replacing theirs, and is never committed by
anything but the user's Commit.

**Style hints**
: The subject lines of the last 10 commits on HEAD, sent with a suggestion request only while
Settings has Match recent subjects on, so the suggestion follows the repository's own style.

**Toolkit decision**
: The first piece of work, now resolved: two small prototypes, one in a native Rust GUI and one in
Tauri, were measured and screenshotted, and Phillip chose eframe/egui. ADR-001 in
`docs/specs/2026-11-01-repose-v1/decisions.md` records it.
