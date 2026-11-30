//! Transcript reader tests over small synthetic JSONL (tests/fixtures/transcript)
//! that mirrors the shapes in docs/18 §2. No real session content.

use std::io::Write;
use std::path::{Path, PathBuf};

use pod_discover::Agent;
use pod_discover::transcript::{TranscriptItem, TranscriptLimits, TranscriptRole, read_transcript};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("transcript")
        .join(name)
}

fn tmp(tag: &str, body: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pod-discover-transcript-{}-{tag}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("s.jsonl");
    std::fs::write(&p, body).unwrap();
    p
}

fn append(p: &Path, body: &[u8]) {
    let mut f = std::fs::OpenOptions::new().append(true).open(p).unwrap();
    f.write_all(body).unwrap();
}

fn user(text: &str) -> String {
    format!(
        "{{\"type\":\"user\",\"timestamp\":\"2026-11-01T10:00:00.000Z\",\"message\":{{\"role\":\"user\",\"content\":{}}}}}\n",
        serde_json::to_string(text).unwrap()
    )
}

fn texts(items: &[TranscriptItem]) -> Vec<(TranscriptRole, String)> {
    items.iter().map(|i| (i.role, i.text.clone())).collect()
}

#[test]
fn claude_text_and_tool_items_in_order() {
    let c = read_transcript(
        Agent::Claude,
        &fixture("claude.jsonl"),
        None,
        &TranscriptLimits::default(),
    )
    .unwrap();
    assert!(!c.truncated && !c.reset);
    assert_eq!(
        c.next,
        std::fs::metadata(fixture("claude.jsonl")).unwrap().len()
    );
    let roles: Vec<TranscriptRole> = c.items.iter().map(|i| i.role).collect();
    assert_eq!(
        roles,
        [
            TranscriptRole::User,
            TranscriptRole::Agent,
            TranscriptRole::Tool,
            TranscriptRole::Agent
        ]
    );
    assert_eq!(c.items[0].text, "Fix the login bug in auth.rs");
    assert_eq!(
        c.items[0].ts_ms,
        pod_discover::time::parse_rfc3339_ms("2026-11-01T10:00:00.000Z")
    );
    assert!(c.items[0].ts_ms.is_some());
    assert_eq!(c.items[1].text, "Let me look at the file.");
    let tool = &c.items[2];
    assert_eq!(tool.tool.as_deref(), Some("Read"));
    assert!(tool.text.contains("auth.rs"), "{:?}", tool.text);
    assert_eq!(tool.tool_output.as_deref(), Some("fn login() {}"));
    assert!(!tool.output_truncated);
    assert_eq!(c.items[3].text, "Fixed: the token check was inverted.");
}

#[test]
fn codex_messages_and_function_calls_in_order() {
    let c = read_transcript(
        Agent::Codex,
        &fixture("codex.jsonl"),
        None,
        &TranscriptLimits::default(),
    )
    .unwrap();
    let got = texts(&c.items);
    assert_eq!(got.len(), 4, "{got:?}");
    assert_eq!(
        got[0],
        (TranscriptRole::User, "Add a dark mode toggle".into())
    );
    assert_eq!(c.items[1].role, TranscriptRole::Tool);
    assert_eq!(c.items[1].tool.as_deref(), Some("shell"));
    assert!(
        c.items[1].text.contains("powershell -Command ls"),
        "{:?}",
        c.items[1].text
    );
    assert_eq!(c.items[1].tool_output.as_deref(), Some("src\nREADME.md"));
    assert_eq!(c.items[2].tool.as_deref(), Some("local_shell"));
    assert_eq!(c.items[2].text, "git status");
    assert_eq!(c.items[2].tool_output.as_deref(), Some("clean"));
    assert_eq!(got[3], (TranscriptRole::Agent, "Added the toggle.".into()));
    assert!(
        got.iter()
            .all(|(_, t)| !t.contains("DEVELOPER") && !t.contains("hidden"))
    );
}

#[test]
fn tool_output_is_capped_and_flagged() {
    let big = "x".repeat(10_000);
    let call = r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"cat big"}}]}}"#;
    let body = format!(
        "{call}\n{{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":[{{\"type\":\"tool_result\",\"tool_use_id\":\"t1\",\"content\":\"{big}\"}}]}}}}\n"
    );
    let p = tmp("cap", body.as_bytes());
    let limits = TranscriptLimits {
        tool_output_chars: 100,
        ..TranscriptLimits::default()
    };
    let c = read_transcript(Agent::Claude, &p, None, &limits).unwrap();
    assert_eq!(c.items.len(), 1);
    assert_eq!(c.items[0].text, "cat big");
    assert_eq!(
        c.items[0].tool_output.as_ref().unwrap().chars().count(),
        100
    );
    assert!(c.items[0].output_truncated);

    // A result whose call is in an earlier chunk becomes its own Tool item.
    let orphan = r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"gone","content":"late"}]}}"#;
    let p = tmp("orphan", format!("{orphan}\n").as_bytes());
    let c = read_transcript(Agent::Claude, &p, None, &limits).unwrap();
    assert_eq!(c.items.len(), 1);
    assert_eq!(c.items[0].role, TranscriptRole::Tool);
    assert_eq!(c.items[0].tool_output.as_deref(), Some("late"));
}

