//! A session's conversation, read on request (docs/18 §8): bounded and
//! read-only, never cached or stored. The daemon calls [`read_transcript`]
//! only for a session the user asked to see, and only while discovery is on.
//!
//! Reading is by byte cursor over the agent's JSONL file:
//!
//! - `after = None`: the last [`TranscriptLimits::tail_bytes`]. A line cut by
//!   the window start is dropped and the chunk is `truncated`.
//! - `after = Some(n)`: the complete lines after byte `n`. A cursor past the
//!   end, or not at a line start (the file was truncated or replaced), gives
//!   `reset` and no items; the caller re-reads the tail.
//!
//! A line still being written (no newline yet) is never consumed: `next`
//! stops before it and the next read returns it once complete. A line over
//! [`TranscriptLimits::max_line_bytes`] is streamed past without being kept
//! and counted in `skipped`, as are broken and unknown lines.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::jsonl::{object, open_shared, str_at};
use crate::time::parse_rfc3339_ms;
use crate::{Agent, is_wrapper_prompt, summarize};

/// Bytes read from the end of the file on the first request (and at most per
/// later request).
pub const TRANSCRIPT_TAIL_BYTES: u64 = 2 * 1024 * 1024;
/// Items returned per request (the newest ones on a tail read).
pub const TRANSCRIPT_MAX_ITEMS: usize = 500;
/// Characters kept of one tool output (`output_truncated` beyond).
pub const TOOL_OUTPUT_MAX_CHARS: usize = 4000;
/// A longer line is skipped without being held in memory. Equal to the
/// scan's head window ([`crate::Limits::head_bytes`]).
pub const TRANSCRIPT_MAX_LINE_BYTES: u64 = 256 * 1024;
/// Characters of a tool call's input summary.
const TOOL_INPUT_CHARS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TranscriptRole {
    User,
    Agent,
    Tool,
}

/// One turn of the conversation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TranscriptItem {
    pub role: TranscriptRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts_ms: Option<u64>,
    /// Message text; for a tool call, a one-line summary of its input.
    #[serde(default)]
    pub text: String,
    /// Tool name (Tool items).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// Tool output, at most [`TOOL_OUTPUT_MAX_CHARS`] characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_output: Option<String>,
    #[serde(default)]
    pub output_truncated: bool,
}

/// What one read returned.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TranscriptChunk {
    pub items: Vec<TranscriptItem>,
    /// Byte offset just after the last complete line consumed (the `after`
    /// of the next read).
    pub next: u64,
    /// Older content was left out (the read started past byte 0, or more
    /// items than the limit).
    pub truncated: bool,
    /// Broken, unknown or oversized lines skipped.
    pub skipped: u32,
    /// The cursor no longer fits the file: re-read the tail.
    pub reset: bool,
}

#[derive(Debug, Clone)]
pub struct TranscriptLimits {
    pub tail_bytes: u64,
    pub max_items: usize,
    pub tool_output_chars: usize,
    pub max_line_bytes: u64,
}

impl Default for TranscriptLimits {
    fn default() -> Self {
        TranscriptLimits {
            tail_bytes: TRANSCRIPT_TAIL_BYTES,
            max_items: TRANSCRIPT_MAX_ITEMS,
            tool_output_chars: TOOL_OUTPUT_MAX_CHARS,
            max_line_bytes: TRANSCRIPT_MAX_LINE_BYTES,
        }
    }
}

/// Read a session's conversation (see the module docs).
pub fn read_transcript(
    agent: Agent,
    path: &Path,
    after: Option<u64>,
    limits: &TranscriptLimits,
) -> std::io::Result<TranscriptChunk> {
    let mut f = open_shared(path)?;
    let len = f.metadata()?.len();
    let byte_before = |f: &mut std::fs::File, at: u64| -> std::io::Result<u8> {
        let mut b = [0u8];
        f.seek(SeekFrom::Start(at - 1))?;
        f.read_exact(&mut b)?;
        Ok(b[0])
    };
    let tail = after.is_none();
    let (start, mut skip_first) = match after {
        None => {
            let s = len.saturating_sub(limits.tail_bytes);
            (s, s > 0 && byte_before(&mut f, s)? != b'\n')
        }
        Some(n) if n > len || (n > 0 && byte_before(&mut f, n)? != b'\n') => {
            return Ok(TranscriptChunk {
                next: len,
                reset: true,
                ..Default::default()
            });
        }
        Some(n) => (n, false),
    };
    f.seek(SeekFrom::Start(start))?;
    let mut r = (&mut f).take(len - start);

    let mut p = Parser::new(agent, limits);
    let mut chunk = TranscriptChunk {
        next: start,
        truncated: start > 0 && tail,
        ..Default::default()
    };
    let mut line: Vec<u8> = Vec::new();
    let mut oversized = false;
    let mut pos = start;
    let mut buf = vec![0u8; 64 * 1024];
    'read: loop {
        let k = r.read(&mut buf)?;
        if k == 0 {
            break;
        }
        let mut rest = &buf[..k];
        while !rest.is_empty() {
            let nl = rest.iter().position(|b| *b == b'\n');
            let piece = &rest[..nl.unwrap_or(rest.len())];
            if !skip_first && !oversized {
                if (line.len() + piece.len()) as u64 > limits.max_line_bytes {
                    oversized = true;
                    line.clear();
                } else {
                    line.extend_from_slice(piece);
                }
            }
            let Some(nl) = nl else {
                pos += rest.len() as u64;
                break;
            };
            pos += nl as u64 + 1;
            rest = &rest[nl + 1..];
            if skip_first {
                skip_first = false;
            } else if oversized {
                chunk.skipped += 1;
                oversized = false;
            } else {
                p.line(&line, &mut chunk.skipped);
                line.clear();
            }
            chunk.next = pos;
            // A later read continues from here.
            if !tail && (p.items.len() >= limits.max_items || pos - start >= limits.tail_bytes) {
                break 'read;
            }
        }
    }
    let mut items = p.items;
    if items.len() > limits.max_items {
        items.drain(..items.len() - limits.max_items);
        chunk.truncated = true;
    }
    chunk.items = items;
    Ok(chunk)
}

