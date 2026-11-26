//! Project agent history: scoping by project (two local folders, a shared
//! name prefix, nested repositories, registered worktrees, explicit links),
//! Pod records without a live terminal, sessions started outside Pod,
//! de-duplication only by recorded identity, the discovery states, and the
//! section in the headless workspace from the local folder row. Fixture data
//! only: no session folders, no agent configs.

use core::prelude::v1::test;
use gpui_kit::*;
use podd::protocol::{
    AgentSession, CwdMatch, DiscoveredAgent, DiscoveredSession, SessionRunning, SessionState,
    SessionsList,
};
use serde_json::Value;

use super::history::{Entry, EntryStatus, build, session_owner};
use super::history_view::{discovery_line, origin_label};
use super::model::{ProjectGraph, ProjectKey, build_for};
use super::{copy, history_view};
use crate::native_qa::Harness;
use crate::sessions_ui::SessionsView;
use crate::source::TestBackend;
use crate::vm::{Liveness, RepoVm, TaskVm, TerminalVm};

fn agent(id: &str, task: Option<&str>, argv: &[&str], created: u64) -> TerminalVm {
    let mut t = TestBackend::terminal(id, &format!("{id} 이름"), task, "working");
    t.argv = argv.iter().map(|a| a.to_string()).collect();
    t.program = argv[0].into();
    t.created_ms = created;
    t
}

fn git_task(id: &str, repo: &str, agent: &str, worktree: &str, terminals: &[&str]) -> TaskVm {
    let mut k = TestBackend::task(id, id, repo, terminals);
    k.agent = Some(agent.into());
    k.worktree = Some(worktree.into());
    k
}

/// A local folder task as the lenient mapping reads it: podd's shared
/// `@local` repository name is still there and must not join folders.
fn local_task(id: &str, path: &str, terminals: &[&str]) -> TaskVm {
    let mut k = TestBackend::task(id, id, "@local", terminals);
    k.local = true;
    k.agent = Some("claude".into());
    k.worktree = Some(path.into());
    k
}

fn repo(name: &str, path: &str) -> RepoVm {
    RepoVm {
        name: name.into(),
        path: path.into(),
        default_base: None,
    }
}

fn session(agent: DiscoveredAgent, id: &str, cwd: &str, last: u64) -> DiscoveredSession {
    DiscoveredSession {
        key: format!("{}:{id}", agent.as_str()),
        agent,
        id: id.into(),
        cwd: cwd.into(),
        title: Some(format!("{id} 제목")),
        preview: None,
        model: None,
        branch: None,
        version: None,
        origin: None,
        started_ms: None,
        last_ms: Some(last),
        messages: None,
        state: SessionState::Resumable,
        running: None,
        matched: CwdMatch::default(),
        link: None,
        hidden: false,
        cwd_exists: true,
        resume_argv: vec![],
    }
}

fn listed(sessions: Vec<DiscoveredSession>) -> SessionsList {
    SessionsList {
        enabled: true,
        preview: false,
        scanned_ms: Some(1),
        truncated: false,
        sessions,
        hidden: 0,
        unknown_running: vec![],
    }
}

fn label(t: &TerminalVm) -> String {
    t.name.clone().unwrap_or_else(|| t.id.clone())
}

fn graph(key: &ProjectKey, tasks: &[TaskVm], terms: &[TerminalVm]) -> ProjectGraph {
    build_for(key, key.repo().is_some(), tasks, terms, &label)
}

fn history(
    key: &ProjectKey,
    repos: &[RepoVm],
    tasks: &[TaskVm],
    terms: &[TerminalVm],
    list: Option<&SessionsList>,
) -> Vec<Entry> {
    build(key, &graph(key, tasks, terms), repos, tasks, terms, list)
}

fn ids(entries: &[Entry]) -> Vec<&str> {
    entries.iter().map(|e| e.id.as_str()).collect()
}

