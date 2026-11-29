# Session transcript view (read-only): Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A user picks a discovered Claude Code or Codex session in Pod and reads its conversation. While another app runs it, new turns keep appearing, read-only. When nothing runs it, the panel offers the existing protected resume.

**Architecture:** `pod-discover` gets a bounded transcript reader and parser. `podd` exposes it as the new `sessions.transcript` RPC, which the user requests on demand, is never cached, and is refused while discovery is off. `pod-app` opens a read-only editor-dock tab that requests the tail, then polls with a byte cursor while the session runs. `pod sessions show` uses the same RPC.

**Tech Stack:** Rust workspace (`pod-discover`, `pod-protocol`, `podd`, `pod-cli`, `pod-app`), GPUI, serde/schemars.

**Spec:** `docs/superpowers/specs/2026-11-30-session-transcript-view-design.md`

## Global Constraints

- Discovery off → refuse with the existing sessions-off error, and read nothing. An unknown `(agent, id)` → the existing not-found error.
- Transcript bodies are never written to disk (no `cache.json` fields, no logs). Log only counts and sizes.
- Open files only through `pod_discover::jsonl::open_shared`, read-only.
- Bounds: define named constants and document them in docs/18. Suggested values:
  - `TRANSCRIPT_TAIL_BYTES = 2 MiB`
  - `TRANSCRIPT_MAX_ITEMS = 500`
  - `TOOL_OUTPUT_MAX_CHARS = 4000` (append a truncated flag)
  - a per-line cap equal to the existing jsonl limit
- Protocol: add only the method `sessions.transcript`, its params and result types, and the CLI verb. Do not change existing fields. Update METHODS, schema-v22, and the wire goldens deliberately, touching only the new entries.
- Preview off does not block this RPC. The panel states that the conversation is read only on request and is not stored.
- No input path to a session running elsewhere. Resume stays the existing `sessions.resume` with its guards.
- No new dependencies. Docs follow `CONTRIBUTING.md`. Run `powershell -NoProfile -File tools/check-docs.ps1`.

## Review Focus

- The agent is mid-write, so the last line is partial. It must not be parsed. The next poll returns it once complete. Test in Task 1.
- The file was rotated, truncated, or replaced: the cursor is past the end, or the identity changed. The result says `reset: true` and the app re-reads the tail. Test in Tasks 1 and 3.
- A huge single line (for example a base64 image in a tool result) is skipped and counted, without loading it all. Test in Task 1.
- Discovery is turned off while the panel is open. The next poll gets the off error, polling stops, and the panel clears its content. Test in Task 3.
- The session starts running in a Pod terminal while the panel is open. The panel switches to **터미널 열기** and never offers resume. Test in Task 3.

---

### Task 1: Transcript reader and parsers in `pod-discover`

**Files:**
- Create: `crates/pod-discover/src/transcript.rs` (types, reader, Claude and Codex parsing)
- Modify: `crates/pod-discover/src/lib.rs` (`pub mod transcript;`), and `jsonl.rs` only if a byte-range helper is missing
- Test: `crates/pod-discover/tests/transcript.rs`, plus fixtures under `crates/pod-discover/tests/fixtures/transcript/`

**Interfaces:**
- Produces:
  - `pub enum TranscriptRole { User, Agent, Tool }`
  - `pub struct TranscriptItem { role, ts_ms: Option<u64>, text: String, tool: Option<String>, tool_output: Option<String>, output_truncated: bool }` (serde + JsonSchema)
  - `pub struct TranscriptChunk { items: Vec<TranscriptItem>, next: u64, truncated: bool, skipped: u32, reset: bool }`
  - `pub fn read_transcript(agent: Agent, path: &Path, after: Option<u64>, limits: &TranscriptLimits) -> std::io::Result<TranscriptChunk>`
  - `pub struct TranscriptLimits { tail_bytes, max_items, tool_output_chars, max_line_bytes }`, with `Default` set to the constants above.
- Semantics:
  - `after = None`: read the last `tail_bytes` and drop the first partial line. `truncated` is true when the read started past byte 0.
  - `after = Some(n)`: if `n` is greater than the file length, return `reset: true` and no items. Otherwise read from `n` to the last newline. `next` is the offset just after the last complete line consumed.
  - Claude: `type:"user"|"assistant"` lines, and `message.content` as a string or blocks. A `text` block becomes a User or Agent item. A `tool_use` block becomes a Tool item with `tool = name` and `text` = a short input summary. A `tool_result` block attaches to the matching Tool item by `tool_use_id` when it is in the same chunk; otherwise it becomes its own Tool item. Skip `isSidechain:true`, and skip the summary, meta and system types.
  - Codex: `response_item` with `type:"message"` becomes User or Agent, by role, using the text parts. Skip developer and system roles. `function_call` and `local_shell_call` become a Tool item, `function_call_output` becomes its output, matched by `call_id`. Skip `session_meta`, `turn_context` and reasoning items.
  - Unparsable or unknown lines, and lines over `max_line_bytes`, increment `skipped`.