struct Parser<'a> {
    agent: Agent,
    limits: &'a TranscriptLimits,
    items: Vec<TranscriptItem>,
    /// Tool call id -> index in `items` (this chunk only).
    calls: HashMap<String, usize>,
}

impl<'a> Parser<'a> {
    fn new(agent: Agent, limits: &'a TranscriptLimits) -> Self {
        Parser {
            agent,
            limits,
            items: Vec::new(),
            calls: HashMap::new(),
        }
    }

    fn line(&mut self, raw: &[u8], skipped: &mut u32) {
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        if raw.iter().all(u8::is_ascii_whitespace) {
            return;
        }
        let known = std::str::from_utf8(raw)
            .ok()
            .and_then(object)
            .is_some_and(|v| match self.agent {
                Agent::Claude => self.claude(&v),
                Agent::Codex => self.codex(&v),
            });
        if !known {
            *skipped += 1;
        }
    }

    fn push(&mut self, role: TranscriptRole, ts_ms: Option<u64>, text: String) {
        self.items.push(TranscriptItem {
            role,
            ts_ms,
            text,
            tool: None,
            tool_output: None,
            output_truncated: false,
        });
    }

    fn call(&mut self, id: Option<&str>, ts_ms: Option<u64>, name: &str, input: String) {
        if let Some(id) = id {
            self.calls.insert(id.to_string(), self.items.len());
        }
        self.items.push(TranscriptItem {
            role: TranscriptRole::Tool,
            ts_ms,
            text: input,
            tool: Some(name.to_string()),
            tool_output: None,
            output_truncated: false,
        });
    }

    /// Attach a tool output to its call in this chunk, else add it alone.
    fn output(&mut self, id: Option<&str>, ts_ms: Option<u64>, out: &str) {
        let (text, cut) = cap(out, self.limits.tool_output_chars);
        let at = id.and_then(|id| self.calls.remove(id));
        match at.and_then(|i| self.items.get_mut(i)) {
            Some(item) => {
                item.tool_output = Some(text);
                item.output_truncated = cut;
            }
            None => self.items.push(TranscriptItem {
                role: TranscriptRole::Tool,
                ts_ms,
                text: String::new(),
                tool: None,
                tool_output: Some(text),
                output_truncated: cut,
            }),
        }
    }

