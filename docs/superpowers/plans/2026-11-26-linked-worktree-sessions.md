# Linked-worktree sessions in project history: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Claude Code or Codex session can run in a linked Git worktree of a registered repository, even one outside the repository's folder (for example an Orca worktree). The project history must list it under that repository's project and show which worktree it came from.

**Architecture:** While discovery is on, podd reads each registered Git repository's linked worktree roots from `<repo>/.git/worktrees/*/gitdir`. It passes them to `pod_discover::matching::match_cwd` as extra roots of that repository. The match result gets an optional `worktree` field. The app's deepest-root ownership treats that field as one more root of the repository, and the facts line shows the worktree folder name.

**Tech Stack:** Rust workspace (`pod-discover`, `pod-protocol`, `podd`, `pod-app`, `pod-cli`), GPUI app, serde/schemars wire types.

**Spec:** `docs/superpowers/specs/2026-11-26-linked-worktree-sessions-design.md`

## Global Constraints

- Discovery off → nothing is read. Worktree roots are read only after the `enabled` check in `sessions_view` / `one_view`, never in `match_inputs` when off.
- Ownership order stays: explicit link → deepest project root (path-component boundary, normalized 8.3/case) → podd `match`. Pod task worktrees still beat a repository at the same depth.
- Protocol: only an optional field `CwdMatch.worktree` (`skip_serializing_if = "Option::is_none"`, `default`). Old clients and daemons stay compatible. Update the golden/wire snapshots deliberately.
- No new dependencies. Do not spawn `git` per session. Read the small `gitdir` files directly; if a repository's `.git` is a file or is unreadable, it has no linked roots, and that is not an error.
- Do not add graph nodes or edges. Resume goes through the existing protected `sessions.resume` with the original cwd.
- Documentation follows `CONTRIBUTING.md`. Run `powershell -NoProfile -File tools/check-docs.ps1`.

## Review Focus

- A linked worktree whose folder was deleted but whose entry remains (prunable). That root still matches by path. Resume shows the existing "폴더 없음" block via `cwd_exists`. Test in Task 2.
- A `gitdir` file containing a relative path, a trailing newline, or forward slashes. Normalize it the same way as the repository path. Test in Task 2.
- A worktree of repository A located inside repository B's checkout. The deeper root (A's worktree) wins. Test in Task 1.
- A Pod-created task worktree, which is also a linked worktree. It must still match the task (`task: Some`) and keep `worktree: None`, so existing rows are unchanged. Test in Task 2.
- A registered repository whose `.git/worktrees` cannot be read (permission or missing). The other repositories still match. Test in Task 2.

---

### Task 1: Matching core understands linked roots

**Files:**
- Modify: `crates/pod-discover/src/matching.rs` (`CwdMatch`, `RepoPath`, `match_cwd`, tests)
- Modify: every `RepoPath { .. }` construction (`crates/podd/src/server/discovery.rs:62`, `crates/podd/tests/libs_wire_snapshots.rs:909-913`)

**Interfaces:**
- Produces: `CwdMatch { repo: Option<String>, task: Option<String>, worktree: Option<String> }`. `worktree` holds the matched linked root path as given, and is set only when the winning root is linked and no task matched.
- Produces: `RepoPath<'a> { name: &'a str, path: &'a str, linked: bool }`. A linked root is a separate `RepoPath` entry with the same `name`.
- `CwdMatch::is_empty` remains `repo.is_none() && task.is_none()`.

- [ ] **Step 1: Write the failing tests** in `matching.rs` `mod tests`:
  - `linked_root_matches_its_repo`. Repos: `pod` at `C:\src\pod`, and `pod` linked at `C:\orca\ws\pod-feat`. `match_cwd(r"c:\orca\ws\pod-feat\crates", ..)` returns `repo == Some("pod")` and `worktree == Some(r"C:\orca\ws\pod-feat")`.
  - `linked_root_respects_prefix_boundary`. `C:\orca\ws\pod-feat-old` is not matched; the result is empty.
  - `deeper_linked_root_beats_outer_repo`. Repo `outer` at `C:\x`, with `inner` linked at `C:\x\wt`. The cwd `C:\x\wt\a` matches `inner` with `worktree` set.
  - `task_beats_linked_root`. A task worktree equal to a linked root gives `task: Some`, `worktree: None`.