/// Two local folders (one a name prefix of the other) and a second local
/// task of the first folder in another spelling: each folder shows its own
/// terminals and sessions only; the shared `@local` name joins nothing.
#[test]
fn local_folders_are_scoped_by_their_path() {
    let tasks = [
        local_task("@local/app", r"C:\work\app", &["a1"]),
        local_task("@local/app-old", r"C:\work\app-old", &["b1"]),
        local_task("@local/app-2", "c:/WORK/App/", &["a2"]),
    ];
    let terms = [
        agent("a1", Some("@local/app"), &["claude"], 10),
        agent("b1", Some("@local/app-old"), &["codex"], 20),
        agent("a2", Some("@local/app-2"), &["claude"], 30),
    ];
    let app = ProjectKey::local(r"C:\work\app\");
    let old = ProjectKey::local(r"C:\work\app-old");
    assert_eq!(app, ProjectKey::local("c:/work/APP"));
    assert_ne!(app, old);

    let g = graph(&app, &tasks, &terms);
    let mut nodes: Vec<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
    nodes.sort();
    assert_eq!(nodes, ["a1", "a2"], "same folder, either spelling");
    assert_eq!(g.tasks, 2);
    assert!(g.known);
    assert_eq!(g.repo, "app", "the folder's name, not `@local`");
    let g = graph(&old, &tasks, &terms);
    assert_eq!(g.nodes.len(), 1);
    assert_eq!(g.nodes[0].id, "b1");
    let sentinel = build_for(
        &ProjectKey::Repo("@local".into()),
        false,
        &tasks,
        &terms,
        &label,
    );
    assert!(
        sentinel.nodes.is_empty() && !sentinel.known,
        "@local is no project"
    );

    let list = listed(vec![
        session(DiscoveredAgent::Claude, "in-app", r"C:\work\app\src", 5),
        session(DiscoveredAgent::Codex, "in-old", r"c:\work\APP-OLD", 6),
        session(DiscoveredAgent::Claude, "above", r"C:\work", 7),
    ]);
    let h = history(&app, &[], &tasks, &terms, Some(&list));
    assert!(ids(&h).contains(&"session:claude:in-app"));
    assert!(
        !ids(&h)
            .iter()
            .any(|id| id.contains("in-old") || id.contains("above"))
    );
    let h = history(&old, &[], &tasks, &terms, Some(&list));
    assert_eq!(ids(&h), ["pod:b1", "session:codex:in-old"]);
}

/// Pod's own agent records stay in the history after the terminal ends:
/// an exited terminal podd still lists (openable), and a task's agent
/// terminal podd no longer lists (shown, not openable). No discovery needed.
#[test]
fn pod_history_without_a_live_terminal() {
    let tasks = [
        git_task("pod/a", "pod", "claude", r"C:\wt\pod\a", &["t1"]),
        git_task("pod/b", "pod", "codex", r"C:\wt\pod\b", &["gone"]),
    ];
    let mut t1 = agent("t1", Some("pod/a"), &["claude"], 100);
    t1.live = Liveness::Exited {
        code: Some(0),
        killed: false,
    };
    let key = ProjectKey::Repo("pod".into());
    let h = history(&key, &[repo("pod", r"C:\src\pod")], &tasks, &[t1], None);
    assert_eq!(
        ids(&h),
        ["pod:t1", "pod:gone"],
        "recent first, unknown time last"
    );
    assert_eq!(h[0].status, EntryStatus::Exited(Some(0)));
    assert_eq!(h[0].terminal.as_deref(), Some("t1"));
    assert!(h[0].pod && h[0].session.is_none());
    assert_eq!(h[1].status, EntryStatus::NotListed);
    assert_eq!(h[1].terminal, None);
    assert!(!h[0].resumable(), "nothing to resume without a session");
}

/// Sessions started outside Pod (another app, the IDE extension) show with
/// their recorded origin when their folder is the project's: the checkout,
/// a subfolder or a registered worktree. A nested repository, a name-prefix
/// sibling and an explicit link to another project keep theirs.
#[test]
fn outside_sessions_follow_folder_and_link_ownership() {
    let repos = [
        repo("pod", r"C:\src\pod"),
        repo("inner", r"C:\src\pod\vendor\inner"),
        repo("pod-old", r"C:\src\pod-old"),
        repo("other", r"D:\other"),
    ];
    let tasks = [
        git_task(
            "pod/feat",
            "pod",
            "claude",
            r"C:\Users\me\worktrees\pod\feat",
            &[],
        ),
        git_task("other/x", "other", "codex", r"D:\wt\other\x", &[]),
    ];
    let mut vscode = session(DiscoveredAgent::Codex, "ide", r"C:\src\pod\crates", 50);
    vscode.origin = Some("vscode".into());
    let worktree = session(
        DiscoveredAgent::Claude,
        "wt",
        r"c:\users\ME\worktrees\pod\feat\src",
        40,
    );
    let nested = session(
        DiscoveredAgent::Claude,
        "nested",
        r"C:\src\pod\vendor\inner\x",
        30,
    );
    let sibling = session(DiscoveredAgent::Claude, "sib", r"C:\src\pod-old", 20);
    let mut linked = session(DiscoveredAgent::Claude, "linked", r"C:\src\pod", 10);
    linked.link = Some(CwdMatch {
        repo: Some("other".into()),
        task: Some("other/x".into()),
    });
    // podd's own match (e.g. an 8.3 spelling the app cannot compare).
    let mut short = session(DiscoveredAgent::Claude, "short", r"C:\src\POD~1", 5);
    short.matched = CwdMatch {
        repo: Some("pod".into()),
        task: None,
    };
    let list = listed(vec![vscode, worktree, nested, sibling, linked, short]);

    let pod = ProjectKey::Repo("pod".into());
    let h = history(&pod, &repos, &tasks, &[], Some(&list));
    assert_eq!(
        ids(&h),
        [
            "session:codex:ide",
            "session:claude:wt",
            "session:claude:short"
        ]
    );
    assert!(!h[0].pod);
    assert_eq!(origin_label(&h[0]), copy::origin_outside("vscode"));
    assert_eq!(origin_label(&h[1]), copy::ORIGIN_OUTSIDE);
    assert_eq!(
        h[0].status,
        EntryStatus::Discovered(SessionState::Resumable)
    );
    assert!(h[0].resumable());
    assert_eq!(h[1].task.as_deref(), None, "no task recorded by podd");

    let owner = |id: &str| {
        let s = list.sessions.iter().find(|s| s.id == id).unwrap();
        session_owner(s, &repos, &tasks)
    };
    assert_eq!(owner("nested"), Some(ProjectKey::Repo("inner".into())));
    assert_eq!(owner("sib"), Some(ProjectKey::Repo("pod-old".into())));
    assert_eq!(owner("linked"), Some(ProjectKey::Repo("other".into())));
    let other = history(
        &ProjectKey::Repo("other".into()),
        &repos,
        &tasks,
        &[],
        Some(&list),
    );
    assert_eq!(ids(&other), ["session:claude:linked"]);
}

/// A discovered session and a Pod terminal are one entry only when a record
/// ties them: it runs in that terminal, the task recorded its id, or the
/// terminal resumed it. The same title alone, or the same id by another
/// agent, ties nothing.
#[test]
fn deduplicates_only_by_recorded_identity() {
    let repos = [repo("pod", r"C:\src\pod")];
    let mut a = git_task("pod/a", "pod", "claude", r"C:\src\pod", &["t1"]);
    a.agent_session = Some(AgentSession {
        agent: "claude".into(),
        id: "S1".into(),
        captured_ms: 1,
        source: "hook".into(),
    });
    let tasks = [
        a,
        git_task("pod/c", "pod", "claude", r"C:\src\pod", &["t2"]),
        git_task("pod/d", "pod", "claude", r"C:\src\pod", &["t3"]),
    ];
    let mut t1 = agent("t1", Some("pod/a"), &["claude"], 1);
    t1.name = Some("S4 제목".into());
    t1.live = Liveness::Exited {
        code: Some(0),
        killed: false,
    };
    let terms = [
        t1,
        agent("t2", Some("pod/c"), &["claude", "--resume", "S2"], 2),
        agent("t3", Some("pod/d"), &["claude"], 3),
    ];
    let mut s3 = session(DiscoveredAgent::Claude, "S3", r"C:\src\pod", 300);
    s3.state = SessionState::RunningPod;
    s3.running = Some(SessionRunning {
        pid: 9,
        pod_terminal: Some("t3".into()),
        guessed: false,
    });
    let list = listed(vec![
        s3,
        session(DiscoveredAgent::Claude, "S1", r"C:\src\pod", 100),
        session(DiscoveredAgent::Claude, "S2", r"C:\src\pod", 200),
        session(DiscoveredAgent::Claude, "S4", r"C:\src\pod", 50),
        session(DiscoveredAgent::Codex, "S2", r"C:\src\pod", 40),
    ]);
    let key = ProjectKey::Repo("pod".into());
    let h = history(&key, &repos, &tasks, &terms, Some(&list));
    assert_eq!(
        ids(&h),
        [
            "pod:t3",
            "pod:t2",
            "pod:t1",
            "session:claude:S4",
            "session:codex:S2"
        ],
        "recent first by the newest record of each entry"
    );
    let bound = |i: usize| h[i].session.as_ref().map(|s| s.key.as_str());
    assert_eq!(bound(0), Some("claude:S3"), "running in that Pod terminal");
    assert_eq!(bound(1), Some("claude:S2"), "resumed by that terminal");
    assert_eq!(bound(2), Some("claude:S1"), "recorded by the task");
    assert_eq!(h[2].last_ms, Some(100));
    assert!(!h[0].resumable(), "running in Pod: open it instead");
    assert!(h[2].resumable(), "exited Pod session with a recorded id");
}

/// The section's line for each discovery state; off is an explicit opt-in
/// and keeps Pod's own records.
#[test]
fn discovery_states_and_off_by_default() {
    let mut view = SessionsView {
        loading: true,
        ..SessionsView::default()
    };
    assert_eq!(discovery_line(&view), Some(copy::HISTORY_LOADING));
    view.loading = false;
    view.failed = true;
    assert_eq!(discovery_line(&view), Some(copy::HISTORY_UNAVAILABLE));
    view.failed = false;
    view.list = Some(SessionsList::default());
    assert_eq!(
        discovery_line(&view),
        Some(copy::HISTORY_OFF),
        "off by default"
    );
    view.list = Some(SessionsList {
        enabled: true,
        ..SessionsList::default()
    });
    assert_eq!(discovery_line(&view), Some(copy::HISTORY_NOT_SCANNED));
    view.list = Some(listed(vec![]));
    assert_eq!(discovery_line(&view), None);

    // Off: only Pod's records, even if a stale list still carried sessions.
    let tasks = [git_task("pod/a", "pod", "claude", r"C:\src\pod", &["t1"])];
    let terms = [agent("t1", Some("pod/a"), &["claude"], 1)];
    let mut off = listed(vec![session(
        DiscoveredAgent::Claude,
        "x",
        r"C:\src\pod",
        9,
    )]);
    off.enabled = false;
    let key = ProjectKey::Repo("pod".into());
    let h = history(
        &key,
        &[repo("pod", r"C:\src\pod")],
        &tasks,
        &terms,
        Some(&off),
    );
    assert_eq!(ids(&h), ["pod:t1"]);
    assert_eq!(history_view::status_label(&h[0].status), copy::RUNNING_POD);
}

/// The history adds no node or edge: the graph of a project is the same
/// with or without discovered sessions.
#[test]
fn history_leaves_the_graph_alone() {
    let mut child = git_task("pod/child", "pod", "codex", r"C:\wt\c", &["x1"]);
    child.parent_terminal = Some("c1".into());
    let tasks = [
        git_task("pod/lead", "pod", "claude", r"C:\wt\l", &["c1"]),
        child,
    ];
    let terms = [
        agent("c1", Some("pod/lead"), &["claude"], 1),
        agent("x1", Some("pod/child"), &["codex"], 2),
    ];
    let key = ProjectKey::Repo("pod".into());
    let g = graph(&key, &tasks, &terms);
    assert_eq!(g, super::model::build("pod", true, &tasks, &terms, &label));
    let list = listed(vec![session(DiscoveredAgent::Claude, "x", r"C:\wt\l", 9)]);
    let before = g.clone();
    let h = build(&key, &g, &[], &tasks, &terms, Some(&list));
    assert_eq!(g, before);
    assert_eq!(g.edges.len(), 1);
    assert_eq!(h.len(), 3, "two Pod agents and one outside session");
}

// ---- in the workspace -----------------------------------------------------

fn seed_local(b: &mut TestBackend) {
    let mut app = local_task("@local/app", r"C:\fixtures\app", &["a1"]);
    let mut old = local_task("@local/app-old", r"C:\fixtures\app-old", &["b1"]);
    // As the typed mapping reads local tasks: no repository.
    app.repo = None;
    old.repo = None;
    b.tasks.extend([app, old]);
    let mut a1 = agent("a1", Some("@local/app"), &["claude"], 10);
    a1.live = Liveness::Exited {
        code: Some(0),
        killed: false,
    };
    b.terminals
        .extend([a1, agent("b1", Some("@local/app-old"), &["codex"], 20)]);
}

fn local_harness(name: &'static str, list: SessionsList) -> Harness {
    let answer = serde_json::to_value(&list).unwrap();
    Harness::new(name, move |b| {
        seed_local(b);
        let answer = answer.clone();
        b.rpc = Some(Box::new(move |method, _: &Value| {
            method.starts_with("sessions.").then(|| Ok(answer.clone()))
        }));
    })
}

fn click(h: &mut Harness, mark: &str) {
    let b = h.bounds(mark).unwrap_or_else(|| panic!("{mark} is drawn"));
    let at = point(
        b.origin.x + b.size.width / 2.,
        b.origin.y + b.size.height / 2.,
    );
    h.cx.simulate_click(at, Modifiers::none());
    h.settle();
}

fn sessions_calls(h: &mut Harness) -> Vec<String> {
    std::mem::take(&mut h.backend.calls)
        .into_iter()
        .filter(|c| c.starts_with("sessions."))
        .collect()
}

/// A local folder row opens its graph with the history: its own exited Pod
/// agent and its folder's outside session, never the prefix sibling's; the
/// same panel follows the other folder.
#[test]
fn local_folder_row_opens_its_graph_and_history() {
    let mut list = listed(vec![
        session(DiscoveredAgent::Claude, "in-app", r"C:\fixtures\app\src", 5),
        session(DiscoveredAgent::Codex, "in-old", r"C:\fixtures\app-old", 6),
    ]);
    list.sessions[0].origin = Some("cli".into());
    let mut h = local_harness("history-local-row", list);
    h.settle();
    click(&mut h, "graph-action:task:@local/app");
    assert!(h.bounds("project-graph-content").is_some(), "graph opened");
    assert!(
        sessions_calls(&mut h)
            .iter()
            .any(|c| c.starts_with("sessions.list ")),
        "the history reads the shared list"
    );
    assert!(h.bounds("graph-history").is_some());
    assert!(
        h.bounds("history-entry:pod:a1").is_none(),
        "folded while the map has agents: the live graph keeps its room"
    );
    click(&mut h, "history-toggle");
    assert!(
        h.bounds("history-entry:pod:a1").is_some(),
        "exited Pod agent"
    );
    assert!(h.bounds("history-entry:session:claude:in-app").is_some());
    assert!(h.bounds("history-entry:session:codex:in-old").is_none());
    assert!(h.bounds("history-entry:pod:b1").is_none());
    assert!(
        h.bounds("history-resume:claude:in-app").is_some(),
        "resume offered"
    );
    assert!(
        sessions_calls(&mut h).is_empty(),
        "nothing scans or resumes on its own"
    );

    click(&mut h, "graph-action:task:@local/app-old");
    click(&mut h, "history-toggle");
    assert!(h.bounds("history-entry:pod:b1").is_some());
    assert!(h.bounds("history-entry:session:codex:in-old").is_some());
    assert!(h.bounds("history-entry:session:claude:in-app").is_none());
    assert!(h.bounds("history-entry:pod:a1").is_none());
}

/// Discovery off: the history keeps Pod's records and offers the opt-in,
/// which sends the same `sessions.settings` as the page, then one scan.
#[test]
fn discovery_off_offers_the_opt_in() {
    let mut h = local_harness("history-off", SessionsList::default());
    h.settle();
    click(&mut h, "graph-action:task:@local/app");
    click(&mut h, "history-toggle");
    assert!(h.bounds("history-entry:pod:a1").is_some());
    assert!(h.bounds("history-enable").is_some(), "explicit opt-in");
    sessions_calls(&mut h);
    click(&mut h, "history-enable");
    let calls = sessions_calls(&mut h);
    assert!(
        calls
            .first()
            .is_some_and(|c| c.starts_with("sessions.settings ") && c.contains("\"enabled\":true")),
        "{calls:?}"
    );
}

/// `sessions.changed` re-reads the shared list while the graph is open,
/// and does nothing while no view shows it.
#[test]
fn sessions_changed_rereads_while_the_graph_is_open() {
    let mut h = local_harness("history-changed", listed(vec![]));
    h.settle();
    let _ = h
        .backend
        .events
        .unbounded_send(crate::source::SourceEvent::SessionsChanged);
    h.settle();
    assert!(sessions_calls(&mut h).is_empty(), "nothing shows the list");
    click(&mut h, "graph-action:task:@local/app");
    sessions_calls(&mut h);
    let _ = h
        .backend
        .events
        .unbounded_send(crate::source::SourceEvent::SessionsChanged);
    h.settle();
    assert_eq!(
        sessions_calls(&mut h),
        [r#"sessions.list {"include_hidden":false}"#]
    );
}
