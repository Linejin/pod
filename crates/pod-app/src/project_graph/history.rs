//! The project's agent history as data: Pod's own agent terminals of the
//! project (live, exited, or recorded by a task but no longer listed) and the
//! discovered Claude Code / Codex sessions (docs/18) whose folder belongs to
//! the project, merged into one recent-first list. No drawing here, no
//! requests, no clock.
//!
//! Ownership of a discovered session, strongest first:
//! 1. its explicit link (`sessions.register`) to a task or repository podd
//!    still lists;
//! 2. the deepest project root holding its `cwd`, compared by path component
//!    ([`is_within`]): registered repository checkouts, Git task worktrees,
//!    local task folders and the linked Git worktree root podd matched
//!    (`match.worktree`, e.g. an Orca worktree outside the checkout; only for
//!    a repository the app knows, at its own depth like any other root). A
//!    nested repository or worktree owns its own sessions; `C:\src\app-old`
//!    is not inside `C:\src\app`;
//! 3. podd's own cwd match (`match`), which also knows 8.3 / case spellings
//!    of the same folder.
//!
//! A discovered session and a Pod agent terminal are one entry only when a
//! record ties them: the session runs in that Pod terminal
//! (`running.pod_terminal`, preferred), the terminal's task recorded the
//! session's id (`TaskInfo.agent_session`), or the terminal was started with
//! the session's id as one whole argument (a resume) by the same agent.
//! Titles are never compared. A session running in a listed Pod terminal
//! that is no agent node belongs to that terminal's project and opens it.

use pod_discover::matching::{is_within, norm_path};
use podd::protocol::{CwdMatch, DiscoveredSession, SessionState, SessionsList};

use super::model::{ProjectGraph, ProjectKey, project_of_terminal};
use crate::agent_kind::AgentKind;
use crate::vm::{AgentState, Liveness, RepoVm, TaskVm, TerminalVm};

/// What an entry's status is, from the record that has one.
#[derive(Clone, Debug, PartialEq)]
pub enum EntryStatus {
    /// A Pod terminal that is running, with its agent state when known.
    Running(Option<AgentState>),
    /// A Pod terminal that ended (exit code when recorded).
    Exited(Option<i32>),
    /// A Pod terminal whose holder is gone or unreachable.
    Lost,
    /// A task recorded the terminal but podd no longer lists it.
    NotListed,
    /// Only the agent's own store knows the session.
    Discovered(SessionState),
}

/// One row of the history.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// `pod:<terminal id>` or `session:<agent>:<id>`: unique in the list.
    pub id: String,
    pub kind: AgentKind,
    /// Display title: the terminal's name, else the session's title or
    /// first prompt (when previews are on), else the agent and a short id.
    pub title: String,
    /// The Pod task the entry belongs to.
    pub task: Option<String>,
    pub status: EntryStatus,
    /// Last activity (unix ms) the records show.
    pub last_ms: Option<u64>,
    /// The Pod terminal to open (listed by podd): the entry's own, or the
    /// one podd says a discovered session runs in (`running.pod_terminal`).
    pub terminal: Option<String>,
    /// A Pod record exists for this entry.
    pub pod: bool,
    /// The discovered session tied to the entry.
    pub session: Option<DiscoveredSession>,
}

impl Entry {
    /// The session can be resumed with `sessions.resume` (protected by podd:
    /// a running session is refused). Only a discovered session not tied to
    /// a running Pod terminal offers it.
    pub fn resumable(&self) -> bool {
        let pod_running = matches!(self.status, EntryStatus::Running(_));
        self.session
            .as_ref()
            .is_some_and(|s| !pod_running && s.running.is_none() && s.cwd_exists)
    }

    /// How the session was started when the agent's store records it
    /// (Codex `source`, Claude entrypoint), for an entry Pod did not start.
    pub fn origin(&self) -> Option<&str> {
        self.session.as_ref().and_then(|s| s.origin.as_deref())
    }
}

