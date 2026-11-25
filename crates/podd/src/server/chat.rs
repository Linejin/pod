//! In-memory views of a selected local terminal's authenticated Codex session.
//! Only proxies an ALREADY RUNNING app-server: never starts/resumes a thread,
//! reads rollout files, injects PTY input, logs content or answers approvals.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket, protocol::WebSocketConfig};
use uds_windows::UnixStream;

use super::{Daemon, terminal::Terminal};
use crate::protocol::*;

const LIMIT: usize = 1024 * 1024;
const MAX_TEXT: usize = 32 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Binding {
    agent: String,
    session: String,
    captured: u64,
}

#[derive(Default)]
struct View {
    ticket: Option<String>,
    input_revision: u64,
    awaiting_stop: Option<String>,
    /// Retain the one consumed capability, never the submitted text.
    consumed: Option<String>,
    receipt: Option<ChatReceipt>,
    uncertain: bool,
}

/// Serialize Pod's PTY writes with a chat submission. No bytes/text are kept.
/// A CLI input invalidates chat capabilities until a provider completion hook.
#[derive(Default)]
pub(super) struct InputGuard {
    revision: u64,
    ready: bool,
    expected_turn: Option<String>,
    completed_turn: Option<String>,
    draft: pod_orch::wake::DraftTracker,
}

impl InputGuard {
    pub(super) fn cli(&mut self, bytes: &[u8]) {
        if self.draft.feed(bytes, crate::now_ms()) {
            self.revision = self.revision.wrapping_add(1);
            self.ready = false;
            self.expected_turn = None;
        }
    }

    fn settled(&mut self) {
        self.ready = !self.draft.draft();
    }

    fn start(&mut self, turn: Option<&str>) {
        self.ready = false;
        self.expected_turn = turn.map(str::to_owned);
    }

    fn stop(&mut self, turn: Option<&str>) {
        if turn.is_some() && self.expected_turn.as_deref() == turn {
            self.completed_turn = self.expected_turn.take();
            self.settled();
        }
    }
}

impl View {
    fn state_after_hooks(&mut self, state: ChatState, completed_turn: Option<&str>) -> ChatState {
        if let Some(expected) = &self.awaiting_stop {
            if completed_turn == Some(expected.as_str()) {
                self.awaiting_stop = None;
            } else if state == ChatState::Idle {
                return ChatState::Working;
            }
        }
        state
    }

    fn transmit(
        &mut self,
        ticket: &str,
        write: impl FnOnce() -> Option<String>,
    ) -> Result<ChatReceipt, RpcError> {
        if self.consumed.as_deref() == Some(ticket) {
            return self
                .receipt
                .clone()
                .ok_or_else(|| error("이 전송은 이미 시도했습니다."));
        }
        if self.uncertain || self.ticket.as_deref() != Some(ticket) {
            return Err(error("전송 권한이 만료되었습니다."));
        }
        self.consumed = self.ticket.take();
        self.uncertain = true;
        let turn = write();
        let receipt = ChatReceipt {
            outcome: if turn.is_some() {
                "accepted"
            } else {
                "unknown"
            }
            .into(),
            turn,
        };
        self.uncertain = receipt.outcome == "unknown";
        self.receipt = Some(receipt.clone());
        Ok(receipt)
    }
}

type Records = HashMap<String, (Binding, Arc<Mutex<View>>)>;
fn views() -> &'static Mutex<Records> {
    static VIEWS: OnceLock<Mutex<Records>> = OnceLock::new();
    VIEWS.get_or_init(Default::default)
}

pub(super) fn note_hook(terminal: &str, agent: &str, payload: &Value) {
    let Some(session) = payload
        .get("session_id")
        .and_then(Value::as_str)
        .filter(|id| super::sessions::valid_session_id(id))
    else {
        return;
    };
    let mut all = views().lock().unwrap();
    // Bound admission; fail closed rather than evict a replay fence.
    if all.len() >= 256 && !all.contains_key(terminal) {
        return;
    }
    if all
        .get(terminal)
        .is_none_or(|(b, _)| b.agent != agent || b.session != session)
    {
        all.insert(
            terminal.into(),
            (
                Binding {
                    agent: agent.into(),
                    session: session.into(),
                    captured: crate::now_ms(),
                },
                Arc::new(Mutex::new(View::default())),
            ),
        );
    }
}