- [ ] **Step 1: Write the failing tests:**
  - `claude_text_and_tool_items_in_order`
  - `codex_messages_and_function_calls_in_order`
  - `tool_output_is_capped_and_flagged`
  - `partial_last_line_waits_for_next_read`: append without a newline; `next` stays put, then completes on the next read.
  - `after_past_end_resets`
  - `tail_read_marks_truncated_and_drops_partial_first_line`
  - `oversized_and_corrupt_lines_are_skipped_and_counted`
  - `sidechain_and_system_lines_are_excluded`
  Build the fixtures from small synthetic JSONL that mirrors the real shapes documented in docs/18 §2.
- [ ] **Step 2: Run** `cargo test --locked -p pod-discover --test transcript`. Expected: FAIL (the module is missing).
- [ ] **Step 3: Implement** `transcript.rs` per the semantics above.
- [ ] **Step 4: Run** `cargo test --locked -p pod-discover`. Expected: PASS.
- [ ] **Step 5: Commit.** `feat(discover): bounded read-only transcript reader for Claude and Codex`

### Task 2: `sessions.transcript` RPC in podd, and the CLI

**Files:**
- Modify: `crates/pod-protocol/src/discovery_protocol.rs` (method name, `SessionsTranscriptParams { agent, id, after: Option<u64> }`, `SessionsTranscript { chunk fields…, running: Option<RunningInfo-as-existing>, cwd_exists: bool }`, reusing the existing running and session types)
- Modify: `crates/podd/src/server/discovery.rs` (dispatch and handler)
- Modify: `crates/pod-cli/src/sessions.rs` and `args.rs` (`pod sessions show <id> [--agent claude|codex] [--follow]`)
- Modify: the goldens (`crates/podd/tests/fixtures/schema-v22.json`, `wire-v22.json`, METHODS lists). Add the new entries only.
- Test: `crates/podd/tests/discovery.rs` and `crates/pod-cli/tests/` (follow the existing sessions CLI test file, if any)

**Interfaces:**
- Consumes: `read_transcript` and `TranscriptLimits::default()` from Task 1.
- Produces: the RPC `sessions.transcript` → `SessionsTranscript`. The handler resolves the path from the in-memory `found` list (never from client input), checks `enabled` first, and reads outside the state lock.

- [ ] **Step 1: Write the failing integration test** `transcript_rpc_reads_on_demand_and_never_persists`:
  - With discovery on, a fake Claude store, and a session in the list, the first call returns items. Append two lines and call with `after`: only the new items come back.
  - Replace the file with shorter content: the result has `reset: true`.
  - The daemon state dir contains no transcript text: grep every file in it for a unique marker string from the fixture.
  - With discovery off, the call errors and the reader is not called (use a counter behind `cfg(test)`, as in the linked-worktree change).
  - An unknown id gives not-found.
- [ ] **Step 2: Write the failing CLI test.** `pod sessions show <id>` prints the role-prefixed lines, and `--follow` prints the appended lines and then exits when the test closes the daemon. If a `--follow` exit is impractical to test, test without `--follow` and cover `--follow` in the real-window check.
- [ ] **Step 3: Run them and confirm they fail:** `cargo test --locked -p podd --test discovery transcript_rpc_reads_on_demand_and_never_persists`.
- [ ] **Step 4: Implement** the RPC and the CLI.
- [ ] **Step 5: Run:**
  - `cargo test --locked -p podd --test discovery`
  - `cargo test --locked -p podd --test libs_wire_snapshots`
  - `cargo test --locked -p podd --test protocol_wire`
  - `cargo test --locked -p pod-cli`
  Expected: PASS. In the commit body, list the goldens you touched and confirm that only the new entries changed.
- [ ] **Step 6: Commit.** `feat(podd): sessions.transcript on-demand read-only conversation RPC`

### Task 3: Read-only transcript panel in the app