/// The project a discovered session belongs to (see the module notes), or
/// `None` for a folder no project holds.
pub fn session_owner(
    s: &DiscoveredSession,
    repos: &[RepoVm],
    tasks: &[TaskVm],
) -> Option<ProjectKey> {
    if let Some(key) = s.link.as_ref().and_then(|l| by_record(l, repos, tasks)) {
        return key;
    }
    let linked = s
        .matched
        .worktree
        .as_deref()
        .zip(s.matched.repo.as_deref())
        .filter(|(_, r)| known_repo(r, repos, tasks));
    if let Some(key) = by_path(&s.cwd, repos, tasks, linked) {
        return Some(key);
    }
    by_record(&s.matched, repos, tasks).flatten()
}

/// A recorded match / link: its task when podd lists it, else its
/// repository when that is a known Git repository. `None`: the record names
/// nothing the app knows.
fn by_record(m: &CwdMatch, repos: &[RepoVm], tasks: &[TaskVm]) -> Option<Option<ProjectKey>> {
    if let Some(k) = m
        .task
        .as_deref()
        .and_then(|t| tasks.iter().find(|k| k.id == t))
    {
        return Some(ProjectKey::of_task(k));
    }
    let r = m.repo.as_deref()?;
    known_repo(r, repos, tasks).then(|| Some(ProjectKey::Repo(r.to_string())))
}

/// `r` is a Git repository the app knows (listed, or named by a Git task).
fn known_repo(r: &str, repos: &[RepoVm], tasks: &[TaskVm]) -> bool {
    repos.iter().any(|x| x.name == r)
        || tasks
            .iter()
            .any(|k| !k.local && k.repo.as_deref() == Some(r))
}

/// The deepest project root holding `cwd` (a task beats a repository at
/// the same depth, like podd's match). `linked` is `(root, repository)` of
/// the linked worktree podd matched: one more root of that repository.
fn by_path(
    cwd: &str,
    repos: &[RepoVm],
    tasks: &[TaskVm],
    linked: Option<(&str, &str)>,
) -> Option<ProjectKey> {
    if cwd.trim().is_empty() {
        return None;
    }
    let repo_roots = repos
        .iter()
        .filter(|r| !r.path.trim().is_empty())
        .map(|r| (r.path.as_str(), false, ProjectKey::Repo(r.name.clone())));
    let task_roots = tasks.iter().filter_map(|k| {
        let w = k.worktree.as_deref().filter(|w| !w.trim().is_empty())?;
        Some((w, true, ProjectKey::of_task(k)?))
    });
    let linked_root = linked
        .filter(|(root, _)| !root.trim().is_empty())
        .map(|(root, r)| (root, false, ProjectKey::Repo(r.to_string())));
    repo_roots
        .chain(linked_root)
        .chain(task_roots)
        .filter(|(root, _, _)| is_within(cwd, root))
        .max_by_key(|(root, task, _)| (norm_path(root).len(), *task))
        .map(|(_, _, key)| key)
}

/// The heading of a discovered session: title, else first prompt (present
/// only while previews are on), else the agent and a short id.
pub fn session_title(s: &DiscoveredSession) -> String {
    s.title
        .clone()
        .or_else(|| s.preview.clone())
        .unwrap_or_else(|| format!("{} {}", s.agent.label(), s.id.get(..8).unwrap_or(&s.id)))
}

/// Is `s` the session running in, recorded for, or resumed by this Pod
/// terminal (see the module notes)?
fn tied(
    s: &DiscoveredSession,
    node_id: &str,
    term: Option<&TerminalVm>,
    task: Option<&TaskVm>,
    kind: &AgentKind,
) -> bool {
    if s.running.as_ref().and_then(|r| r.pod_terminal.as_deref()) == Some(node_id) {
        return true;
    }
    let same_agent = AgentKind::of_discovered(s.agent) == *kind;
    let recorded = task.is_some_and(|k| {
        k.terminals.first().map(String::as_str) == Some(node_id)
            && k.agent_session
                .as_ref()
                .is_some_and(|a| a.id == s.id && a.agent.eq_ignore_ascii_case(s.agent.as_str()))
    });
    let resumed = same_agent && term.is_some_and(|t| t.argv.iter().skip(1).any(|a| a == &s.id));
    recorded || resumed
}