- [ ] **Step 2: Run them and confirm they fail.** `cargo test --locked -p pod-discover matching` fails to compile, because of the missing `linked` and `worktree` fields.
- [ ] **Step 3: Implement.** Add the fields: `#[serde(default, skip_serializing_if = "Option::is_none")] pub worktree: Option<String>` and `pub linked: bool`. In `match_cwd`, keep the deepest-wins repository search and set `worktree` from the winner when `linked`. Update the existing constructions with `linked: false`.
- [ ] **Step 4: Run** `cargo test --locked -p pod-discover`. Expected: PASS.
- [ ] **Step 5: Commit.** `feat(discover): match sessions in linked worktree roots`

### Task 2: podd supplies linked worktree roots while discovery is on

**Files:**
- Create: `crates/podd/src/server/discovery/worktrees.rs`, or a private fn in `discovery.rs` if the module is not split. Keep it in the discovery area.
- Modify: `crates/podd/src/server/discovery.rs` (`MatchInputs`, `match_inputs`, `match_session_cwd`, `sessions_view`, `one_view`)
- Modify: the golden wire snapshot that includes `CwdMatch`/`DiscoveredSession`, if its schema changed (`crates/podd/tests/libs_wire_snapshots.rs` and its golden files)
- Test: `crates/podd/tests/discovery.rs`

**Interfaces:**
- Consumes: `RepoPath.linked` and `CwdMatch.worktree` from Task 1.
- Produces: `fn linked_worktree_roots(repo_checkout: &Path) -> Vec<String>`. It reads `<repo_checkout>/.git/worktrees/*/gitdir`. Each file holds `<root>/.git`; the function returns `<root>`, normalized via `normalized()`. It resolves a relative path against that entry's directory and trims whitespace. Unreadable entries are skipped. A `.git` that is a file, or missing, gives an empty vec.
- `MatchInputs` gains the linked roots: `(name, normalized root)` per repository, built only after the `enabled` check.

- [ ] **Step 1: Write the failing integration test** `discovery_links_sessions_in_linked_worktrees` in `crates/podd/tests/discovery.rs`, reusing `stores()` and `git_ok`:
  - Make a fixture repo `repo` with one commit and register it.
  - Run `git worktree add <tmp>/outside/feat -b feat`, with the folder outside `repo`.
  - Write a fake Claude session whose cwd is `<tmp>/outside/feat/sub`, plus a session in `<tmp>/outside/feat-old` (prefix only).
  - Enable discovery and scan. Assert:
    - the feat session has `matched.repo == Some("repo")` and `matched.worktree` ends with `feat`;
    - the feat-old session is unmatched;
    - after deleting the `feat` folder without pruning, the session still matches and has `cwd_exists == false`;
    - a Pod task created on the repo (a Pod-created worktree) still reports `matched.task == Some(id)` and `worktree == None`;
    - a second registered repo whose `.git/worktrees` is replaced by a file does not break matching of the first repo.
  - Also assert that, with discovery off, `sessions.list` returns `enabled: false` and that `linked_worktree_roots` was not reached. Use a unit test on the ordering, or a read counter behind `cfg(test)`.
- [ ] **Step 2: Unit-test `linked_worktree_roots`.** Cover the relative `gitdir`, forward slashes plus a trailing newline, `.git` as a file, and a missing `worktrees` dir.
- [ ] **Step 3: Run them and confirm they fail.** `cargo test --locked -p podd --test discovery discovery_links_sessions_in_linked_worktrees` fails on the assertion.
- [ ] **Step 4: Implement.** Compute the linked roots after the enabled check in `sessions_view`/`one_view` (also in `sessions.register`/scan paths that call `match_inputs` and `session_view`). Pass them as `RepoPath { linked: true }`.
- [ ] **Step 5: Run** `cargo test --locked -p podd --test discovery` and `cargo test --locked -p podd --test libs_wire_snapshots`. If a golden changes, regenerate it, review that the only difference is the optional `worktree`, and say so in the commit. Run `cargo test --locked -p pod-cli sessions` too: the CLI uses `matched`, so check that its output is unchanged or shows the repo.
- [ ] **Step 6: Commit.** `feat(podd): attribute discovered sessions in linked worktrees to their repository`