pub(super) fn hook(d: &Daemon, terminal: &str, agent: &str, event: &str, payload: &Value) {
    // Child hooks are not evidence about the CLI's selected conversation.
    if !matches!(
        event,
        "SessionStart" | "UserPromptSubmit" | "Stop" | "Interrupt"
    ) || payload.get("agent_id").is_some_and(|id| !id.is_null())
        || !payload
            .get("session_id")
            .and_then(Value::as_str)
            .is_some_and(super::sessions::valid_session_id)
    {
        return;
    }
    note_hook(terminal, agent, payload);
    if let Ok(t) = d.resolve(&TerminalRef::id(terminal)) {
        let mut input = t.chat_input.lock().unwrap();
        let turn = payload
            .get("turn_id")
            .and_then(Value::as_str)
            .filter(|id| super::sessions::valid_session_id(id));
        match event {
            "SessionStart" if input.revision == 0 && input.expected_turn.is_none() => {
                input.settled()
            }
            "Stop" => input.stop(turn),
            "UserPromptSubmit" => {
                input.start(turn);
                input.revision = input.revision.wrapping_add(1);
            }
            "Interrupt" => input.start(None),
            _ => {}
        }
    }
}

fn error(message: &str) -> RpcError {
    RpcError::new(codes::INVALID_PARAMS, message)
}

type Selected = (Arc<Terminal>, Binding, Arc<Mutex<View>>);
fn selected(d: &Daemon, terminal: &str) -> Result<Selected, RpcError> {
    let t = d.resolve(&TerminalRef {
        id: Some(terminal.into()),
        name: None,
    })?;
    if !t.is_running() {
        return Err(error("터미널이 종료되었습니다. CLI에서 상태를 확인하세요."));
    }
    let (binding, view) = views()
        .lock()
        .unwrap()
        .get(terminal)
        .cloned()
        .ok_or_else(|| {
            error("세션 확인 불가: 이 터미널의 인증된 세션 훅이 필요합니다. CLI를 사용하세요.")
        })?;
    let other_owners: Vec<String> = views()
        .lock()
        .unwrap()
        .iter()
        .filter(|(id, (b, _))| {
            id.as_str() != terminal && b.agent == binding.agent && b.session == binding.session
        })
        .map(|(id, _)| id.clone())
        .collect();
    if other_owners.iter().any(|id| {
        d.resolve(&TerminalRef {
            id: Some(id.clone()),
            name: None,
        })
        .is_ok_and(|other| other.is_running())
    }) {
        return Err(error(
            "같은 세션을 소유한 다른 Pod 터미널이 있습니다. 채팅 연결을 거절합니다.",
        ));
    }
    Ok((t, binding, view))
}

fn current(t: &Terminal, binding: &Binding) -> Result<(), RpcError> {
    if !t.is_running()
        || views()
            .lock()
            .unwrap()
            .get(&t.id)
            .is_none_or(|(b, _)| b != binding)
    {
        return Err(error("세션 소유권이 변경되었습니다. CLI에서 확인하세요."));
    }
    owner(t, binding).map(|_| ())
}

/// Process ownership is checked afresh, independently of opt-in discovery and
/// its cwd/timing guesses. No session store or unrelated conversation is read.
fn owner(t: &Terminal, b: &Binding) -> Result<(PathBuf, Option<String>), RpcError> {
    process_owner(
        &pod_discover::procs::snapshot(),
        &t.id,
        t.pid,
        t.holder_pid,
        b,
    )
}

