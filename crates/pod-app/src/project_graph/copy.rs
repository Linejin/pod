//! Korean copy of the project agent graph (feature-local, like orch_ui's `ko`).

use super::model::{EdgeKind, ParentNote};

/// The sidebar action and the panel's tab name.
pub const ACTION: &str = "에이전트 그래프";
pub const GRAPH_NAME: &str = "프로젝트 에이전트 그래프";
pub const HINT: &str = "이 저장소 작업의 에이전트 터미널과, podd가 기록한 시작 관계(작업 시작 · pod run)만 연결합니다. 노드를 누르거나 Enter/Space로 펼쳐 상세를 보고, 카드 상단이나 Escape로 접습니다. 빈 곳을 끌어 이동하고 Ctrl+휠·+/-로 확대·축소합니다.";
pub const LEGEND_TASK: &str = "작업 시작";
pub const LEGEND_RUN: &str = "pod run";
pub const EMPTY_TITLE: &str = "이 프로젝트에 에이전트가 없습니다";
pub const EMPTY_BODY: &str =
    "작업을 만들어 에이전트를 시작하면 여기에 표시됩니다. 일반 셸 터미널은 그래프에 넣지 않습니다.";
pub const UNKNOWN_TITLE: &str = "등록된 저장소가 아닙니다";
pub const UNKNOWN_BODY: &str =
    "podd에 이 저장소가 없거나 제거되었습니다. 사이드바에서 다른 저장소를 고르세요.";
pub const CONNECTING: &str = "podd에 연결하는 중 — 아직 받은 목록이 없습니다.";
pub const DISCONNECTED: &str =
    "podd 연결 끊김 — 마지막으로 받은 상태이며 지금과 다를 수 있습니다. 다시 연결 중…";
pub const NO_STATUS: &str =
    "이 podd는 에이전트 상태를 보내지 않습니다 — 상태는 미확인으로 표시됩니다.";
pub const NOT_LISTED: &str = "podd 목록에 없음 — 열 수 없음";
pub const CONNECTIONS: &str = "연결";
pub const NO_CONNECTIONS: &str = "기록된 시작 관계가 없습니다. 각 에이전트는 따로 표시됩니다.";
pub const NO_TASK: &str = "작업 없음";
pub const NOT_LISTED_SHORT: &str = "목록에 없음";

// Detail card rows (only values the app actually has).
pub const ROW_KIND: &str = "종류";
pub const ROW_TASK: &str = "작업";
pub const ROW_GROUP: &str = "그룹";
pub const ROW_PARENT: &str = "상위";
pub const ROW_CHILDREN: &str = "하위";
pub const ROW_EVIDENCE: &str = "근거";
pub const ROW_DIAGNOSIS: &str = "진단";
pub const ROW_ACTIVITY: &str = "활동";
pub const ROOT: &str = "없음 (최상위)";
pub const DIAG_OK: &str = "기록 문제 없음";
pub const DIAG_NO_STATUS: &str = "podd가 이 에이전트의 상태를 보내지 않음";
pub const DIAG_DUPLICATE: &str = "중복된 터미널 ID — 첫 기록만 표시";
pub const DIAG_STALE: &str = "podd 연결 끊김 — 마지막으로 받은 상태";
pub const OPEN_TERMINAL: &str = "터미널 열기";
pub const ZOOM_TOOLS: &str = "그래프 확대·축소";
pub const ZOOM_IN: &str = "확대 (+)";
pub const ZOOM_OUT: &str = "축소 (-)";
pub const ZOOM_FIT: &str = "전체 맞춤: 모든 에이전트와 연결을 보이는 영역에 맞춤";
pub const ZOOM_FIT_SHORT: &str = "맞춤";

pub fn tab_name(repo: &str) -> String {
    format!("{ACTION} · {repo}")
}

pub fn graph_label(repo: &str, nodes: usize, edges: usize) -> String {
    format!("{repo} {GRAPH_NAME} · 에이전트 {nodes} · 연결 {edges}")
}

pub fn action_label(repo: &str) -> String {
    format!("{repo} {ACTION}")
}

pub fn action_tip(repo: &str) -> String {
    format!("{repo} 저장소의 에이전트, 연결, 작업 상태를 그래프로 보기")
}

pub fn summary(tasks: usize, nodes: usize, edges: usize) -> String {
    format!("작업 {tasks}개 · 에이전트 {nodes} · 연결 {edges}")
}

pub fn edge_kind(kind: EdgeKind) -> &'static str {
    match kind {
        EdgeKind::StartedTask => LEGEND_TASK,
        EdgeKind::RanTerminal => LEGEND_RUN,
    }
}

