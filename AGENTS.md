# Improvement workstream

This workstream implements the reviewed backlog in `docs/24-improvements.md`.
Execution and integration records belong in `docs/25-improvement-execution.md`.

When resuming work, read the [current status](docs/25-improvement-execution.md#현재-상태)
and confirm the checkout and latest commit. The status section points to the
validated build, verification evidence, and open limits. Update it when an
integration, build, or verification changes the handoff.

- The integration (development) branch is `development`. Worker branches
  must start from its recorded baseline and use separate Orca worktrees.
- `main` is the release branch. It is updated only when the owner separately
  instructs a release.
- Do not merge, cherry-pick, rebase, push, or otherwise write these changes to
  `main` or `master`. Do not update those local or remote branch refs.
- Workers commit only their assigned changes on their own feature branches.
  The coordinator reviews and integrates into the integration branch only.
- Do not push, open pull requests, publish releases, or change GitHub settings
  without a separate user instruction. Local work and commits are authorized.
- Follow the assigned file ownership. Ask the coordinator before expanding
  scope or editing files owned by another worker. Avoid unrelated formatting.
- Add focused regression coverage for data loss, persistence, or concurrency
  fixes. Run relevant existing checks. Report the exact commands and outcomes;
  blocked or unexecuted tests are not passing tests.
- Apply the documentation policy in `CONTRIBUTING.md` to each product change.
  In the completion report, list the docs updated and the verification evidence,
  or give a specific reason the change has no documentation impact.
  Run `powershell -NoProfile -File tools/check-docs.ps1` after documentation edits.
- Windows Smart App Control may block Rust tools with error 4551. Do not disable
  security settings or silently substitute another test environment. Report the
  limitation and perform the static checks that remain available.
- Preserve command trust, worker authorization, and existing public protocol
  compatibility. Do not add dependencies without a demonstrated need.
- Workers leave central roadmap and execution documents to the coordinator and
  return commit hashes, changed files, affected document paths, validation
  evidence, and remaining risks. The coordinator updates the affected central
  docs at integration.

## Coordinator and worker operating rules

Coordinators and workers also follow
[`docs/coordinator-worker-rules.md`](docs/coordinator-worker-rules.md), which
records the owner's standing rules: the coordinator delegates implementation to
workers and cross-checks analysis across several workers, model choice per task,
one new branch and worktree per task from `development@<SHA>`, required items
in every worker brief, cleanup of finished worktrees, reporting finished or
blocked workers before being asked, showing UI samples for approval before
implementation, one integration path, commit cleanup, and backup. The
coordinator pushes `development` and opens a draft pull request to `main` for
CI. `main` is updated only when the owner explicitly instructs a release.

## Cleaning up finished worktrees

The coordinator removes a finished worker or evaluator worktree as soon as its
work is settled. The user's standing instruction (2026-11-30) is that no
separate confirmation is needed, for the worktree or its merged branch. A
worktree is finished when all of these hold:

- The worker reported `worker_done`, and no agent or process it started is
  still running in that worktree.
- `git status --porcelain` is empty.
- One of these is true: its commits are in `development` (merged or
  patch-equivalent: `git log --oneline --cherry-pick --right-only --no-merges
  development...<branch>` prints nothing, or `git range-diff` shows only
  conflict or context differences); it never committed (QA or verification
  only); or it is an evaluator whose verdict is recorded in the loop ledger.

Cleanup steps:

1. Copy the evidence from `target/qa` and any uncommitted reports (such as
   `reports/`) to `C:/Users/Sejin/orca/qa-archive/pod/<worktree>/`, outside
   `target/` so `cargo clean` cannot remove it, and confirm the file counts
   match. Evidence archived before this rule is also in
   `pod-improvements/target/qa-archive/`. Keep only reports, verdicts,
   captures, logs and scripts (`md`, `json`, `png`, `log`, `txt`, `jsonl`,
   `html`, `csv`, `ps1`, `py`). Drop copied binaries; their hashes stay in the
   reports.
2. Record the branch name and tip SHA. Confirm the agent terminal has closed,
   then remove the worktree with `orca worktree rm --worktree path:<path>`.
   Once its commits are in `development`, delete the local branch with
   `git branch -d` (use `-D` only after the patch-equivalence check above).
   Never delete remote branches.
3. Confirm that the folder is gone, run `git worktree prune`, and record in
   `docs/25-improvement-execution.md` the removed worktrees and the evidence
   location (a row in an existing cleanup section is enough).

Never remove the integration worktree (`pod-improvements`), the runtime build
(`pod-development-build`), the original checkout, or a worktree with
uncommitted or unintegrated work. For those, list them for the user instead.
Do the cleanup at each integration point, not in a later batch.

## Before implementing a feature

Use the [feature scope review](CONTRIBUTING.md#기능-구현-전-검토) before editing code or dispatching a worker. Record the user's expected workflow, the adjacent behavior you considered, what this change covers, and what you are deferring with reasons. Carry the decisions into the Task or existing design notes, the acceptance checks, and the completion review.

## Feature documentation

Before editing product code, open the [feature index](docs/features/README.md)
and read the AGENTS.md linked for every affected feature. These instructions
live under `docs/features/`, so a code edit under `crates/` does not load them
automatically. Follow the feature README for the current guide and its
verification entry points.

For a change across features, trace the user flow and its UI, CLI, and daemon
paths to select all affected owners from the index. Use the index's shared
references for installation, protocol, security, and QA. See
[documentation maintenance](CONTRIBUTING.md#문서-관리) for adding or updating a
feature's documents.