fn process_owner(
    procs: &[pod_discover::procs::ProcInfo],
    terminal: &str,
    pid: u32,
    holder_pid: u32,
    b: &Binding,
) -> Result<(PathBuf, Option<String>), RpcError> {
    if b.agent != "codex" {
        return Err(error(
            "이 에이전트의 실행 중 CLI 연결은 미지원입니다. Claude Code의 print/resume은 별도 작성자를 만들므로 사용하지 않습니다.",
        ));
    }
    let mut agents = pod_discover::procs::find_agents(procs);
    pod_discover::procs::mark_pod_terminals(
        &mut agents,
        procs,
        &[(terminal.into(), vec![pid, holder_pid])],
    );
    let owned: Vec<_> = agents
        .iter()
        .filter(|a| a.pod_terminal.as_deref() == Some(terminal))
        .collect();
    if owned.len() != 1 {
        return Err(error(
            "터미널 소유권을 확인할 수 없거나 여러 에이전트가 실행 중입니다.",
        ));
    }
    let a = owned[0];
    if a.agent != Some(pod_discover::Agent::Codex) || a.start_ms == 0 || a.start_ms > b.captured {
        return Err(error("에이전트가 변경되었습니다. 새 세션 훅을 기다리세요."));
    }
    let candidates: Vec<_> = procs
        .iter()
        .filter(|p| a.pids.contains(&p.pid) && p.name.eq_ignore_ascii_case("codex.exe"))
        .filter(|p| !pod_discover::procs::find_agents(std::slice::from_ref(*p)).is_empty())
        .collect();
    if candidates.len() != 1 {
        return Err(error("Codex CLI 프로세스를 하나로 확정할 수 없습니다."));
    }
    for p in candidates {
        if p.start_ms == 0 || p.start_ms > b.captured {
            return Err(error(
                "Codex 프로세스가 교체되었습니다. 새 세션 훅이 필요합니다.",
            ));
        }
        let args = pod_discover::procs::split_cmdline(p.cmdline.as_deref().unwrap_or(""));
        let Some(exe) = args
            .first()
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_file())
        else {
            continue;
        };
        let socket = proxy_socket(&args)?;
        return Ok((exe, socket));
    }
    Err(error(
        "Codex 실행 파일과 로컬 App Server 연결을 확인할 수 없습니다.",
    ))
}

fn proxy_socket(args: &[String]) -> Result<Option<String>, RpcError> {
    if args.iter().any(|a| {
        matches!(a.as_str(), "--no-daemon" | "--profile")
            || a.starts_with("--profile=")
            || a.starts_with("-p")
    }) {
        return Err(error(
            "독립 실행 또는 별도 프로필 Codex는 채팅 연결 미지원입니다.",
        ));
    }
    for (i, arg) in args.iter().enumerate() {
        let remote = if arg == "--remote" {
            Some(
                args.get(i + 1)
                    .ok_or_else(|| error("Codex remote 경로 누락"))?
                    .as_str(),
            )
        } else {
            arg.strip_prefix("--remote=")
        };
        if let Some(remote) = remote {
            let path = remote
                .strip_prefix("unix://")
                .filter(|p| !p.is_empty() && Path::new(p).is_absolute())
                .ok_or_else(|| {
                    error("채팅 연결은 로컬 기본 App Server 또는 명시적 unix 소켓만 지원합니다.")
                })?;
            return Ok(Some(path.into()));
        }
    }
    Err(error(
        "CLI의 App Server 경로를 확인할 수 없습니다. 명시적인 --remote unix://절대경로 연결만 지원합니다.",
    ))
}