/// `Claude 리더 (t1) → Codex 검토 (t2) · 작업 시작`
pub fn edge_text(from: &str, to: &str, kind: EdgeKind) -> String {
    format!("{from} → {to} · {}", edge_kind(kind))
}

pub fn parent_text(parent: &str, kind: EdgeKind) -> String {
    format!("상위 {parent} · {}", edge_kind(kind))
}

pub fn children_text(n: usize) -> String {
    format!("하위 {n}")
}

pub fn note_text(note: &ParentNote) -> String {
    match note {
        ParentNote::Missing(p) => format!("상위 터미널 {p} 없음 (종료·제거됨)"),
        ParentNote::Shell(p) => format!("상위: 셸 터미널 {p} (그래프 밖)"),
        ParentNote::OtherProject(p) => format!("상위: 다른 프로젝트의 터미널 {p}"),
        ParentNote::SelfParent => "자기 자신을 상위로 기록 — 무시".into(),
        ParentNote::Cycle(p) => format!("{p}와 순환 관계 — 연결 생략"),
    }
}

/// The card's parent row: `리더 (c1) · 작업 시작`.
pub fn parent_value(parent: &str, kind: EdgeKind) -> String {
    format!("{parent} · {}", edge_kind(kind))
}

/// Status provenance podd reported: `출처 hook · 신뢰도 95%`.
pub fn evidence(source: Option<&str>, confidence: f32) -> String {
    format!(
        "출처 {} · 신뢰도 {:.0}%",
        source.unwrap_or("미확인"),
        confidence * 100.
    )
}

/// podd's blocked kind as the card's activity line (shown only when podd sent one).
pub fn blocked_activity(kind: &str) -> String {
    match kind {
        "permission" => "권한 승인 대기".into(),
        "question" => "질문에 답 대기".into(),
        "auth" => "인증 필요".into(),
        other => format!("사용자 확인 대기 ({other})"),
    }
}

pub fn open_terminal_label(name: &str, present: bool) -> String {
    if present {
        format!("{name} {OPEN_TERMINAL}")
    } else {
        format!("{name} {OPEN_TERMINAL} — podd 목록에 없어 열 수 없음")
    }
}

pub fn zoom_reset_label(zoom: f32) -> String {
    format!("현재 배율 {:.0}% — 눌러서 100%로 (0)", zoom * 100.)
}

pub fn expanded_text(open: bool) -> &'static str {
    if open { "상세 펼침" } else { "접힘" }
}

pub fn duplicates(ids: &[String]) -> String {
    format!("중복된 터미널 ID {} — 첫 기록만 표시", ids.join(", "))
}

pub fn cannot_open(id: &str) -> String {
    format!("{id} 터미널은 podd 목록에 없어 열 수 없습니다")
}

pub fn task_text(title: Option<&str>, group: Option<&str>) -> String {
    let task = title
        .map(|t| format!("작업 {t}"))
        .unwrap_or_else(|| NO_TASK.into());
    match group {
        Some(g) => format!("{task} · 그룹 {g}"),
        None => task,
    }
}

// ---- local folder entry point -------------------------------------------------

pub fn local_action_label(name: &str) -> String {
    format!("{name} 로컬 폴더 {ACTION}")
}

pub fn local_action_tip(name: &str) -> String {
    format!("{name} 폴더의 에이전트, 연결과 에이전트 기록 보기")
}

// ---- agent history (history.rs, history_view.rs) -----------------------------

pub const HISTORY: &str = "에이전트 기록";
pub const HISTORY_HINT: &str = "이 저장소의 작업에서 Pod가 실행한 에이전트(종료된 것 포함)와, 저장소·작업 폴더에서 찾은 Claude Code·Codex 세션을 최근 순으로 보여 줍니다. 다른 앱에서 시작한 세션도 같은 기록 폴더를 쓰면 표시됩니다.";
pub const HISTORY_HINT_LOCAL: &str = "이 폴더의 로컬 작업에서 Pod가 실행한 에이전트(종료된 것 포함)와, 이 폴더에서 찾은 Claude Code·Codex 세션을 최근 순으로 보여 줍니다. 다른 앱에서 시작한 세션도 같은 기록 폴더를 쓰면 표시됩니다.";
pub const HISTORY_EMPTY: &str = "이 프로젝트의 에이전트 기록이 없습니다.";
pub const HISTORY_LOADING: &str = "발견된 세션을 불러오는 중… Pod의 기록은 아래에 표시됩니다.";
pub const HISTORY_UNAVAILABLE: &str =
    "발견된 세션을 불러오지 못했습니다 — Pod의 기록만 표시합니다.";