### Task 3: App history owns and labels linked-worktree sessions

**Files:**
- Modify: `crates/pod-app/src/project_graph/history.rs` (`by_path`, ownership docs at the top)
- Modify: `crates/pod-app/src/project_graph/history_view.rs` (`facts_line`)
- Test: `crates/pod-app/src/project_graph/history_tests.rs`

**Interfaces:**
- Consumes: `DiscoveredSession.matched.worktree` (from Task 2 via the wire).
- `by_path(cwd, repos, tasks)` becomes `by_path(cwd, repos, tasks, linked: Option<(&str, &str)>)`, where `linked` is `(root, repo name)` from `s.matched`. It is used only when that repo is known, under the same rule as `by_record`. The linked root competes at its own depth as a non-task root.
- `facts_line` pushes the worktree folder name (the last path component of `matched.worktree`) before the branch, when present.

- [ ] **Step 1: Write the failing tests** in `history_tests.rs`:
  - `linked_worktree_session_belongs_to_repo`. The registered repo is `C:\src\pod`, and the session cwd is `C:\orca\ws\pod-feat\src`, with `matched { repo: "pod", worktree: "C:\orca\ws\pod-feat" }`. The session is listed in `ProjectKey::Repo("pod")` and in no other project.
  - `linked_worktree_inside_local_folder_goes_to_repo`. A registered local folder task at `C:\orca` versus a linked root `C:\orca\ws\pod-feat`. The deeper linked root wins: the repo project, not the local folder.
  - `unknown_repo_linked_match_is_ignored`. `matched.repo` names a repo the app does not list, so the session is not owned through it.
  - `facts_line_shows_worktree_folder`. The facts line contains `pod-feat`, followed by the branch.
- [ ] **Step 2: Run** `cargo test --locked -p pod-app project_graph::history`. Expected: the new tests FAIL.
- [ ] **Step 3: Implement** the signature change and the facts-line text. Update the module doc's ownership list, item 2, to mention linked worktree roots.
- [ ] **Step 4: Run** `cargo test --locked -p pod-app project_graph` and `cargo test --locked -p pod-app sessions_ui`. Expected: PASS.
- [ ] **Step 5: Commit.** `feat(app): show linked-worktree sessions in the project history`

### Task 4: Docs and validation

**Files:**
- Modify: `docs/18-session-discovery.md` (§4 소속 규칙; the §2 "다른 앱이 연 세션" note: Orca worktrees are now attributed)
- Modify: `docs/features/project-graph/README.md` ("다른 앱의 세션")
- Modify: `docs/features/project-graph/validation.md` (GRAPH02: add the outside-folder linked worktree fixture and the pass criterion; add the new test entry points)
- Modify: `docs/features/session-discovery/*` if its README or AGENTS states the matching rule
- Modify: `CHANGELOG.md` if the project records user-visible changes there

- [ ] **Step 1:** Update the docs above in Korean, in the existing style.
- [ ] **Step 2: Run** `powershell -NoProfile -File tools/check-docs.ps1` and `git diff --check`. Expected: `docs index ok`, no whitespace errors.
- [ ] **Step 3: Commit.** `docs: document linked-worktree session ownership`

### Completion

- [ ] Run the full affected sets: `cargo test --locked -p pod-discover`, `cargo test --locked -p podd --test discovery`, `cargo test --locked -p podd --test libs_wire_snapshots`, `cargo test --locked -p pod-app project_graph`, `cargo test --locked -p pod-app sessions_ui`, `cargo test --locked -p pod-cli sessions`, and `cargo clippy --locked -p podd -p pod-app -p pod-discover -- -D warnings`.
- [ ] Real-window check (GRAPH02 extension; isolated app, daemon and fake Claude store via `POD_DISCOVER_CLAUDE_DIR`; never the user's sessions):
  - Register a fixture repo and create an outside linked worktree with a fake session.
  - **에이전트 → 프로젝트 기록 보기** lists it with the worktree name, and **이 세션 재개** runs the fake provider in that worktree.
- [ ] Report: the commits, the changed files, the docs touched, the exact commands and outcomes, and the remaining risks.