struct Rpc {
    io: WebSocket<UnixStream>,
    next: u64,
    deadline: Instant,
    #[cfg(test)]
    finished: std::collections::HashSet<String>,
}
impl Rpc {
    fn connect(_exe: &Path, socket: Option<&str>, _cwd: &str) -> Result<(Self, String), RpcError> {
        let path = match socket {
            Some(s) => PathBuf::from(s),
            None => std::env::var_os("CODEX_HOME")
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".codex"))
                })
                .ok_or_else(|| error("Codex 홈 경로를 확인할 수 없습니다."))?
                .join("app-server-control")
                .join("app-server-control.sock"),
        };
        let stream = UnixStream::connect(path).map_err(|_| {
            error("실행 중인 로컬 Codex App Server에 연결할 수 없습니다. CLI에서 계속하세요.")
        })?;
        stream
            .set_read_timeout(Some(Duration::from_secs(8)))
            .map_err(|_| error("소켓 시간 제한 설정 실패"))?;
        stream
            .set_write_timeout(Some(Duration::from_secs(8)))
            .map_err(|_| error("소켓 시간 제한 설정 실패"))?;
        let config = WebSocketConfig::default()
            .max_message_size(Some(LIMIT))
            .max_frame_size(Some(LIMIT));
        let (io, _) =
            tungstenite::client::client_with_config("ws://localhost/", stream, Some(config))
                .map_err(|_| error("Codex 로컬 소켓 핸드셰이크 실패"))?;
        let mut rpc = Self {
            io,
            next: 1,
            deadline: Instant::now() + Duration::from_secs(8),
            #[cfg(test)]
            finished: Default::default(),
        };
        let init = rpc.call(
            "initialize",
            json!({"clientInfo":{"name":"pod_chat","version":env!("CARGO_PKG_VERSION")}}),
        )?;
        rpc.io
            .send(Message::Text(
                json!({"method":"initialized"}).to_string().into(),
            ))
            .map_err(|_| error("Codex 연결 끊김"))?;
        let version = init
            .get("userAgent")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        // Tested protocol shape; fail closed for older/unknown versions.
        if version
            .split_whitespace()
            .next()
            .and_then(|v| v.rsplit('/').next())
            != Some("0.172.0")
        {
            return Err(error("지원 확인된 Codex App Server 버전은 0.172.0입니다."));
        }
        Ok((rpc, version))
    }

    fn call(&mut self, method: &str, params: Value) -> Result<Value, RpcError> {
        self.deadline = Instant::now() + Duration::from_secs(8);
        let id = self.next;
        self.next += 1;
        self.io
            .send(Message::Text(
                json!({"id":id,"method":method,"params":params})
                    .to_string()
                    .into(),
            ))
            .map_err(|_| error("Codex 연결 끊김. 전송을 자동 재시도하지 않습니다."))?;
        for _ in 0..256 {
            let left = self.deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(error("Codex 응답 시간 초과"));
            }
            self.io
                .get_ref()
                .set_read_timeout(Some(left))
                .map_err(|_| error("소켓 시간 제한 설정 실패"))?;
            let frame = self
                .io
                .read()
                .map_err(|_| error("Codex 응답 시간 초과 또는 연결 끊김. CLI에서 확인하세요."))?;
            let Message::Text(line) = frame else { continue };
            let value: Value =
                serde_json::from_str(&line).map_err(|_| error("Codex 응답 형식 미지원"))?;
            #[cfg(test)]
            if value["method"] == "turn/completed"
                && let Some(turn) = value["params"]["turn"]["id"].as_str()
            {
                self.finished.insert(turn.into());
            }
            // Never answer a server request (especially approvals) or retain
            // unrelated notifications, tool outputs or reasoning.
            if value.get("id").and_then(Value::as_u64) != Some(id) || value.get("method").is_some()
            {
                continue;
            }
            if value.get("error").is_some() {
                return Err(error(
                    "Codex 요청 거절: 세션/버전/상태를 CLI에서 확인하세요.",
                ));
            }
            return value
                .get("result")
                .cloned()
                .ok_or_else(|| error("Codex 응답 형식 미지원"));
        }
        Err(error("Codex 응답 한도 초과"))
    }

    fn metadata(&mut self, b: &Binding, cwd: &str) -> Result<ChatState, RpcError> {
        let result = self.call(
            "thread/read",
            json!({"threadId":b.session,"includeTurns":false}),
        )?;
        metadata(&result, &b.session, cwd)
    }

    fn history(&mut self, b: &Binding, cwd: &str) -> Result<(Vec<ChatMessage>, bool), RpcError> {
        // Paginated stores have a bounded page API. Legacy persisted threads
        // expose the documented includeTurns read instead; neither resumes.
        if let Ok(page) = self.call(
            "thread/items/list",
            json!({"threadId":b.session,"sortDirection":"desc","limit":100}),
        ) {
            return Ok((messages(&page)?, !page["nextCursor"].is_null()));
        }
        let history = self.call(
            "thread/read",
            json!({"threadId":b.session,"includeTurns":true}),
        )?;
        metadata(&history, &b.session, cwd)?;
        let entries: Vec<Value> = history["thread"]["turns"]
            .as_array()
            .into_iter()
            .flatten()
            .rev()
            .flat_map(|turn| turn["items"].as_array().into_iter().flatten().rev())
            .take(101)
            .map(|item| json!({"item":item}))
            .collect();
        let truncated = entries.len() > 100;
        Ok((
            messages(&json!({"data":entries.into_iter().take(100).collect::<Vec<_>>()}))?,
            truncated,
        ))
    }
}