#[test]
fn partial_last_line_waits_for_next_read() {
    let first = user("one");
    let p = tmp("partial", first.as_bytes());
    let l = TranscriptLimits::default();
    let c = read_transcript(Agent::Claude, &p, None, &l).unwrap();
    assert_eq!(texts(&c.items), [(TranscriptRole::User, "one".into())]);
    let at = c.next;
    assert_eq!(at, first.len() as u64);

    let second = user("two");
    let (a, b) = second.split_at(20);
    append(&p, a.as_bytes());
    let c = read_transcript(Agent::Claude, &p, Some(at), &l).unwrap();
    assert!(c.items.is_empty() && !c.reset);
    assert_eq!(c.next, at, "the partial line is not consumed");

    append(&p, b.as_bytes());
    let c = read_transcript(Agent::Claude, &p, Some(at), &l).unwrap();
    assert_eq!(texts(&c.items), [(TranscriptRole::User, "two".into())]);
    assert_eq!(c.next, (first.len() + second.len()) as u64);

    // Nothing new: same cursor, no items.
    let again = read_transcript(Agent::Claude, &p, Some(c.next), &l).unwrap();
    assert!(again.items.is_empty() && !again.reset);
    assert_eq!(again.next, c.next);
}

#[test]
fn after_past_end_resets() {
    let p = tmp("reset", user("short").as_bytes());
    let l = TranscriptLimits::default();
    let c = read_transcript(Agent::Claude, &p, Some(10_000), &l).unwrap();
    assert!(c.reset);
    assert!(c.items.is_empty());
    // A cursor that is not at a line start (the file was replaced) also resets.
    let c = read_transcript(Agent::Claude, &p, Some(5), &l).unwrap();
    assert!(c.reset);
    assert!(c.items.is_empty());
}

#[test]
fn tail_read_marks_truncated_and_drops_partial_first_line() {
    let mut body = String::new();
    for i in 0..50 {
        body.push_str(&user(&format!("message number {i:02}")));
    }
    let p = tmp("tail", body.as_bytes());
    let line = user("message number 00").len() as u64;
    let limits = TranscriptLimits {
        // Two and a half lines: the cut line is dropped, two remain.
        tail_bytes: line * 5 / 2,
        ..TranscriptLimits::default()
    };
    let c = read_transcript(Agent::Claude, &p, None, &limits).unwrap();
    assert!(c.truncated);
    assert_eq!(
        texts(&c.items),
        [
            (TranscriptRole::User, "message number 48".into()),
            (TranscriptRole::User, "message number 49".into())
        ]
    );
    assert_eq!(c.next, body.len() as u64);

    // Item cap: the newest items are kept, and that is truncation too.
    let limits = TranscriptLimits {
        max_items: 3,
        ..TranscriptLimits::default()
    };
    let c = read_transcript(Agent::Claude, &p, None, &limits).unwrap();
    assert!(c.truncated);
    assert_eq!(c.items.len(), 3);
    assert_eq!(c.items[2].text, "message number 49");
    assert_eq!(c.next, body.len() as u64);
}

#[test]
fn oversized_and_corrupt_lines_are_skipped_and_counted() {
    let huge = format!(
        "{{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":\"{}\"}}}}\n",
        "A".repeat(300_000)
    );
    let body = format!(
        "{}{{not json\n{}{{\"type\":\"future-thing\"}}\n[1,2]\n{}",
        user("before"),
        huge,
        user("after")
    );
    let p = tmp("skip", body.as_bytes());
    let limits = TranscriptLimits {
        max_line_bytes: 64 * 1024,
        ..TranscriptLimits::default()
    };
    let c = read_transcript(Agent::Claude, &p, None, &limits).unwrap();
    assert_eq!(
        texts(&c.items),
        [
            (TranscriptRole::User, "before".into()),
            (TranscriptRole::User, "after".into())
        ]
    );
    assert_eq!(c.skipped, 4, "corrupt, oversized, unknown and non-object");
    assert_eq!(c.next, body.len() as u64);
}

#[test]
fn sidechain_and_system_lines_are_excluded() {
    let c = read_transcript(
        Agent::Claude,
        &fixture("claude.jsonl"),
        None,
        &TranscriptLimits::default(),
    )
    .unwrap();
    for i in &c.items {
        assert!(!i.text.contains("SIDECHAIN"));
        assert!(!i.text.contains("compacted"));
        assert!(!i.text.contains("command-name"));
        assert!(!i.text.contains("hidden reasoning"));
        assert!(!i.text.contains("Old summary"));
    }
    // Known non-message lines are not "skipped" (only unknown or broken ones).
    assert_eq!(c.skipped, 0);
}