/// The history of `key`: the graph's agent nodes (Pod's records) and the
/// discovered sessions of the project, recent first.
pub fn build(
    key: &ProjectKey,
    graph: &ProjectGraph,
    repos: &[RepoVm],
    tasks: &[TaskVm],
    terminals: &[TerminalVm],
    sessions: Option<&SessionsList>,
) -> Vec<Entry> {
    let mut entries: Vec<Entry> = graph
        .nodes
        .iter()
        .map(|n| {
            let term = terminals.iter().find(|t| t.id == n.id && n.present);
            let status = match term.map(|t| &t.live) {
                None => EntryStatus::NotListed,
                Some(Liveness::Running) => {
                    EntryStatus::Running(term.and_then(|t| t.status.as_ref()).map(|s| s.state))
                }
                Some(Liveness::Exited { code, .. }) => EntryStatus::Exited(*code),
                Some(Liveness::Lost) => EntryStatus::Lost,
            };
            let last_ms = term.map(|t| {
                let since = t.status.as_ref().map_or(0, |s| s.since);
                t.created_ms.max(since)
            });
            Entry {
                id: format!("pod:{}", n.id),
                kind: n.kind.clone(),
                title: n.name.clone(),
                task: n.task.clone(),
                status,
                last_ms: last_ms.filter(|ms| *ms > 0),
                terminal: term.map(|t| t.id.clone()),
                pod: true,
                session: None,
            }
        })
        .collect();
    if let Some(list) = sessions.filter(|l| l.enabled) {
        // Newest first in the list: an entry keeps the newest session tied to it.
        for s in &list.sessions {
            // The Pod terminal podd says the session runs in, when listed.
            let pod_term = s
                .running
                .as_ref()
                .and_then(|r| r.pod_terminal.as_deref())
                .filter(|id| terminals.iter().any(|t| t.id == *id));
            // `entries[i]` is `graph.nodes[i]` until the sort below. The
            // terminal it runs in wins over one that only recorded or
            // resumed it (that one may have ended).
            let free = |i: usize| entries[i].session.is_none();
            let running_at = pod_term
                .and_then(|id| graph.index_of(id))
                .filter(|&i| free(i));
            let at = running_at.or_else(|| {
                (0..graph.nodes.len()).find(|&i| {
                    let n = &graph.nodes[i];
                    let term = terminals.iter().find(|t| t.id == n.id);
                    let task = n
                        .task
                        .as_deref()
                        .and_then(|id| tasks.iter().find(|k| k.id == id));
                    free(i) && tied(s, &n.id, term, task, &n.kind)
                })
            });
            if let Some(i) = at {
                let e = &mut entries[i];
                e.last_ms = e.last_ms.max(s.last_ms);
                e.session = Some(s.clone());
                continue;
            }
            // Running in a Pod terminal that is no agent node here: the
            // terminal's project shows it (with 터미널 열기), another
            // project's terminal keeps it there; a terminal no task record
            // reaches leaves it to the folder.
            let owner = match pod_term.and_then(|id| project_of_terminal(id, tasks, terminals)) {
                Some(p) => Some(p),
                None => session_owner(s, repos, tasks),
            };
            if owner.as_ref() != Some(key) {
                continue;
            }
            entries.push(Entry {
                id: format!("session:{}", s.key),
                kind: AgentKind::of_discovered(s.agent),
                title: session_title(s),
                task: s
                    .link
                    .as_ref()
                    .or(Some(&s.matched))
                    .and_then(|m| m.task.clone()),
                status: EntryStatus::Discovered(s.state),
                last_ms: s.last_ms.or(s.started_ms),
                terminal: pod_term.map(str::to_owned),
                pod: false,
                session: Some(s.clone()),
            });
        }
    }
    entries.sort_by(|a, b| b.last_ms.cmp(&a.last_ms).then_with(|| a.id.cmp(&b.id)));
    entries
}