fn metadata(result: &Value, session: &str, cwd: &str) -> Result<ChatState, RpcError> {
    let thread = &result["thread"];
    if thread["id"].as_str() != Some(session)
        || thread["cwd"].as_str().is_none_or(|p| {
            crate::git::normalize(Path::new(p)) != crate::git::normalize(Path::new(cwd))
        })
    {
        return Err(error(
            "세션 ID 또는 작업 경로 불일치: 대화를 표시하지 않습니다.",
        ));
    }
    match thread["status"]["type"].as_str() {
        Some("idle") => Ok(ChatState::Idle),
        Some("active") => {
            let flags = thread["status"]["activeFlags"].as_array();
            if flags.is_some_and(|f| !f.is_empty()) {
                Ok(ChatState::Approval)
            } else {
                Ok(ChatState::Working)
            }
        }
        _ => Err(error(
            "동일 App Server에 실행 중인 세션이 없습니다. CLI에서 계속하세요.",
        )),
    }
}

fn messages(result: &Value) -> Result<Vec<ChatMessage>, RpcError> {
    let entries = result["data"]
        .as_array()
        .ok_or_else(|| error("대화 페이지 형식 미지원"))?;
    let mut out = Vec::new();
    let mut bytes = 0;
    for entry in entries {
        let item = &entry["item"];
        let (role, text) = match item["type"].as_str() {
            Some("agentMessage") => (
                ChatRole::Assistant,
                item["text"].as_str().unwrap_or("").to_string(),
            ),
            Some("userMessage") => (
                ChatRole::User,
                item["content"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|v| v["type"] == "text")
                    .filter_map(|v| v["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            _ => continue,
        };
        bytes += text.len();
        if bytes > LIMIT / 2 {
            return Err(error("대화 표시 크기 한도 초과. CLI를 사용하세요."));
        }
        let Some(id) = item["id"].as_str() else {
            return Err(error("메시지 ID 없음"));
        };
        out.push(ChatMessage {
            id: id.into(),
            role,
            text,
        });
    }
    out.reverse(); // requested newest-first; display chronological order
    Ok(out)
}

pub(super) async fn read(d: Arc<Daemon>, p: ChatReadParams) -> Result<ChatSnapshot, RpcError> {
    let (t, b, view) = selected(&d, &p.terminal)?;
    super::tasks::blocking(move || {
        let mut v = view.lock().unwrap();
        if p.session.as_ref().is_some_and(|s| s != &b.session) {
            return Err(error(
                "세션이 변경되었습니다. 기존 채팅과 초안은 새 세션으로 전송하지 않습니다.",
            ));
        }
        let (exe, socket) = owner(&t, &b)?;
        let (mut rpc, version) = Rpc::connect(&exe, socket.as_deref(), &t.cwd)?;
        let state = rpc.metadata(&b, &t.cwd)?;
        let (messages, truncated) = rpc.history(&b, &t.cwd)?;
        current(&t, &b)?;
        let input = t.chat_input.lock().unwrap();
        // A momentarily idle snapshot/history is not proof the submitted turn
        // completed. Only a later authenticated provider Stop opens the gate.
        let state = v.state_after_hooks(state, input.completed_turn.as_deref());
        if input.revision != v.input_revision {
            v.ticket = None;
        }
        if state == ChatState::Idle
            && input.ready
            && !t.human_draft()
            && !v.uncertain
            && v.ticket.is_none()
        {
            v.ticket = Some(super::status::new_token().map_err(|_| error("전송 권한 생성 실패"))?);
            v.input_revision = input.revision;
        }
        let ticket = (state == ChatState::Idle && input.ready && !t.human_draft() && !v.uncertain)
            .then(|| v.ticket.clone())
            .flatten();
        let notice = if v.uncertain {
            "이전 전송 결과 확인 불가. 자동 재전송하지 않습니다. CLI에서 확인하세요."
        } else if state == ChatState::Approval {
            "승인 또는 사용자 입력 대기 — CLI에서 처리하세요."
        } else if state == ChatState::Working {
            "응답 중 — 완료 후 후속 메시지를 보낼 수 있습니다."
        } else if !input.ready || t.human_draft() {
            "CLI 입력 또는 완료 훅 확인 대기입니다. CLI에서 마무리하세요."
        } else {
            "확인된 로컬 Codex 세션 · 대화는 메모리에만 표시됩니다."
        };
        Ok(ChatSnapshot {
            session: b.session,
            cwd: t.cwd.clone(),
            provider: "Codex".into(),
            version,
            state,
            messages,
            truncated,
            ticket,
            notice: notice.into(),
        })
    })
    .await?
}

pub(super) async fn send(d: Arc<Daemon>, p: ChatSendParams) -> Result<ChatReceipt, RpcError> {
    if p.text.trim().is_empty() || p.text.len() > MAX_TEXT {
        return Err(error("메시지는 1~32768 바이트여야 합니다."));
    }
    let (t, b, view) = selected(&d, &p.terminal)?;
    super::tasks::blocking(move || {
        let mut v = view.lock().unwrap();
        if b.session != p.session {
            return Err(error("세션 불일치"));
        }
        if v.consumed.as_ref() == Some(&p.ticket) {
            return v
                .receipt
                .clone()
                .ok_or_else(|| error("이 전송은 이미 시도했습니다. CLI에서 확인하세요."));
        }
        if v.uncertain || v.ticket.as_ref() != Some(&p.ticket) {
            return Err(error("전송 권한이 만료되었습니다. 다시 확인하세요."));
        }
        let (exe, socket) = owner(&t, &b)?;
        let (mut rpc, _) = Rpc::connect(&exe, socket.as_deref(), &t.cwd)?;
        let mut input = t.chat_input.lock().unwrap();
        if !input.ready || input.revision != v.input_revision || v.awaiting_stop.is_some() {
            return Err(error(
                "CLI 입력 또는 이전 전송 확인 중입니다. CLI에서 확인하세요.",
            ));
        }
        if rpc.metadata(&b, &t.cwd)? != ChatState::Idle || t.human_draft() {
            return Err(error("응답/승인/CLI 입력 중에는 보내지 않습니다."));
        }
        current(&t, &b)?;
        // Fence BEFORE the write. Neither transport failures nor duplicate
        // clients may replay an uncertain prompt. No prompt text is retained.
        let receipt = v.transmit(&p.ticket, || {
            rpc.call(
                "turn/start",
                json!({"threadId":b.session,
                "input":[{"type":"text","text":p.text}], "clientUserMessageId":p.ticket}),
            )
            .ok()
            .and_then(|r| r["turn"]["id"].as_str().map(str::to_owned))
        })?;
        // Only the matching authenticated Stop can reopen the writer gate.
        input.start(receipt.turn.as_deref());
        v.awaiting_stop = receipt.turn.clone();
        Ok(receipt)
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Explicit opt-in. Uses only a new provider thread in a temporary
    /// directory. No existing conversation or auth file is read by the test.
    #[test]
    #[ignore = "live provider: set POD_CHAT_LIVE_CODEX to the native codex.exe"]
    fn live_codex_shared_session_followup() {
        use pod_process::bounded::{LineLimits, LineSession};
        let exe = PathBuf::from(
            std::env::var_os("POD_CHAT_LIVE_CODEX").expect("explicit live executable"),
        );
        let root = std::env::temp_dir().join(format!(
            "pod-chat-live-{}-{}",
            std::process::id(),
            crate::now_ms()
        ));
        std::fs::create_dir_all(&root).unwrap();
        // Let Codex create and secure the socket parent itself.
        let socket = root.join("private").join("s");
        let mut command = std::process::Command::new(&exe);
        command
            .args([
                "app-server",
                "--listen",
                &format!("unix://{}", socket.display()),
            ])
            .current_dir(&root);
        let server = LineSession::spawn(
            &mut command,
            LineLimits {
                max_line: LIMIT,
                max_total: LIMIT as u64,
            },
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        while !socket.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
        let cwd = root.to_str().unwrap();
        let (mut cli, version) = Rpc::connect(&exe, socket.to_str(), cwd).expect("live initialize");
        eprintln!("live initialized: {version}");
        let started = cli
            .call(
                "thread/start",
                json!({"cwd":cwd,"sandbox":"read-only","approvalPolicy":"on-request"}),
            )
            .expect("new isolated test thread");
        let id = started["thread"]["id"].as_str().unwrap().to_owned();
        let binding = Binding {
            agent: "codex".into(),
            session: id.clone(),
            captured: crate::now_ms(),
        };
        for prompt in [
            "Reply exactly POD_CHAT_FIRST. Do not use tools.",
            "Reply exactly POD_CHAT_SECOND. Do not use tools.",
        ] {
            let (mut chat, _) = Rpc::connect(&exe, socket.to_str(), cwd).unwrap();
            assert_eq!(chat.metadata(&binding, cwd).unwrap(), ChatState::Idle);
            let turn = chat
                .call(
                    "turn/start",
                    json!({"threadId":id,"input":[{"type":"text","text":prompt}]}),
                )
                .expect("live follow-up");
            assert!(turn["turn"]["id"].is_string());
            let deadline = Instant::now() + Duration::from_secs(90);
            loop {
                let state = cli.metadata(&binding, cwd).unwrap();
                if state == ChatState::Idle
                    && cli.finished.contains(turn["turn"]["id"].as_str().unwrap())
                {
                    break;
                }
                assert!(Instant::now() < deadline, "live provider did not complete");
                std::thread::sleep(Duration::from_millis(500));
            }
        }
        let (messages, _) = cli.history(&binding, cwd).expect("live history");
        assert_eq!(
            messages.iter().filter(|m| m.role == ChatRole::User).count(),
            2
        );
        assert!(
            messages
                .iter()
                .any(|m| m.role == ChatRole::Assistant && m.text.contains("POD_CHAT_SECOND"))
        );
        drop(cli);
        let (mut reconnected, _) = Rpc::connect(&exe, socket.to_str(), cwd).unwrap();
        assert_eq!(
            reconnected.metadata(&binding, cwd).unwrap(),
            ChatState::Idle
        );
        eprintln!(
            "live provider: same thread, two user messages, response, reconnect verified (not a TUI/UI test)"
        );
        drop(reconnected);
        drop(server);
    }

    #[test]
    fn codex_fixture_excludes_tools_and_reasoning() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/chat/codex-items.json"))
                .unwrap();
        let messages = messages(&fixture).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, ChatRole::User);
        assert_eq!(messages[1].text, "Fixture response");
        assert!(
            !serde_json::to_string(&messages)
                .unwrap()
                .contains("PRIVATE")
        );
    }

    #[test]
    fn identity_cwd_running_and_approval_are_checked() {
        let mut f = json!({"thread":{"id":"session-a","cwd":"C:/pod/task-a","status":{"type":"active","activeFlags":[]}}});
        assert_eq!(
            metadata(&f, "session-a", "C:/pod/task-a").unwrap(),
            ChatState::Working
        );
        assert!(metadata(&f, "session-b", "C:/pod/task-a").is_err());
        assert!(metadata(&f, "session-a", "C:/pod/task-b").is_err());
        f["thread"]["status"]["activeFlags"] = json!(["waitingOnApproval"]);
        assert_eq!(
            metadata(&f, "session-a", "C:/pod/task-a").unwrap(),
            ChatState::Approval
        );
        f["thread"]["status"] = json!({"type":"notLoaded"});
        assert!(metadata(&f, "session-a", "C:/pod/task-a").is_err());
    }

    #[test]
    fn concurrent_panels_send_one_prompt_and_unknown_is_fenced() {
        for success in [true, false] {
            let view = Arc::new(Mutex::new(View {
                ticket: Some("one-use".into()),
                ..Default::default()
            }));
            let writes = Arc::new(AtomicUsize::new(0));
            let workers: Vec<_> = (0..8)
                .map(|_| {
                    let view = view.clone();
                    let writes = writes.clone();
                    std::thread::spawn(move || {
                        view.lock()
                            .unwrap()
                            .transmit("one-use", || {
                                writes.fetch_add(1, Ordering::SeqCst);
                                success.then(|| "turn-a".into())
                            })
                            .unwrap()
                            .outcome
                    })
                })
                .collect();
            for w in workers {
                assert_eq!(
                    w.join().unwrap(),
                    if success { "accepted" } else { "unknown" }
                );
            }
            assert_eq!(writes.load(Ordering::SeqCst), 1);
            assert!(
                view.lock()
                    .unwrap()
                    .transmit("other-ticket", || panic!("must not write"))
                    .is_err()
            );
            // After restart no capability is recognized, regardless of prior outcome.
            assert!(
                View::default()
                    .transmit("one-use", || panic!("must not replay"))
                    .is_err()
            );
        }
    }

    #[test]
    fn cli_writes_invalidate_tickets_until_authenticated_completion() {
        let mut gate = InputGuard::default();
        assert!(!gate.ready);
        gate.settled();
        assert!(gate.ready);
        let ticket_revision = gate.revision;
        gate.cli(b"a draft");
        assert!(!gate.ready);
        assert_ne!(ticket_revision, gate.revision);
        gate.settled();
        assert!(!gate.ready, "completion cannot discard a CLI draft");
        gate.cli(b"\r");
        assert!(
            !gate.ready,
            "Enter is not proof the provider received input"
        );
        gate.stop(Some("old-turn"));
        assert!(!gate.ready);
        gate.start(Some("new-turn"));
        gate.stop(Some("old-turn"));
        assert!(!gate.ready, "late completion cannot release a new prompt");
        gate.stop(Some("new-turn"));
        assert!(gate.ready);
        let revision = gate.revision;
        gate.cli(b"\x1b[I");
        assert!(gate.ready);
        assert_eq!(
            revision, gate.revision,
            "focus reports do not take writer ownership"
        );
    }

    #[test]
    fn transient_idle_does_not_open_a_second_turn() {
        let mut v = View {
            awaiting_stop: Some("new-turn".into()),
            ..Default::default()
        };
        assert_eq!(
            v.state_after_hooks(ChatState::Idle, Some("old-turn")),
            ChatState::Working
        );
        assert!(v.awaiting_stop.is_some());
        assert_eq!(
            v.state_after_hooks(ChatState::Approval, None),
            ChatState::Approval
        );
        assert_eq!(
            v.state_after_hooks(ChatState::Idle, Some("new-turn")),
            ChatState::Idle
        );
        assert!(v.awaiting_stop.is_none());
    }

    #[test]
    fn process_fixture_rejects_shell_wrong_owner_and_replaced_binary() {
        use pod_discover::procs::ProcInfo;
        // Only existence is inspected; this fixture never runs the executable.
        let exe = std::env::current_exe().unwrap();
        let b = Binding {
            agent: "codex".into(),
            session: "verified-hook".into(),
            captured: 30,
        };
        let shell = ProcInfo {
            pid: 10,
            name: "powershell.exe".into(),
            start_ms: 10,
            ..Default::default()
        };
        let cli = ProcInfo {
            pid: 11,
            ppid: 10,
            name: "codex.exe".into(),
            start_ms: 20,
            cmdline: Some(format!(
                "\"{}\" --remote unix://C:/private/socket",
                exe.display()
            )),
            ..Default::default()
        };
        assert!(process_owner(std::slice::from_ref(&shell), "a", 10, 9, &b).is_err());
        assert!(process_owner(&[shell.clone(), cli.clone()], "a", 99, 98, &b).is_err());
        assert!(process_owner(&[shell.clone(), cli.clone()], "a", 10, 9, &b).is_ok());
        let mut replaced = cli.clone();
        replaced.start_ms = 40;
        assert!(process_owner(&[shell.clone(), replaced], "a", 10, 9, &b).is_err());
        let mut second = cli.clone();
        second.pid = 12;
        assert!(process_owner(&[shell, cli, second], "a", 10, 9, &b).is_err());
    }

    #[test]
    fn selected_hooks_are_isolated_and_claude_is_not_a_codex_session() {
        let claude: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/chat/claude-hook.json"))
                .unwrap();
        note_hook("chat-test-a", "claude", &claude);
        note_hook("chat-test-b", "codex", &json!({"session_id":"codex-b"}));
        let all = views().lock().unwrap();
        assert_eq!(all["chat-test-a"].0.agent, "claude");
        assert_ne!(all["chat-test-a"].0.session, all["chat-test-b"].0.session);
        let old = all["chat-test-b"].1.clone();
        drop(all);
        old.lock().unwrap().ticket = Some("old-ticket".into());
        note_hook("chat-test-b", "codex", &json!({"session_id":"codex-new"}));
        assert!(
            views().lock().unwrap()["chat-test-b"]
                .1
                .lock()
                .unwrap()
                .ticket
                .is_none()
        );
    }

    #[test]
    fn only_local_verified_proxy_routes_are_accepted() {
        let args = |s: &[&str]| s.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(proxy_socket(&args(&["codex.exe"])).is_err());
        assert_eq!(
            proxy_socket(&args(&["codex.exe", "--remote", "unix://C:/private/sock"])).unwrap(),
            Some("C:/private/sock".into())
        );
        for route in [
            "ws://localhost:4500",
            "wss://example.com",
            "unix://relative",
            "unix://",
        ] {
            assert!(proxy_socket(&args(&["codex.exe", "--remote", route])).is_err());
        }
        assert!(proxy_socket(&args(&["codex.exe", "--no-daemon"])).is_err());
        assert!(proxy_socket(&args(&["codex.exe", "--profile=other"])).is_err());
    }
}