**Files:**
- Create: `crates/pod-app/src/sessions_ui/transcript.rs` (the panel model: request state, poll scheduling, items, collapsed tool outputs) and `transcript_view.rs` (rendering), or a single file if that is smaller
- Modify: `crates/pod-app/src/sessions_ui.rs` (the shared request function for `sessions.transcript`; the **대화 보기** button on the page rows)
- Modify: `crates/pod-app/src/project_graph/history_view.rs` (the **대화 보기** button on discovered-session entries)
- Modify: the editor dock tab registration, following how `browser_panel` registers its tab. The tab content is never saved in the layout.
- Modify: `crates/pod-app/src/strings/` (Korean copy)
- Test: `crates/pod-app/src/sessions_ui/tests.rs` and `crates/pod-app/src/project_graph/history_tests.rs`

**Interfaces:**
- Consumes: `SessionsTranscript` and `TranscriptItem` over the wire (Task 2), and the existing resume and open-terminal actions in `sessions_ui`.
- Panel states:
  - `Loading`
  - `Shown { items, next, truncated, skipped }`
  - `Off`: discovery off. Clear the items and stop polling.
  - `Failed(reason)`: keep the old items and show **다시 시도**.
- Actions, decided by `running` and `cwd_exists` from the latest result:
  - running in a Pod terminal → **터미널 열기**;
  - running elsewhere → a read-only notice and no buttons;
  - not running and the cwd exists → **이 세션 재개**;
  - not running and no folder → the existing no-folder reason.
- Polling: while the panel is open and `running` is set, send `after = next` about every 2 s, with one request in flight at most. Stop on close, on not-running, or on `Off`. A result with `reset: true` triggers one tail request.

- [ ] **Step 1: Write the failing model tests:**
  - `transcript_panel_polls_only_while_open_and_running`
  - `reset_rereads_tail_once`
  - `discovery_off_clears_and_stops`
  - `running_elsewhere_has_no_input_or_resume`
  - `ended_session_offers_resume_and_pod_running_offers_open_terminal`
  - `tool_output_collapsed_by_default`
  - `history_and_page_rows_have_conversation_button_only_when_discovery_on`
- [ ] **Step 2: Run** `cargo test --locked -p pod-app sessions_ui`. Expected: the new tests FAIL.
- [ ] **Step 3: Implement** the model, the view, the dock tab and the buttons. Panel heading copy: "다른 앱의 대화를 요청할 때만 읽고 저장하지 않습니다." (adjust the wording, keep the meaning).
- [ ] **Step 4: Run** `cargo test --locked -p pod-app sessions_ui` and `cargo test --locked -p pod-app project_graph`. Expected: PASS.
- [ ] **Step 5: Commit.** `feat(app): read-only conversation view for discovered sessions`

### Task 4: Docs, privacy and validation

**Files:**
- Modify: `docs/18-session-discovery.md`: the reading scope and bounds; that transcripts are read on demand and never cached; the RPC; and the CLI
- Modify: `PRIVACY.md`: the new on-demand read of conversation content, while discovery is on
- Modify: `docs/features/session-discovery/README.md` and `AGENTS.md`, `docs/features/project-graph/README.md` (the history row button)
- Modify: `docs/26-feature-validation.md` (add a **DISC04** row in "외부 세션과 원격과 모바일"), plus the feature validation doc for session discovery if one exists
- Modify: `CHANGELOG.md`

- [ ] **Step 1:** Update the docs in Korean, in the existing style. DISC04 states the real-window procedure from the spec's 수용 기준.
- [ ] **Step 2: Run** `powershell -NoProfile -File tools/check-docs.ps1` and `git diff --check`. Expected: `docs index ok`, clean.
- [ ] **Step 3: Commit.** `docs: document the on-demand session conversation view`

### Completion

- [ ] **Run:**
  - `cargo test --locked -p pod-discover`
  - `cargo test --locked -p podd --test discovery`
  - `cargo test --locked -p podd --test libs_wire_snapshots`
  - `cargo test --locked -p podd --test protocol_wire`
  - `cargo test --locked -p pod-cli`
  - `cargo test --locked -p pod-app sessions_ui`
  - `cargo test --locked -p pod-app project_graph`
  - `cargo clippy --locked -p pod-discover -p podd -p pod-cli -p pod-app -- -D warnings`
- [ ] **Real-window DISC04:**
  - Setup: an isolated release app and daemon (unique pipe; private appdata and state), and a fake Claude store via `POD_DISCOVER_CLAUDE_DIR`. Never use the user's real sessions or the default daemon.
  - Running elsewhere: simulate "another app" with a process that holds the session's pid record and appends lines. **대화 보기** shows the turns, then the appended turns, with no input or resume.
  - End the process: **이 세션 재개** appears and runs the fake resume agent in the original cwd.
  - Close the panel: the daemon log shows that the transcript requests stop.
  - Evidence goes to `target/qa/transcript-view/`. Clean up the app first, then the daemon, and prove all PIDs are gone.