    /// One Claude line; `false` when it is not a known kind.
    fn claude(&mut self, v: &Value) -> bool {
        let ts = str_at(v, "/timestamp").and_then(parse_rfc3339_ms);
        let role = match v.get("type").and_then(Value::as_str) {
            Some("user") => TranscriptRole::User,
            Some("assistant") => TranscriptRole::Agent,
            Some(
                "summary"
                | "system"
                | "ai-title"
                | "custom-title"
                | "file-history-snapshot"
                | "permission-mode"
                | "queue-operation"
                | "attachment"
                | "progress"
                | "last-prompt"
                | "agent-name"
                | "tag"
                | "mode",
            ) => return true,
            _ => return false,
        };
        if v.get("isSidechain").and_then(Value::as_bool) == Some(true)
            || v.get("isMeta").and_then(Value::as_bool) == Some(true)
        {
            return true;
        }
        match v.pointer("/message/content") {
            Some(Value::String(s)) => self.message(role, ts, s),
            Some(Value::Array(blocks)) => {
                for b in blocks {
                    match b.get("type").and_then(Value::as_str) {
                        Some("text") => {
                            if let Some(t) = b.get("text").and_then(Value::as_str) {
                                self.message(role, ts, t);
                            }
                        }
                        Some("tool_use") => {
                            let name = str_at(b, "/name").unwrap_or("tool");
                            let input = input_summary(b.get("input"));
                            self.call(str_at(b, "/id"), ts, name, input);
                        }
                        Some("tool_result") => {
                            let out = block_text(b.get("content"));
                            self.output(str_at(b, "/tool_use_id"), ts, &out);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// One Codex rollout line; `false` when it is not a known kind.
    fn codex(&mut self, v: &Value) -> bool {
        let ts = str_at(v, "/timestamp").and_then(parse_rfc3339_ms);
        match v.get("type").and_then(Value::as_str) {
            Some("response_item") => {}
            Some("session_meta" | "turn_context" | "event_msg" | "compacted") => return true,
            _ => return false,
        }
        let Some(p) = v.get("payload").filter(|p| p.is_object()) else {
            return false;
        };
        match p.get("type").and_then(Value::as_str) {
            Some("message") => {
                let role = match p.get("role").and_then(Value::as_str) {
                    Some("user") => TranscriptRole::User,
                    Some("assistant") => TranscriptRole::Agent,
                    _ => return true,
                };
                let text = block_text(p.get("content"));
                self.message(role, ts, &text);
            }
            Some("function_call" | "custom_tool_call") => {
                let name = str_at(p, "/name").unwrap_or("tool");
                let input = match p.get("arguments").or_else(|| p.get("input")) {
                    Some(Value::String(s)) => match serde_json::from_str::<Value>(s) {
                        Ok(parsed) => input_summary(Some(&parsed)),
                        Err(_) => one_line(s),
                    },
                    other => input_summary(other),
                };
                self.call(str_at(p, "/call_id"), ts, name, input);
            }
            Some("local_shell_call") => {
                let input = input_summary(p.pointer("/action"));
                self.call(str_at(p, "/call_id"), ts, "local_shell", input);
            }
            Some("function_call_output" | "custom_tool_call_output") => {
                let out = codex_output(p.get("output"));
                self.output(str_at(p, "/call_id"), ts, &out);
            }
            _ => {}
        }
        true
    }

    fn message(&mut self, role: TranscriptRole, ts: Option<u64>, text: &str) {
        let text = text.trim();
        if text.is_empty() || (role == TranscriptRole::User && is_wrapper_prompt(text)) {
            return;
        }
        self.push(role, ts, text.to_string());
    }
}

/// At most `max` characters, and whether anything was cut.
fn cap(s: &str, max: usize) -> (String, bool) {
    match s.char_indices().nth(max) {
        Some((i, _)) => (s[..i].to_string(), true),
        None => (s.to_string(), false),
    }
}

fn one_line(s: &str) -> String {
    summarize(s, TOOL_INPUT_CHARS).unwrap_or_default()
}

/// A short line naming what a tool call works on.
fn input_summary(input: Option<&Value>) -> String {
    let Some(v) = input else {
        return String::new();
    };
    const KEYS: &[&str] = &[
        "command",
        "cmd",
        "file_path",
        "path",
        "pattern",
        "url",
        "query",
        "description",
        "prompt",
    ];
    for k in KEYS {
        match v.get(k) {
            Some(Value::String(s)) if !s.trim().is_empty() => return one_line(s),
            Some(Value::Array(a)) if !a.is_empty() => {
                let parts: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
                if !parts.is_empty() {
                    return one_line(&parts.join(" "));
                }
            }
            _ => {}
        }
    }
    match v {
        Value::String(s) => one_line(s),
        Value::Null => String::new(),
        other => one_line(&other.to_string()),
    }
}

/// Text of a string, or of the text parts of a block list.
fn block_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|b| match b {
                Value::String(s) => Some(s.as_str()),
                _ => b.get("text").and_then(Value::as_str),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// Codex function output: a plain string, a JSON string `{"output": ...}`,
/// or an object with `content`.
fn codex_output(out: Option<&Value>) -> String {
    match out {
        Some(Value::String(s)) => match serde_json::from_str::<Value>(s) {
            Ok(Value::Object(o)) => match o.get("output") {
                Some(Value::String(inner)) => inner.clone(),
                _ => s.clone(),
            },
            _ => s.clone(),
        },
        Some(o @ Value::Object(_)) => match o.get("content").or_else(|| o.get("output")) {
            c @ Some(_) => block_text(c),
            None => o.to_string(),
        },
        Some(Value::Array(_)) => block_text(out),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_counts_characters() {
        assert_eq!(cap("한국어abc", 3), ("한국어".to_string(), true));
        assert_eq!(cap("abc", 3), ("abc".to_string(), false));
    }

    #[test]
    fn input_summary_prefers_known_keys() {
        let v: Value = serde_json::json!({"command": ["git", "status"]});
        assert_eq!(input_summary(Some(&v)), "git status");
        let v: Value = serde_json::json!({"other": 1});
        assert_eq!(input_summary(Some(&v)), "{\"other\":1}");
    }
}
