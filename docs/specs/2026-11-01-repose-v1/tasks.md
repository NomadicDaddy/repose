# repose v1.0: task order

Each task names its feature record. Gates: `cargo fmt --check`, `cargo clippy --all-targets --
-D warnings`, `cargo test --workspace`, `cargo build --release`, all through `scripts/qc.ps1`
once it exists. Heavy steps (builds, the spike's measurements, screenshots) take a shared build
slot under the team's rules; the spec and record edits do not.

1. **Toolkit spike** (`ui-toolkit-decision`). Done: ADR-001 accepted eframe/egui on 2026-11-01
   (`decisions.md`). As planned: two throwaway prototypes of the repository list over the real
   roots, one eframe and one Tauri 2, measured and screenshotted per the record; Phillip decided;
   the prototype that lost was deleted.
2. **Workspace and gate** (`quality-gate-and-release`, first half). `Cargo.toml` workspace,
   `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `scripts/qc.ps1` with fmt, clippy, test,
   release build and the line check. Budgets are added in step 12 when there is something to
   measure.
3. **Core: config and discovery** (`repository-discovery`). `config.rs`, `discovery/`, the
   temp-tree test with a repository, a worktree, a nested repository and a submodule.
4. **Core: git commands and status** (`repository-discovery`, `repository-list`). `commands.rs`
   with the allowed verbs and pool, `status.rs` with the porcelain v2 parser and fixtures, ahead
   and behind.
5. **Theme** (`visual-theme`). Tokens, fonts, base controls, a 1920x1080 capture compared with
   `look.jpg` at 100%, 125% and 150%.
6. **Repository list screen** (`repository-list`). Rows, badges, worktree groups, filter,
   Refresh, status line, keyboard.
7. **Changes screen** (`working-tree-changes`). Groups, badges, hover actions. Clicking a row only
   selects it in this step; the diff opens once step 10 lands, with no stand-in pane before then.
8. **Stage, discard, commit** (`stage-and-commit`). Confirmation dialog, commit box, hook failure
   display, tests S4 to S7.
9. **History** (`commit-history`). Log parser and fixtures, Outgoing group, expand to files, Load
   more.
10. **Diff viewer** (`diff-viewer`). Unified parser, side-by-side alignment, inline mode, word
    highlights, syntect, binary and size notices, breadcrumb.
11. **File browser** (`file-browser`). Tree at HEAD or commit, viewer reuse.
12. **Live refresh and budgets** (`live-refresh`, `quality-gate-and-release`, second half).
    Watcher, debounce, merge-by-path, backstop timer; `measure-startup.ps1` and the budget checks
    in `qc.ps1`; scenarios S1, S9, S10, S11.
13. **External actions** (`external-actions`). Platform module, context menus, config commands.
14. **Release readiness.** CHANGELOG, version, release table, design sweep of the planned surfaces
    in `.aidd/screen-map.md`, Roger and Morticia reviews. Nothing is pushed or published.

After the first release (2026-11-16 update): the four records once held for Phillip's go have all
shipped: `remote-sync` (Fetch on request) in 1.1.0, `light-theme` and `branch-graph-lanes` in
1.2.0, and `settings-screen` in 1.3.0. Later releases added Activity (1.4.0, 1.5.0), the program
icon (1.4.0) and the per-user installer (1.5.0). v1.6 to v2.1 followed (among them close to tray,
Pull and Push, Check visibility, Suggest message and its style hints), released as 2.1.0. v2.2
followed (the project link in the footer, git kept to each row's own repository, a missing worktree
folder named plainly, and the gate and accessibility fixes), released as 2.2.0. v2.3 followed
(Activity at 150% scale, announced failures, `--select` on any folder with Explorer's "Open in
Repose", and safer Cancel), released as 2.3.0. v2.4 followed (keyboard focus that always
scrolls into view, a `.sha256` file beside each program, Dependabot, and an earlier 300-line check),
released as 2.4.0. v2.5 followed (a notice when a folder can't be opened, one row per arrow press in
Branches, clearer refusals and a more thorough Cancel), released as 2.5.0. v2.6 followed (Progress:
commits, versions and lines of code of every repository over time), stamped 2.6.0 as the release
candidate. `.aidd/spec.md` lists what is open; this task order covers v1.0 only.