pub const HISTORY_OFF: &str = "세션 찾기가 꺼져 있어(기본값) Pod의 기록만 표시합니다. 켜면 이 PC의 Claude Code·Codex 세션 기록(폴더, 시간, 제목)과 실행 중인 에이전트 프로세스를 읽기만 하고, 찾은 정보는 이 PC의 Pod에 저장합니다.";
/// A session podd ties to another app's terminal: nothing here can open or resume it.
pub const RUNNING_ELSEWHERE: &str = "다른 앱의 터미널에서 실행 중이라 Pod에서 열거나 재개할 수 없습니다. 그 앱에서 이어 가거나, 끝난 뒤 여기서 재개하세요.";

/// A session podd says runs in a Pod terminal this entry cannot open.
pub fn running_unlisted(terminal: &str) -> String {
    format!(
        "Pod 터미널 {terminal}에서 실행 중입니다. 그 터미널에서 이어 가거나, 끝난 뒤 재개하세요."
    )
}

/// The folded line's summary: what the list holds and whether discovery adds to it.
pub fn history_summary(pod: usize, outside: usize, discovery: Option<bool>) -> String {
    match discovery {
        Some(true) => format!("Pod {pod} · Pod 밖 {outside}"),
        Some(false) => format!("Pod {pod} · 세션 찾기 꺼짐"),
        None => format!("Pod {pod} · 발견된 세션 확인 중"),
    }
}

// ---- agent tree entry point (tree.rs) ------------------------------------------

pub const TREE_HISTORY: &str = "프로젝트 기록 보기";
pub const TREE_SESSIONS: &str = "발견된 세션 전체 보기";
pub const TREE_NO_PROJECT: &str = "프로젝트를 고르면 그 저장소·로컬 폴더의 지난 Pod 에이전트(종료된 것 포함)와 Pod 밖 Claude Code·Codex 세션을 볼 수 있습니다. 아래 트리에서 작업이나 터미널을 고르거나 사이드바에서 저장소를 고르세요. 프로젝트와 상관없이 이 PC의 세션 전체는 발견된 세션에서 봅니다.";

/// `pod 저장소` / `app 로컬 폴더`: whose history the agent tree offers.
pub fn tree_scope(label: &str, local: bool) -> String {
    if local {
        format!("현재 프로젝트: {label} 로컬 폴더")
    } else {
        format!("현재 프로젝트: {label} 저장소")
    }
}

pub fn tree_history_name(label: &str) -> String {
    format!("{label} {HISTORY} 보기 — Pod 에이전트(종료 포함)와 Pod 밖 세션")
}
pub const HISTORY_NOT_SCANNED: &str = "아직 세션을 찾지 않았습니다.";
pub const HISTORY_TRUNCATED: &str =
    "한도에 걸려 일부 세션 기록만 읽었습니다. 다시 찾으면 나머지를 읽습니다.";
pub const HISTORY_RETRY: &str = "다시 시도";
pub const HISTORY_RESCAN_NAME: &str = "세션 다시 찾기";
pub const RUNNING_POD: &str = "실행 중 (Pod)";
pub const EXITED: &str = "종료됨";
pub const LOST: &str = "연결 끊김";
pub const ORIGIN_POD: &str = "Pod";
pub const ORIGIN_OUTSIDE: &str = "Pod 밖 기록";

pub fn exited(code: i32) -> String {
    format!("{EXITED} (코드 {code})")
}

/// `Pod 밖 기록 (vscode)`: how the agent's store says it was started.
pub fn origin_outside(origin: &str) -> String {
    format!("{ORIGIN_OUTSIDE} ({origin})")
}

pub fn session_ref(agent: &str, short_id: &str) -> String {
    format!("{agent} 세션 {short_id}")
}

/// `마지막 활동 3분 전`.
pub fn last_activity(ms: Option<u64>, now: u64) -> String {
    let Some(ms) = ms else {
        return "마지막 활동 -".into();
    };
    let d = now.saturating_sub(ms) / 1000;
    let ago = match d {
        0..60 => "방금".to_string(),
        60..3600 => format!("{}분 전", d / 60),
        3600..86_400 => format!("{}시간 전", d / 3600),
        _ => format!("{}일 전", d / 86_400),
    };
    format!("마지막 활동 {ago}")
}

pub fn open_entry(title: &str) -> String {
    format!("{title} {OPEN_TERMINAL}")
}

pub fn resume_entry(title: &str) -> String {
    format!("{title} 세션 재개")
}

pub const HISTORY_UNFOLD: &str = "펼치기";
pub const HISTORY_FOLD: &str = "접기";

/// `에이전트 기록 · 3`
pub fn history_heading(n: usize) -> String {
    format!("{HISTORY} · {n}")
}

pub fn history_toggle_name(open: bool, n: usize) -> String {
    if open {
        format!("{HISTORY} {n}개 접기")
    } else {
        format!("{HISTORY} {n}개 펼치기")
    }
}
