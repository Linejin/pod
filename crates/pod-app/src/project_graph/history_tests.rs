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
        worktree: None,
    });
    // podd's own match (e.g. an 8.3 spelling the app cannot compare).
    let mut short = session(DiscoveredAgent::Claude, "short", r"C:\src\POD~1", 5);
    short.matched = CwdMatch {
        repo: Some("pod".into()),
        task: None,
        worktree: None,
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

// ---- the agent screen's route, scope and backend-true actions ----------------

use super::history_view::{blocked_note, shown_status};
use super::model::{CurrentHint, current_project};

/// The agent screen's project comes from its usual context, strongest
/// first: the selected task / terminal / group, the focused terminal, an
/// open graph, else the only project. Local folders go by their path, never
/// the shared `@local` name; several projects and no context name none.
#[test]
fn current_project_follows_the_usual_context() {
    let repos = [repo("pod", r"C:\src\pod"), repo("web", r"C:\src\web")];
    let mut grouped = git_task("web/g-1", "web", "codex", r"C:\wt\web\g", &["w1"]);
    grouped.group = Some("web/g".into());
    let tasks = [
        git_task("pod/a", "pod", "claude", r"C:\wt\pod\a", &["p1"]),
        grouped,
        local_task("@local/app", r"C:\work\app", &["l1"]),
    ];
    let mut run = agent("r1", None, &["claude"], 1);
    run.parent_terminal = Some("p1".into());
    let terms = [
        agent("p1", Some("pod/a"), &["claude"], 1),
        agent("w1", Some("web/g-1"), &["codex"], 1),
        agent("l1", Some("@local/app"), &["claude"], 1),
        run,
        agent("loose", None, &["claude"], 1),
    ];
    let pod = ProjectKey::Repo("pod".into());
    let web = ProjectKey::Repo("web".into());
    let app = ProjectKey::local(r"C:\work\app");
    let cur = |sel: Option<CurrentHint>, focus: Option<&str>, graph: Option<&ProjectKey>| {
        current_project(sel.as_ref(), focus, graph, &repos, &tasks, &terms)
    };
    assert_eq!(
        cur(Some(CurrentHint::Task("pod/a".into())), Some("w1"), None),
        Some(pod.clone())
    );
    assert_eq!(
        cur(Some(CurrentHint::Terminal("l1".into())), None, None),
        Some(app.clone())
    );
    assert_eq!(
        cur(Some(CurrentHint::Group("web/g".into())), None, None),
        Some(web.clone())
    );
    assert_eq!(
        cur(Some(CurrentHint::Terminal("r1".into())), None, None),
        Some(pod.clone()),
        "pod run parent chain"
    );
    assert_eq!(
        cur(None, Some("w1"), Some(&pod)),
        Some(web.clone()),
        "focus beats an open graph"
    );
    assert_eq!(
        cur(
            Some(CurrentHint::Terminal("loose".into())),
            None,
            Some(&app)
        ),
        Some(app.clone()),
        "a loose terminal names none"
    );
    assert_eq!(cur(None, None, None), None, "three projects, no context");
    let only = [git_task("pod/a", "pod", "claude", r"C:\wt\pod\a", &["p1"])];
    assert_eq!(
        current_project(None, None, None, &repos[..1], &only, &terms),
        Some(pod),
        "the only project"
    );
}

/// What a history row offers follows podd's own hints: a session running in
/// a listed Pod terminal opens that terminal (also when it is no agent node
/// of the graph), one running in another project's Pod terminal stays there,
/// another app's terminal and a missing folder explain why nothing is offered.
#[test]
fn row_actions_match_what_podd_allows() {
    let repos = [repo("pod", r"C:\src\pod"), repo("web", r"C:\src\web")];
    let tasks = [
        git_task("pod/a", "pod", "claude", r"C:\src\pod", &["t1", "sh"]),
        git_task("pod/b", "pod", "claude", r"C:\src\pod", &["t2"]),
        git_task("web/x", "web", "codex", r"C:\src\web", &["w1"]),
    ];
    // `sh` is a shell terminal of pod/a (no graph node) running an agent.
    let mut sh = TestBackend::terminal("sh", "셸", Some("pod/a"), "working");
    sh.created_ms = 1;
    let mut t1 = agent("t1", Some("pod/a"), &["claude", "--resume", "S1"], 1);
    t1.live = Liveness::Exited {
        code: Some(0),
        killed: false,
    };
    let terms = [
        t1,
        agent("t2", Some("pod/b"), &["claude"], 2),
        sh,
        agent("w1", Some("web/x"), &["codex"], 3),
    ];
    let in_term = |id: &str, term: &str, cwd: &str, last: u64| {
        let mut s = session(DiscoveredAgent::Claude, id, cwd, last);
        s.state = SessionState::RunningPod;
        s.running = Some(SessionRunning {
            pid: 1,
            pod_terminal: Some(term.into()),
            guessed: false,
        });
        s
    };
    let mut other = session(DiscoveredAgent::Codex, "O", r"C:\src\pod", 40);
    other.state = SessionState::RunningOther;
    other.running = Some(SessionRunning {
        pid: 2,
        pod_terminal: None,
        guessed: false,
    });
    let mut gone = session(DiscoveredAgent::Claude, "G", r"C:\src\pod\old", 30);
    gone.state = SessionState::Stale;
    gone.cwd_exists = false;
    let list = listed(vec![
        // Resumed by t1 (exited) and now running in t2: one entry, on t2.
        in_term("S1", "t2", r"C:\src\pod", 90),
        in_term("SH", "sh", r"C:\src\pod", 80),
        // Its folder is pod's, but it runs in web's terminal: web shows it.
        in_term("W", "w1", r"C:\src\pod", 70),
        other,
        gone,
    ]);
    let key = ProjectKey::Repo("pod".into());
    let h = history(&key, &repos, &tasks, &terms, Some(&list));
    let by = |id: &str| {
        h.iter()
            .find(|e| e.id == id)
            .unwrap_or_else(|| panic!("{id}: {:?}", ids(&h)))
    };
    let t2 = by("pod:t2");
    assert_eq!(
        t2.session.as_ref().map(|s| s.key.as_str()),
        Some("claude:S1"),
        "the terminal it runs in"
    );
    assert_eq!(t2.terminal.as_deref(), Some("t2"));
    assert!(!t2.resumable() && blocked_note(t2).is_none());
    assert!(
        by("pod:t1").session.is_none(),
        "the ended resumer keeps no session"
    );
    let shell = by("session:claude:SH");
    assert_eq!(
        shell.terminal.as_deref(),
        Some("sh"),
        "opens the shell it runs in"
    );
    assert!(!shell.resumable() && blocked_note(shell).is_none());
    assert!(
        !ids(&h).contains(&"session:claude:W"),
        "another project's terminal"
    );
    let elsewhere = by("session:codex:O");
    assert!(elsewhere.terminal.is_none() && !elsewhere.resumable());
    assert_eq!(
        blocked_note(elsewhere).as_deref(),
        Some(copy::RUNNING_ELSEWHERE)
    );
    let missing = by("session:claude:G");
    assert!(missing.terminal.is_none() && !missing.resumable());
    assert_eq!(
        blocked_note(missing).as_deref(),
        Some(crate::sessions_ui::s::NO_FOLDER)
    );
    let web = history(
        &ProjectKey::Repo("web".into()),
        &repos,
        &tasks,
        &terms,
        Some(&list),
    );
    assert_eq!(
        web.iter()
            .find(|e| e.id == "pod:w1")
            .and_then(|e| e.session.as_ref())
            .map(|s| s.key.as_str()),
        Some("claude:W")
    );

    // A resume in flight shows as such, whatever the record said.
    let mut view = SessionsView::default();
    let resumable = Entry {
        session: Some(session(DiscoveredAgent::Claude, "R", r"C:\src\pod", 1)),
        ..by("session:claude:G").clone()
    };
    assert_ne!(
        shown_status(&resumable, &view),
        crate::sessions_ui::s::RESUMING
    );
    view.resuming = vec!["claude:R".into()];
    assert_eq!(
        shown_status(&resumable, &view),
        crate::sessions_ui::s::RESUMING
    );
    assert_eq!(copy::history_summary(2, 1, Some(true)), "Pod 2 · Pod 밖 1");
    assert_eq!(
        copy::history_summary(2, 0, Some(false)),
        "Pod 2 · 세션 찾기 꺼짐"
    );
}

type Scripted = std::rc::Rc<std::cell::RefCell<(SessionsList, bool)>>;

/// A scripted podd for the history in the workspace: answers `sessions.*`
/// from a shared list, refuses `sessions.settings` while the flag is set,
/// and answers `sessions.resume` with a new terminal `t9`.
fn scripted_harness(name: &'static str, list: SessionsList) -> (Harness, Scripted) {
    let state: Scripted = std::rc::Rc::new(std::cell::RefCell::new((list, false)));
    let d = state.clone();
    let h = Harness::new(name, move |b| {
        seed_local(b);
        b.rpc = Some(Box::new(move |method, p: &Value| {
            if !method.starts_with("sessions.") {
                return None;
            }
            let mut d = d.borrow_mut();
            let flag = |k: &str| p.get(k).and_then(Value::as_bool);
            match method {
                "sessions.settings" if d.1 => {
                    return Some(Err(crate::source::SourceError {
                        code: Some(podd::protocol::sessions_codes::PERSIST_FAILED),
                        message: "settings: fixture failure".into(),
                    }));
                }
                "sessions.settings" => {
                    if let Some(on) = flag("enabled") {
                        d.0.enabled = on;
                    }
                    if let Some(on) = flag("preview") {
                        d.0.preview = on;
                    }
                }
                "sessions.scan" => d.0.scanned_ms = Some(2),
                "sessions.resume" => {
                    return Some(Ok(serde_json::json!({
                        "id": "t9", "argv": ["claude", "--resume", "in-app"],
                        "cwd": "C:/fixtures/app", "state": "running",
                        "cols": 80, "rows": 24, "created_ms": 0
                    })));
                }
                _ => {}
            }
            Some(Ok(serde_json::to_value(&d.0).unwrap()))
        }));
    });
    (h, state)
}

fn tree_panel(h: &mut Harness) -> Entity<crate::tree::AgentTreePanel> {
    let ws = h.ws.clone();
    h.cx.update(|_, cx| {
        ws.read(cx)
            .orch
            .tree_panel
            .as_ref()
            .and_then(|p| p.upgrade())
            .expect("agent tree open")
    })
}

/// The agent screen has a labelled way to the current project's history:
/// with no project in context it says how to pick one and opens the page of
/// every discovered session; with one (its selected terminal) it names the
/// project and opens that project's graph with the history unfolded, the
/// map and its zoom still there.
#[test]
fn the_agent_tree_leads_to_the_project_history() {
    let (mut h, _) = scripted_harness("history-from-tree", listed(vec![]));
    h.settle();
    let ws = h.ws.clone();
    h.cx.update(|window, cx| ws.update(cx, |w, cx| w.open_agent_tree(window, cx)));
    h.settle();
    assert!(h.bounds("tree-history-entry").is_some(), "always shown");
    assert!(
        h.bounds("tree-history-none").is_some(),
        "two folders, nothing picked"
    );
    assert!(h.bounds("tree-history").is_none());
    click(&mut h, "tree-sessions");
    assert!(
        h.cx.update(|_, cx| crate::sessions_ui::page_open(cx)),
        "the global page"
    );

    let tree = tree_panel(&mut h);
    h.cx.update(|_, cx| {
        tree.update(cx, |p, cx| {
            p.select_for_test("t:a1");
            cx.notify()
        })
    });
    h.settle();
    assert!(h.bounds("tree-history-none").is_none());
    assert!(
        h.bounds("tree-history-scope").is_some(),
        "names the project"
    );
    assert!(h.bounds("graph-history").is_none(), "no graph yet");
    click(&mut h, "tree-history");
    let app = ProjectKey::local(r"C:\fixtures\app");
    let shown = h.cx.update(|_, cx| {
        ws.read(cx)
            .project_graph_panel()
            .map(|p| (p.read(cx).project.clone(), p.read(cx).history_open))
    });
    assert_eq!(shown, Some((app, Some(true))));
    assert!(h.bounds("project-graph").is_some(), "the map stays");
    assert!(h.bounds("graph-zoom-tools").is_some());
    assert!(
        h.bounds("history-entry:pod:a1").is_some(),
        "unfolded: the exited agent"
    );
    assert!(
        h.bounds("history-entry:pod:b1").is_none(),
        "the other folder's stays out"
    );

    // Zoomed in and folded: the entry unfolds it again and keeps the zoom.
    let panel =
        h.cx.update(|_, cx| ws.read(cx).project_graph_panel().unwrap());
    h.cx.update(|_, cx| {
        panel.update(cx, |p, cx| {
            p.zoom_to(1.5, cx);
            p.history_open = Some(false);
        })
    });
    // Back to the agent tab (the graph shares the right dock), as the user does.
    h.cx.update(|window, cx| ws.update(cx, |w, cx| w.open_agent_tree(window, cx)));
    h.settle();
    assert!(
        h.bounds("tree-history-scope").is_some(),
        "the selection is kept"
    );
    click(&mut h, "tree-history");
    let (zoom, open) = h.cx.update(|_, cx| {
        let p = panel.read(cx);
        (p.view.zoom, p.history_open)
    });
    assert!((zoom - 1.5).abs() < 1e-3, "zoom kept: {zoom}");
    assert_eq!(open, Some(true));
}

/// Before the opt-in the history shows the saved first-prompt setting (on by
/// default) and can turn discovery on without first prompts in one change;
/// a refused change stays with a retry; once on, the page's preview and off
/// controls are mirrored here.
#[test]
fn history_opt_in_choices_errors_and_mirrored_controls() {
    let (mut h, d) = scripted_harness(
        "history-optin",
        SessionsList {
            preview: true,
            ..SessionsList::default()
        },
    );
    h.settle();
    click(&mut h, "graph-action:task:@local/app");
    click(&mut h, "history-toggle");
    assert!(h.bounds("history-preview-before").is_some());
    assert!(h.bounds("history-enable").is_some());
    assert!(h.bounds("history-enable-no-preview").is_some());
    assert!(
        h.bounds("history-preview").is_none(),
        "no settings toolbar while off"
    );
    sessions_calls(&mut h);

    d.borrow_mut().1 = true;
    click(&mut h, "history-enable-no-preview");
    assert_eq!(
        sessions_calls(&mut h),
        [r#"sessions.settings {"enabled":true,"preview":false}"#],
        "refused: no scan"
    );
    assert!(h.bounds("history-settings-error").is_some());
    assert!(!d.borrow().0.enabled);

    d.borrow_mut().1 = false;
    click(&mut h, "history-settings-retry");
    let calls = sessions_calls(&mut h);
    assert_eq!(
        calls.first().map(String::as_str),
        Some(r#"sessions.settings {"enabled":true,"preview":false}"#),
        "{calls:?}"
    );
    assert!(
        calls.iter().any(|c| c.starts_with("sessions.scan ")),
        "{calls:?}"
    );
    assert!(h.bounds("history-settings-error").is_none());
    assert!(d.borrow().0.enabled && !d.borrow().0.preview);

    assert!(h.bounds("history-preview").is_some(), "mirrored controls");
    assert!(h.bounds("history-disable").is_some());
    assert!(h.bounds("history-open-page").is_some());
    click(&mut h, "history-preview");
    assert_eq!(
        sessions_calls(&mut h).first().map(String::as_str),
        Some(r#"sessions.settings {"preview":true}"#)
    );
}

/// Running in Pod: 터미널 열기 opens the terminal it runs in; resume is sent
/// once and the row says it is resuming until the new terminal is listed;
/// a session in another app's terminal explains why nothing is offered.
#[test]
fn history_resume_is_pending_once_and_open_reaches_the_running_terminal() {
    let mut runs = session(DiscoveredAgent::Claude, "runs", r"C:\fixtures\app", 9);
    runs.state = SessionState::RunningPod;
    runs.running = Some(SessionRunning {
        pid: 3,
        pod_terminal: Some("sh".into()),
        guessed: false,
    });
    let mut other = session(DiscoveredAgent::Codex, "other", r"C:\fixtures\app", 8);
    other.state = SessionState::RunningOther;
    other.running = Some(SessionRunning {
        pid: 4,
        pod_terminal: None,
        guessed: false,
    });
    let list = listed(vec![
        runs,
        other,
        session(DiscoveredAgent::Claude, "in-app", r"C:\fixtures\app\src", 5),
    ]);
    let (mut h, _) = scripted_harness("history-run", list);
    // A shell terminal of the app folder's task that runs the agent.
    h.backend.tasks[0].terminals.push("sh".into());
    h.backend.terminals.push(TestBackend::terminal(
        "sh",
        "셸",
        Some("@local/app"),
        "working",
    ));
    h.backend.publish();
    h.settle();
    click(&mut h, "graph-action:task:@local/app");
    click(&mut h, "history-toggle");
    assert!(h.bounds("history-open:session:claude:runs").is_some());
    assert!(
        h.bounds("history-resume:claude:runs").is_none(),
        "running: no resume"
    );
    assert!(
        h.bounds("history-note:session:codex:other").is_some(),
        "says why"
    );
    assert!(h.bounds("history-resume:codex:other").is_none());
    click(&mut h, "history-open:session:claude:runs");
    assert_eq!(h.focused_terminal().as_deref(), Some("sh"));

    let ws = h.ws.downgrade();
    sessions_calls(&mut h);
    h.cx.update(|_, cx| {
        crate::sessions_ui::resume(&ws, "claude:in-app".into(), "in-app".into(), cx);
        crate::sessions_ui::resume(&ws, "claude:in-app".into(), "in-app".into(), cx);
    });
    h.settle();
    let resumes = sessions_calls(&mut h)
        .into_iter()
        .filter(|c| c.starts_with("sessions.resume "))
        .count();
    assert_eq!(resumes, 1, "one request");
    let pending = |h: &mut Harness| {
        h.cx.update(|_, cx| crate::sessions_ui::snapshot(cx).resuming("claude:in-app"))
    };
    assert!(pending(&mut h), "until t9 is listed");
    click(&mut h, "history-resume:claude:in-app");
    assert!(
        !sessions_calls(&mut h)
            .iter()
            .any(|c| c.starts_with("sessions.resume ")),
        "the waiting button sends nothing"
    );
    let mut t9 = TestBackend::terminal("t9", "claude resume", Some("@local/app"), "working");
    t9.argv = vec!["claude".into(), "--resume".into(), "in-app".into()];
    h.backend.tasks[0].terminals.push("t9".into());
    h.backend.terminals.push(t9);
    h.backend.publish();
    h.settle();
    assert!(!pending(&mut h));
    assert_eq!(h.focused_terminal().as_deref(), Some("t9"));
}

/// A session in a linked Git worktree of a registered repository outside its
/// folder (an Orca worktree): podd's match names the repository and the
/// worktree root.
fn linked_session(id: &str, cwd: &str, repo: &str, root: &str) -> DiscoveredSession {
    let mut s = session(DiscoveredAgent::Claude, id, cwd, 10);
    s.matched = CwdMatch {
        repo: Some(repo.into()),
        task: None,
        worktree: Some(root.into()),
    };
    s
}

#[test]
fn linked_worktree_session_belongs_to_repo() {
    let repos = [repo("pod", r"C:\src\pod"), repo("orca", r"C:\orca\other")];
    let s = linked_session(
        "lw",
        r"C:\orca\ws\pod-feat\src",
        "pod",
        r"C:\orca\ws\pod-feat",
    );
    assert_eq!(
        session_owner(&s, &repos, &[]),
        Some(ProjectKey::Repo("pod".into()))
    );
    let list = listed(vec![s]);
    let pod = history(
        &ProjectKey::Repo("pod".into()),
        &repos,
        &[],
        &[],
        Some(&list),
    );
    assert_eq!(ids(&pod), ["session:claude:lw"]);
    let orca = history(
        &ProjectKey::Repo("orca".into()),
        &repos,
        &[],
        &[],
        Some(&list),
    );
    assert!(orca.is_empty());
}

/// The linked root competes at its own depth: inside a registered local
/// folder, the deeper worktree root wins; a session beside it stays local.
#[test]
fn linked_worktree_inside_local_folder_goes_to_repo() {
    let repos = [repo("pod", r"C:\src\pod")];
    let tasks = [local_task("@local/orca", r"C:\orca", &[])];
    let s = linked_session(
        "lw",
        r"c:\ORCA\ws\pod-feat\src",
        "pod",
        r"C:\orca\ws\pod-feat",
    );
    assert_eq!(
        session_owner(&s, &repos, &tasks),
        Some(ProjectKey::Repo("pod".into()))
    );
    // A prefix sibling of the worktree root is the local folder's.
    let beside = linked_session(
        "beside",
        r"C:\orca\ws\pod-feat-old",
        "pod",
        r"C:\orca\ws\pod-feat",
    );
    assert_eq!(
        session_owner(&beside, &repos, &tasks),
        Some(ProjectKey::local(r"C:\orca"))
    );
    let list = listed(vec![s, beside]);
    let local = history(
        &ProjectKey::local(r"C:\orca"),
        &repos,
        &tasks,
        &[],
        Some(&list),
    );
    assert_eq!(ids(&local), ["session:claude:beside"]);
}

/// A match naming a repository the app does not list owns nothing.
#[test]
fn unknown_repo_linked_match_is_ignored() {
    let tasks = [local_task("@local/orca", r"C:\orca", &[])];
    let s = linked_session(
        "ghost",
        r"C:\orca\ws\ghost-feat\src",
        "ghost",
        r"C:\orca\ws\ghost-feat",
    );
    assert_eq!(
        session_owner(&s, &[], &tasks),
        Some(ProjectKey::local(r"C:\orca")),
        "the folder that holds it, not the unknown repository"
    );
    assert_eq!(session_owner(&s, &[], &[]), None);
}

/// The facts line names the worktree folder, then the branch.
#[test]
fn facts_line_shows_worktree_folder() {
    let repos = [repo("pod", r"C:\src\pod")];
    let mut s = linked_session(
        "lw",
        r"C:\orca\ws\pod-feat\src",
        "pod",
        r"C:\orca\ws\pod-feat\",
    );
    s.branch = Some("feat/x".into());
    let list = listed(vec![s]);
    let h = history(
        &ProjectKey::Repo("pod".into()),
        &repos,
        &[],
        &[],
        Some(&list),
    );
    let line = history_view::facts_line(&h[0], None, 20);
    assert!(line.ends_with(" · pod-feat · feat/x"), "{line}");
    // Without a linked worktree nothing is added.
    let plain = listed(vec![session(
        DiscoveredAgent::Claude,
        "p",
        r"C:\src\pod",
        10,
    )]);
    let h = history(
        &ProjectKey::Repo("pod".into()),
        &repos,
        &[],
        &[],
        Some(&plain),
    );
    assert!(!history_view::facts_line(&h[0], None, 20).contains("pod-feat"));
}

/// 대화 보기 (docs/18 §8): outside sessions in the history offer the
/// read-only conversation while discovery is on; Pod's own records do not,
/// and nothing is read until the button is pressed. Off: no button.
#[test]
fn history_rows_offer_the_conversation_only_when_discovery_is_on() {
    let list = listed(vec![session(
        DiscoveredAgent::Claude,
        "in-app",
        r"C:\fixtures\app\src",
        5,
    )]);
    let mut h = local_harness("history-conversation", list);
    h.settle();
    click(&mut h, "graph-action:task:@local/app");
    click(&mut h, "history-toggle");
    assert!(h.bounds("history-conversation:claude:in-app").is_some());
    assert!(
        h.bounds("history-entry:pod:a1").is_some()
            && h.bounds("history-conversation:pod:a1").is_none(),
        "Pod's own records have no conversation button"
    );
    assert!(
        !sessions_calls(&mut h)
            .iter()
            .any(|c| c.starts_with("sessions.transcript ")),
        "nothing read until asked"
    );
    click(&mut h, "history-conversation:claude:in-app");
    let calls = sessions_calls(&mut h);
    assert!(
        calls
            .iter()
            .any(|c| c.starts_with("sessions.transcript ") && c.contains("\"in-app\"")),
        "{calls:?}"
    );

    let mut off = local_harness("history-conversation-off", SessionsList::default());
    off.settle();
    click(&mut off, "graph-action:task:@local/app");
    click(&mut off, "history-toggle");
    assert!(off.bounds("history-entry:pod:a1").is_some());
    assert!(off.bounds("history-conversation:claude:in-app").is_none());
}
