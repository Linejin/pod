//! The tree sidebar: which rows it has ([`TreeData`]), what a task row says
//! ([`TaskRow`]), its view, the keyboard tree model and accessible names.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{ContextMenuExt, PopupMenuItem};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::qa_marks::QaId;
use crate::vm::{RepoVm, TaskVm, TerminalVm};

use super::Workspace;

impl Workspace {
    pub(crate) fn sidebar_focus_handle(&self, cx: &App) -> FocusHandle {
        self.sidebar.read(cx).focus.clone()
    }

    #[cfg(test)]
    pub(crate) fn sidebar_filter(&self, cx: &App) -> Entity<InputState> {
        self.sidebar.read(cx).filter.clone()
    }

    /// Type `query` into the sidebar search (render tests).
    #[cfg(test)]
    pub(crate) fn set_sidebar_query(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let filter = self.sidebar_filter(cx);
        filter.update(cx, |s, cx| s.set_value(query.to_string(), window, cx));
        self.sidebar.update(cx, |_, cx| cx.notify());
    }

    // ---- rendering ------------------------------------------------------

    fn render_sidebar(
        &self,
        ws: &WeakEntity<Self>,
        list: AnyElement,
        title: pod_ui::TypeStep,
    ) -> impl IntoElement {
        let t = crate::theme::tokens();
        let m = pod_ui::themes::metrics();
        let mode = crate::theme::mode();
        // Icon buttons keep the earlier text labels as accessible names (UIA/QA unchanged).
        let button = |id: &'static str,
                      glyph: pod_ui::Icon,
                      name: &'static str,
                      tip: &'static str,
                      f: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            let ws = ws.clone();
            pod_ui::IconButton::new(id, glyph, name)
                .tooltip(tip)
                .render(mode, move |window, cx| {
                    let _ = ws.update(cx, |w, cx| f(w, window, cx));
                })
        };
        div()
            .qa_id(|| "sidebar".into())
            .w(px(m.density.sidebar))
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(t.bg_chrome))
            .when(m.surface == pod_ui::themes::Surface::Flat, |d| d.border_r(px(m.border_width)).border_color(rgb(t.border_subtle)))
            .child(
                // One compact header row (docs/10 §D4.6): title + icon actions, never wrapping.
                // The actions read as two groups (W6, D4.3): make something (작업 · 터미널 ·
                // 그룹), then look at it (에이전트 트리 · 격자). Each tooltip leads with the
                // action's name and shortcut; the accessible names are unchanged.
                div()
                    .h(px(m.density.panel_header.max(32.)))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .pl_3()
                    .pr_1()
                    .child(
                        title
                            .apply(div().flex_1().min_w_0().truncate())
                            .child(crate::strings::YOUR_WORKSPACE),
                    )
                    .child(
                        div()
                            .qa_id(|| "sidebar-actions".into())
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(pod_ui::tokens::HALF_SPACE))
                            .when(self.caps.tasks, |d| {
                                d.child(button("new-task", pod_ui::Icon::Plus, crate::strings::TASK_107, crate::strings::NEW_TASK_GIT_WORKTREE_AGENT_TERMINAL, |w, window, cx| w.open_new_task_dialog(window, cx)))
                            })
                            .child(button("new", pod_ui::Icon::SquareTerminal, crate::strings::NEW, crate::strings::NEW_TERMINAL_CTRL_SHIFT_T, |w, window, cx| w.open_new_dialog(window, cx)))
                            .when(self.caps.orch, |d| {
                                d.child(button("new-group", pod_ui::Icon::Users, crate::strings::GROUP_330, crate::strings::FAN_OUT_ONE_PROMPT_TO_SEVERAL_AGENTS_CTRL_SHIFT_N, |w, window, cx| w.open_new_group_dialog(window, cx)))
                            })
                            // Decorative divider between the two groups (border.subtle, 3:1 exempt).
                            .child(
                                div()
                                    .w(px(m.border_width.max(1.)))
                                    .h(px(pod_ui::tokens::ICON_SIZE))
                                    .mx(px(pod_ui::tokens::HALF_SPACE))
                                    .flex_shrink_0()
                                    .bg(rgb(t.border_subtle)),
                            )
                            .when(self.caps.orch, |d| {
                                d.child(button("agent-tree", pod_ui::Icon::ListTree, crate::strings::AGENT, crate::strings::AGENT_TREE_GROUPS_TASKS_AND_TERMINALS_STARTED_FROM_OTHER_TERMINAL, |w, window, cx| w.open_agent_tree(window, cx)))
                            })
                            .child(button("grid", pod_ui::Icon::LayoutGrid, crate::strings::GRID, crate::strings::ARRANGE_OPEN_PANELS_IN_A_GRID_CTRL_SHIFT_G, |w, window, cx| w.arrange_grid(window, cx))),
                    ),
            )
            .child(list)
            // Remote machines (docs/17 R4); draws nothing without profiles.
            .child(self.machines.clone())
    }

    fn render_row(
        &self,
        t: &TerminalVm,
        ws: &WeakEntity<Self>,
        body: pod_ui::TypeStep,
        meta: pod_ui::TypeStep,
    ) -> impl IntoElement {
        let mut badge = crate::orch::terminal_badge(t);
        if !self.conn.is_connected() {
            badge.stale_since = Some(crate::strings::CONNECTION_LOST.into());
        }
        let detail = terminal_row_detail(t, &badge);
        let id = t.id.clone();
        let open_ws = ws.clone();
        let menu_ws = ws.clone();
        let selected = self.focused_terminal.as_deref() == Some(&t.id);
        let tk = crate::theme::tokens();
        let agent = crate::agent_kind::identify_in(t, &self.tasks).kind;
        // Under a task the mark starts where the task's title does; loose terminals
        // sit at the task level, their mark where a task's chevron is.
        let indent = if self.tasks.iter().any(|task| task.terminals.contains(&t.id)) {
            TASK_TITLE_X
        } else {
            TASK_PAD
        };
        let mode = crate::theme::mode();
        let stale = badge.stale_since.is_some();
        // Calm and settled: the ink mark alone (its word is the tooltip and the name);
        // approval and error: the seal and the word (W6, DESIGN.md › 상태 강조).
        let status = meta
            .apply(div().flex().flex_shrink_0().items_center().gap_1())
            .child(
                badge
                    .status_mark(SharedString::from(format!("row-status-{id}", id = t.id)))
                    .size(STATUS_MARK)
                    .icon_only()
                    .render(mode),
            )
            .when(stale, |d| {
                d.child(pod_ui::icon_sized(
                    pod_ui::Icon::WifiOff,
                    STATUS_MARK,
                    crate::theme::tokens().text_secondary,
                ))
            });
        div()
            .id(SharedString::from(format!("row-{id}")))
            .qa_id({
                let id = id.clone();
                move || format!("row-{id}")
            })
            .role(Role::TreeItem)
            .aria_label(format!(
                "{} · {} | {detail}",
                self.label_of(t),
                agent.accessible_name()
            ))
            .w_full()
            .h_full()
            .flex()
            .items_center()
            .gap_2()
            .pl(px(indent))
            .pr(px(ROW_PAD_RIGHT))
            .min_w_0()
            .border_l_2()
            .border_color(if selected {
                rgb(tk.accent_fg)
            } else {
                gpui_kit::transparent_black().into()
            })
            .when(selected, |d| d.bg(rgb(tk.bg_selected)))
            .hover(|s| {
                s.bg(rgb(if selected {
                    tk.bg_selected
                } else {
                    tk.bg_hover
                }))
            })
            // Worker row (docs/10 §D4.6, §D5.11): agent mark + name + status icon and text on the right.
            .child(crate::agent_kind::mark_el(
                &format!("row-{id}"),
                &agent,
                pod_ui::tokens::ICON_SIZE,
            ))
            .child(
                body.apply(div().flex_1().min_w_0().truncate())
                    .text_color(rgb(if selected {
                        tk.text_primary
                    } else {
                        tk.text_secondary
                    }))
                    .child(self.label_of(t)),
            )
            .child(status)
            .on_click(move |_, window, cx| {
                let _ = open_ws.update(cx, |w, cx| w.open_terminal(&id, false, window, cx));
            })
            // The full name leads (a long one truncates in the row), then the status detail.
            .tooltip({
                let tip = format!("{}\n{detail}", self.label_of(t));
                move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                }
            })
            .context_menu({
                let id = t.id.clone();
                let running = t.is_running();
                move |menu, _, _| {
                    let ws = menu_ws.clone();
                    let id = id.clone();
                    menu.item(
                        PopupMenuItem::new(if running {
                            crate::strings::KILL_TERMINAL_112
                        } else {
                            crate::strings::REMOVE_EXITED_TERMINAL
                        })
                        .on_click(move |_, window, cx| {
                            let _ = ws.update(cx, |w, cx| {
                                if running {
                                    w.confirm_kill(id.clone(), window, cx)
                                } else {
                                    w.remove(id.clone(), window, cx)
                                }
                            });
                        }),
                    )
                }
            })
    }
}

/// The sidebar as a separate view so it can be embedded with `cached`: it is
/// rebuilt only when the workspace data changes, not on every terminal frame.
#[derive(Clone, Debug, PartialEq)]
enum SidebarItem {
    /// (name, accessible label `name · 작업 N`, task count)
    Repo(String, String, usize),
    Task(String),
    Terminal(String),
}

impl SidebarItem {
    fn key(&self) -> String {
        match self {
            Self::Repo(id, _, _) => format!("repo:{id}"),
            Self::Task(id) => format!("task:{id}"),
            Self::Terminal(id) => format!("terminal:{id}"),
        }
    }
}

pub struct Sidebar {
    ws: WeakEntity<Workspace>,
    pub(super) focus: FocusHandle,
    pub(crate) selected: Option<String>,
    scroll: UniformListScrollHandle,
    filter: Entity<InputState>,
    _filter_sub: Subscription,
}

impl Sidebar {
    pub(super) fn new(
        ws: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter =
            cx.new(|cx| InputState::new(window, cx).placeholder(crate::strings::SIDEBAR_SEARCH));
        let sub = cx.subscribe(
            &filter,
            |_, _, _: &gpui_kit::component::input::InputEvent, cx| cx.notify(),
        );
        // `.tab_index()` only applies to element-owned handles; a tracked handle must be a tab stop itself.
        Self {
            ws,
            focus: cx.focus_handle().tab_stop(true),
            selected: None,
            scroll: UniformListScrollHandle::new(),
            filter,
            _filter_sub: sub,
        }
    }

    fn items(&self, cx: &App) -> Vec<SidebarItem> {
        let Some(ws) = self.ws.upgrade() else {
            return vec![];
        };
        let w = ws.read(cx);
        let query = self.filter.read(cx).value().to_lowercase();
        let query = query.trim();
        let empty_collapsed = Default::default();
        let collapsed = if query.is_empty() {
            &cx.global::<crate::theme::Settings>().collapsed
        } else {
            &empty_collapsed
        };
        let label = |t: &TerminalVm| w.label_of(t);
        TreeData::of(w, &label).rows(collapsed, query)
    }
    /// Tree depth of every row key ([`TreeData::depths`]).
    fn depths(&self, cx: &App) -> HashMap<String, usize> {
        let Some(ws) = self.ws.upgrade() else {
            return HashMap::new();
        };
        let w = ws.read(cx);
        let label = |t: &TerminalVm| w.label_of(t);
        TreeData::of(w, &label).depths()
    }
    fn activate(&mut self, item: &SidebarItem, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = Some(item.key());
        self.follow(item, cx);
        match item {
            SidebarItem::Terminal(id) => {
                let _ = self
                    .ws
                    .update(cx, |w, cx| w.open_terminal(id, false, window, cx));
            }
            _ => {
                let mut settings = cx.global::<crate::theme::Settings>().clone();
                let key = item.key();
                if !settings.collapsed.remove(&key) {
                    settings.collapsed.insert(key);
                }
                let _ = settings.save();
                cx.set_global(settings);
                cx.notify();
            }
        }
    }
}

/// Height of an action button inside a tree row of `row` px: the density's
/// `hit` area, but never taller than the row that clips it (dense rows are
/// 22 px against 28, comfortable rows 34 px against 36).
pub(crate) fn row_action_height(hit: f32, row: f32) -> f32 {
    hit.min(row)
}

impl Sidebar {
    /// An open project agent graph follows the repository row selected here.
    fn follow(&self, item: &SidebarItem, cx: &mut Context<Self>) {
        match item {
            SidebarItem::Repo(name, _, _) => {
                let _ = self
                    .ws
                    .update(cx, |w, cx| w.follow_project_selection(name, cx));
            }
            // A local folder task row is its folder's project row.
            SidebarItem::Task(id) => {
                let _ = self.ws.update(cx, |w, cx| {
                    let key = w
                        .task(id)
                        .filter(|t| t.local)
                        .and_then(crate::project_graph::model::ProjectKey::of_task);
                    if let Some(key) = key {
                        w.follow_project(key, cx);
                    }
                });
            }
            SidebarItem::Terminal(_) => {}
        }
    }
}

/// The workspace data the tree shows, borrowed for one pass: which rows there
/// are and how deep, decided apart from drawing them.
struct TreeData<'a> {
    repos: &'a [RepoVm],
    tasks: &'a [TaskVm],
    terminals: &'a [TerminalVm],
    /// A terminal's display name (`Workspace::label_of`).
    label: &'a dyn Fn(&TerminalVm) -> String,
}

impl<'a> TreeData<'a> {
    fn of(w: &'a Workspace, label: &'a dyn Fn(&TerminalVm) -> String) -> Self {
        Self {
            repos: &w.repos,
            tasks: &w.tasks,
            terminals: &w.terminals,
            label,
        }
    }

    fn terminal(&self, id: &str) -> Option<&'a TerminalVm> {
        self.terminals.iter().find(|t| t.id == id)
    }

    fn task(&self, id: &str) -> Option<&'a TaskVm> {
        self.tasks.iter().find(|t| t.id == id)
    }

    /// The rows: every repo (registered or named by a task) with its tasks and
    /// their terminals unless folded in `collapsed`, then the tasks without a
    /// repo, then terminals of no task. A non-empty `query` (lower case) keeps
    /// the rows that match it or lead to a match; the caller passes no folds
    /// while searching.
    fn rows(&self, collapsed: &BTreeSet<String>, query: &str) -> Vec<SidebarItem> {
        let mut rows = Vec::new();
        let mut included = HashSet::new();
        let repos: std::collections::BTreeSet<_> = self
            .repos
            .iter()
            .map(|r| r.name.clone())
            .chain(self.tasks.iter().filter_map(|t| t.repo.clone()))
            .collect();
        for repo in repos {
            let tasks: Vec<_> = self
                .tasks
                .iter()
                .filter(|t| t.repo.as_deref() == Some(&repo))
                .collect();
            rows.push(SidebarItem::Repo(
                repo.clone(),
                crate::tr!(TASKS_123; ; repo, tasks.len()),
                tasks.len(),
            ));
            for t in &tasks {
                included.extend(t.terminals.iter().cloned());
            }
            if collapsed.contains(&format!("repo:{repo}")) {
                continue;
            }
            for t in tasks {
                rows.push(SidebarItem::Task(t.id.clone()));
                if !collapsed.contains(&format!("task:{}", t.id)) {
                    for id in &t.terminals {
                        if self.terminal(id).is_some() {
                            rows.push(SidebarItem::Terminal(id.clone()));
                        }
                    }
                }
            }
        }
        for t in self.tasks {
            if t.repo.is_none() {
                rows.push(SidebarItem::Task(t.id.clone()));
                for id in &t.terminals {
                    included.insert(id.clone());
                    if !collapsed.contains(&format!("task:{}", t.id)) {
                        rows.push(SidebarItem::Terminal(id.clone()));
                    }
                }
            }
        }
        for t in self.terminals {
            if !included.contains(&t.id) {
                rows.push(SidebarItem::Terminal(t.id.clone()));
            }
        }
        if !query.is_empty() {
            // Agent kinds match too: `claude`, `codex`, `셸` (docs/10 §D5.11).
            let matches_terminal = |id: &str| {
                self.terminal(id).is_some_and(|t| {
                    let kind = crate::agent_kind::identify_in(t, self.tasks).kind;
                    format!(
                        "{} {} {} {}",
                        (self.label)(t),
                        t.id,
                        t.program,
                        kind.search_terms()
                    )
                    .to_lowercase()
                    .contains(query)
                })
            };
            let matches_task_text = |t: &TaskVm| {
                format!(
                    "{} {} {} {}",
                    t.title,
                    t.id,
                    t.branch.as_deref().unwrap_or(""),
                    t.repo.as_deref().unwrap_or("")
                )
                .to_lowercase()
                .contains(query)
            };
            // The task's own agent keeps the task row, not its other (e.g. Codex) terminals.
            let matches_task = |t: &TaskVm| {
                matches_task_text(t)
                    || t.agent
                        .as_deref()
                        .and_then(crate::agent_kind::from_task_agent)
                        .is_some_and(|k| k.search_terms().contains(query))
            };
            rows.retain(|row| match row {
                SidebarItem::Repo(repo, _, _) => {
                    repo.to_lowercase().contains(query)
                        || self.tasks.iter().any(|t| {
                            t.repo.as_ref() == Some(repo)
                                && (matches_task(t)
                                    || t.terminals.iter().any(|id| matches_terminal(id)))
                        })
                }
                SidebarItem::Task(id) => self.task(id).is_some_and(|t| {
                    matches_task(t) || t.terminals.iter().any(|id| matches_terminal(id))
                }),
                SidebarItem::Terminal(id) => {
                    matches_terminal(id)
                        || self
                            .tasks
                            .iter()
                            .any(|t| t.terminals.contains(id) && matches_task_text(t))
                }
            });
        }
        rows
    }

    /// Tree depth of every row key: repo 0, task 1 (0 without a repo), terminal one below its task.
    fn depths(&self) -> HashMap<String, usize> {
        let mut out = HashMap::new();
        for t in self.tasks {
            let depth = usize::from(t.repo.is_some());
            if let Some(repo) = &t.repo {
                out.insert(format!("repo:{repo}"), 0);
            }
            out.insert(format!("task:{}", t.id), depth);
            for id in &t.terminals {
                out.insert(format!("terminal:{id}"), depth + 1);
            }
        }
        out
    }
}

/// Sidebar row geometry (W6): a task row's left padding and chevron, where its title
/// starts (worker rows put their mark there), the right padding every row's trailing
/// status shares so it lines up in one column, and the status mark size.
const TASK_PAD: f32 = pod_ui::tokens::SPACE[3] + pod_ui::tokens::HALF_SPACE;
/// One small-mark size for the chevron and the status marks (the `StatusMark` default).
const MARK: f32 = pod_ui::tokens::ICON_SIZE - pod_ui::tokens::HALF_SPACE;
const CHEVRON: f32 = MARK;
const TASK_TITLE_X: f32 = TASK_PAD + CHEVRON + pod_ui::tokens::SPACE[2];
const ROW_PAD_RIGHT: f32 = pod_ui::tokens::SPACE[3];
const STATUS_MARK: f32 = MARK;

/// A task's counts as its row shows them: a failed exit is an error (the seal's
/// octagon), not a plain exit, so the seal, the tooltip and the accessible name agree.
fn task_summary(ids: &[String], terminals: &[TerminalVm]) -> pod_ui::StatusSummary {
    let mut summary = crate::orch::summary_of(ids.iter(), terminals);
    let failed = ids
        .iter()
        .filter_map(|id| terminals.iter().find(|t| &t.id == id))
        .filter(|t| {
            let b = crate::orch::terminal_badge(t);
            b.state == pod_status::AgentState::Exited
                && b.emphasis() == pod_ui::StatusEmphasis::Attention
        })
        .count();
    summary.error += failed;
    summary.exited -= failed;
    summary
}

/// What a task row shows (docs/10 §D4.6, W6): the title, then only what needs the user,
/// as seals with their own shapes (error octagon, then the answer shield) and counts. A
/// calm task shows no status of its own: its worker rows carry the ink marks, and the
/// tooltip gives the full title, the branch and every non-zero count.
#[derive(Debug, PartialEq)]
struct TaskRow {
    title: String,
    /// Terminals in error (incl. failed exits) and waiting on the user.
    error: usize,
    blocked: usize,
    total: usize,
    tooltip: String,
}

impl TaskRow {
    /// `task`: `None` once it left the list (an empty row); `terminals`: all of them.
    fn new(task: Option<&TaskVm>, terminals: &[TerminalVm]) -> Self {
        let summary = task_summary(task.map_or(&[][..], |t| &t.terminals), terminals);
        let title = task.map(|t| t.title.clone()).unwrap_or_default();
        let detail = format!(
            "{} · {}",
            task.and_then(|t| t.branch.as_deref()).unwrap_or("—"),
            crate::orch::summary_short(&summary)
        );
        Self {
            tooltip: if title.is_empty() {
                detail
            } else {
                format!("{title}\n{detail}")
            },
            title,
            error: summary.error,
            blocked: summary.blocked,
            total: summary.total,
        }
    }
}

impl Render for Sidebar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(ws) = self.ws.upgrade() else {
            return div().into_any_element();
        };
        let items = Rc::new(self.items(cx));
        let rows = items.clone();
        let depths = self.depths(cx);
        // One row height per theme density (docs/10 §D4.6: task and worker are single lines).
        let height = pod_ui::themes::metrics().density.row;
        let collapsed = cx.global::<crate::theme::Settings>().collapsed.clone();
        let filtering = !self.filter.read(cx).value().trim().is_empty();
        let list = uniform_list(
            "workspace-tree",
            items.len(),
            cx.processor(move |sidebar, range: std::ops::Range<usize>, _, cx| {
                let Some(ws) = sidebar.ws.upgrade() else {
                    return Vec::new();
                };
                let tk = crate::theme::tokens();
                let mode = crate::theme::mode();
                // Hierarchy by type role (DESIGN.md › TypeRole): repo and task names are
                // Label, worker names Body, counts Meta.
                let (label, body, meta) = (
                    pod_ui::TypeRole::Label.step(cx),
                    pod_ui::TypeRole::Body.step(cx),
                    pod_ui::TypeRole::Meta.step(cx),
                );
                // The tree owns the one chevron (docs/10 §D4.5); leaves get none.
                let chevron = |key: &str| {
                    pod_ui::icon_sized(
                        if !filtering && collapsed.contains(key) {
                            pod_ui::Icon::ChevronRight
                        } else {
                            pod_ui::Icon::ChevronDown
                        },
                        CHEVRON,
                        tk.text_muted,
                    )
                };
                range
                    .map(|i| {
                        let item = rows[i].clone();
                        let key = item.key();
                        let action = item.clone();
                        let row = match &item {
                            SidebarItem::Terminal(id) => ws
                                .read(cx)
                                .terminal(id)
                                .map(|t| {
                                    ws.read(cx)
                                        .render_row(t, &sidebar.ws, body, meta)
                                        .into_any_element()
                                })
                                .unwrap_or_else(|| div().into_any_element()),
                            SidebarItem::Repo(name, _, count) => div()
                                .w_full()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap_2()
                                .pl_2()
                                .pr_1()
                                .text_color(rgb(tk.text_secondary))
                                .child(chevron(&key))
                                .child(pod_ui::icon_sized(
                                    pod_ui::Icon::FolderGit2,
                                    CHEVRON,
                                    tk.text_muted,
                                ))
                                .child(
                                    label
                                        .apply(div().flex_1().min_w_0().truncate())
                                        .child(name.clone()),
                                )
                                .child(
                                    meta.apply(div().flex_shrink_0())
                                        .text_color(rgb(tk.text_muted))
                                        .child(crate::tr!(TASKS; ; count)),
                                )
                                // Project agent graph (docs/09 §8.1): a tab stop of its
                                // own; its click must not fold the row.
                                .child({
                                    let (ws, repo) = (sidebar.ws.clone(), name.clone());
                                    let qa = name.clone();
                                    pod_ui::IconButton::new(
                                        SharedString::from(format!("graph-action-{name}")),
                                        pod_ui::Icon::GitMerge,
                                        crate::project_graph::copy::action_label(name),
                                    )
                                    .tooltip(crate::project_graph::copy::action_tip(name))
                                    .render(mode, move |window, cx| {
                                        cx.stop_propagation();
                                        let _ = ws.update(cx, |w, cx| {
                                            w.open_project_graph(&repo, window, cx)
                                        });
                                    })
                                    // Inside the row: the row clips (overflow hidden), so a
                                    // taller button would advertise rows it cannot be clicked in.
                                    .h(px(row_action_height(pod_ui::hit_area(), height)))
                                    .flex_shrink_0()
                                    .qa_id(move || format!("graph-action:{qa}"))
                                })
                                .into_any_element(),
                            SidebarItem::Task(id) => {
                                let w = ws.read(cx);
                                let task = w.task(id);
                                let kinds = task
                                    .map(|k| crate::agent_kind::task_kinds(k, &w.terminals))
                                    .unwrap_or_default();
                                // Title + needs-you seals only (W6): a calm task is ink and
                                // grey, its words in the tooltip and accessible name.
                                let TaskRow {
                                    title,
                                    error,
                                    blocked,
                                    total: _,
                                    tooltip,
                                } = TaskRow::new(task, &w.terminals);
                                let local = task.is_some_and(|k| k.local);
                                // One seal per kind, shape and word (Shape-And-Word Rule):
                                // the octagon with 오류 N, the shield with 응답 N (the status
                                // bar's and the accessible name's words).
                                let seal = |kind: &str,
                                            glyph: pod_ui::Icon,
                                            word: &str,
                                            n: usize| {
                                    let name = format!("{word} {n}");
                                    let tip = name.clone();
                                    meta.apply(
                                        div()
                                            .id(SharedString::from(format!(
                                                "task-seal-{kind}-{id}"
                                            )))
                                            .role(Role::Status)
                                            .aria_label(name)
                                            .flex()
                                            .flex_shrink_0()
                                            .items_center()
                                            .gap_1(),
                                    )
                                    .font_weight(FontWeight(pod_ui::tokens::WEIGHT_STRONG as f32))
                                    .text_color(rgb(tk.text_primary))
                                    .child(pod_ui::status_glyph(
                                        glyph,
                                        pod_ui::StatusEmphasis::Attention,
                                        STATUS_MARK,
                                        mode,
                                    ))
                                    .child(format!("{word} {}", pod_ui::count_text(n)))
                                    .tooltip(
                                        move |window, cx| {
                                            gpui_kit::component::tooltip::Tooltip::new(tip.clone())
                                                .build(window, cx)
                                        },
                                    )
                                };
                                div()
                                    .id(SharedString::from(format!("task-label-{id}")))
                                    .w_full()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .pl(px(TASK_PAD))
                                    .pr(px(ROW_PAD_RIGHT))
                                    .child(chevron(&key))
                                    .child(
                                        label
                                            .apply(div().flex_1().min_w_0().truncate())
                                            .text_color(rgb(tk.text_primary))
                                            .child(title),
                                    )
                                    // The task's agents as small marks (docs/10 §D5.11).
                                    .when(!kinds.is_empty(), |d| {
                                        d.child(crate::agent_kind::stack_el(
                                            &format!("task-{id}"),
                                            &kinds,
                                            12.,
                                        ))
                                    })
                                    // A local folder has no repository row: its task row
                                    // carries the folder's graph and history action.
                                    .when_some(
                                        task.filter(|k| k.local).and_then(|k| {
                                            let key =
                                                crate::project_graph::model::ProjectKey::of_task(
                                                    k,
                                                )?;
                                            Some((key.label(&w.tasks), key))
                                        }),
                                        |d, (name, key)| {
                                            let ws = sidebar.ws.clone();
                                            let qa = id.clone();
                                            d.child(
                                                pod_ui::IconButton::new(
                                                    SharedString::from(format!(
                                                        "graph-action-task-{id}"
                                                    )),
                                                    pod_ui::Icon::GitMerge,
                                                    crate::project_graph::copy::local_action_label(
                                                        &name,
                                                    ),
                                                )
                                                .tooltip(
                                                    crate::project_graph::copy::local_action_tip(
                                                        &name,
                                                    ),
                                                )
                                                .render(mode, move |window, cx| {
                                                    cx.stop_propagation();
                                                    let key = key.clone();
                                                    let _ = ws.update(cx, |w, cx| {
                                                        w.open_project(key, window, cx)
                                                    });
                                                })
                                                .h(px(row_action_height(
                                                    pod_ui::hit_area(),
                                                    height,
                                                )))
                                                .flex_shrink_0()
                                                .qa_id(move || format!("graph-action:task:{qa}")),
                                            )
                                        },
                                    )
                                    .when(error > 0, |d| {
                                        d.child(seal(
                                            "error",
                                            pod_ui::Icon::OctagonX,
                                            crate::strings::ERROR,
                                            error,
                                        ))
                                    })
                                    .when(blocked > 0, |d| {
                                        d.child(seal(
                                            "blocked",
                                            pod_ui::Icon::ShieldQuestion,
                                            crate::strings::COUNT_BLOCKED,
                                            blocked,
                                        ))
                                    })
                                    .tooltip({
                                        let detail = tooltip;
                                        move |window, cx| {
                                            gpui_kit::component::tooltip::Tooltip::new(
                                                detail.clone(),
                                            )
                                            .build(window, cx)
                                        }
                                    })
                                    .context_menu({
                                        let id = id.clone();
                                        let ws = sidebar.ws.clone();
                                        move |menu, _, _| {
                                            let reopen_ws = ws.clone();
                                            let reopen_id = id.clone();
                                            let (a, b, c, f, r) = (
                                                ws.clone(),
                                                ws.clone(),
                                                ws.clone(),
                                                ws.clone(),
                                                ws.clone(),
                                            );
                                            let (ia, ib, ic, ifl, ir) = (
                                                id.clone(),
                                                id.clone(),
                                                id.clone(),
                                                id.clone(),
                                                id.clone(),
                                            );
                                            let menu = menu
                                                .item(
                                                    PopupMenuItem::new("작업 다시 열기").on_click(
                                                        move |_, window, cx| {
                                                            let _ =
                                                                reopen_ws.update(cx, |w, cx| {
                                                                    w.reopen_task(
                                                                        reopen_id.clone(),
                                                                        window,
                                                                        cx,
                                                                    )
                                                                });
                                                        },
                                                    ),
                                                )
                                                .item(
                                                    PopupMenuItem::new(
                                                        crate::strings::TASK_DETAILS,
                                                    )
                                                    .on_click(move |_, window, cx| {
                                                        let _ = a.update(cx, |w, cx| {
                                                            w.open_task_dialog(
                                                                ia.clone(),
                                                                window,
                                                                cx,
                                                            )
                                                        });
                                                    }),
                                                );
                                            // Review is a Git diff: a local folder task has none.
                                            let menu = if local {
                                                menu
                                            } else {
                                                menu.item(
                                                    PopupMenuItem::new(
                                                        crate::strings::REVIEW_CHANGES,
                                                    )
                                                    .on_click(move |_, window, cx| {
                                                        let _ = b.update(cx, |w, cx| {
                                                            w.open_review(&ib, window, cx)
                                                        });
                                                    }),
                                                )
                                            };
                                            menu.item(
                                                PopupMenuItem::new(crate::strings::OPEN_FILES)
                                                    .on_click(move |_, window, cx| {
                                                        let _ = f.update(cx, |w, cx| {
                                                            w.open_editor(
                                                                &ifl, None, false, window, cx,
                                                            )
                                                        });
                                                    }),
                                            )
                                            .item(
                                                PopupMenuItem::new(
                                                    crate::strings::ADD_SHELL_TERMINAL,
                                                )
                                                .on_click(move |_, window, cx| {
                                                    let _ = c.update(cx, |w, cx| {
                                                        w.task_terminal(ic.clone(), window, cx)
                                                    });
                                                }),
                                            )
                                            // Asks first (what is stopped, what is kept).
                                            .item(
                                                PopupMenuItem::new(crate::strings::REMOVE_TASK)
                                                    .on_click(move |_, window, cx| {
                                                        let _ = r.update(cx, |w, cx| {
                                                            w.request_remove_task(
                                                                ir.clone(),
                                                                false,
                                                                window,
                                                                cx,
                                                            )
                                                        });
                                                    }),
                                            )
                                        }
                                    })
                                    .into_any_element()
                            }
                        };
                        let mark = key.clone();
                        div()
                            .id(SharedString::from(key.clone()))
                            .qa_id(move || format!("sidebar-row:{mark}"))
                            .when(!matches!(item, SidebarItem::Terminal(_)), |d| {
                                let name = match &item {
                                    SidebarItem::Repo(_, label, _) => label.clone(),
                                    SidebarItem::Task(id) => {
                                        let w = ws.read(cx);
                                        match w.task(id) {
                                            Some(t) => task_accessible_name(t, &w.terminals),
                                            None => id.clone(),
                                        }
                                    }
                                    SidebarItem::Terminal(id) => id.clone(),
                                };
                                // Repo/task rows fold (←/→): their state is part of the tree semantics.
                                d.role(Role::TreeItem)
                                    .aria_label(name)
                                    .aria_selected(sidebar.selected.as_ref() == Some(&key))
                                    .aria_expanded(filtering || !collapsed.contains(&key))
                            })
                            .h(px(height))
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .w_full()
                            .when(sidebar.selected.as_ref() == Some(&key), |d| {
                                d.bg(rgb(tk.bg_selected))
                            })
                            .when(
                                sidebar.selected.as_ref() != Some(&key)
                                    && !matches!(item, SidebarItem::Terminal(_)),
                                |d| d.hover(|s| s.bg(rgb(tk.bg_hover))),
                            )
                            .on_click(
                                cx.listener(move |s, _, window, cx| {
                                    s.activate(&action, window, cx)
                                }),
                            )
                            .child(row)
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .flex_1()
        .min_h_0()
        .into_any_element();
        let list = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .px_2()
                    .pb_2()
                    .child(Input::new(&self.filter).small().prefix(pod_ui::icon_sized(
                        pod_ui::Icon::Search,
                        14.,
                        crate::theme::tokens().text_muted,
                    ))),
            )
            .child(list)
            .into_any_element();
        let title = pod_ui::TypeRole::Title.step(cx);
        let content = ws.read(cx).render_sidebar(&self.ws, list, title);
        div()
            .id("sidebar-navigation")
            .h_full()
            .track_focus(&self.focus)
            .tab_index(0)
            .role(Role::Tree)
            .aria_label("저장소와 작업 탐색")
            .focus_visible(|s| pod_ui::focus_style(s, crate::theme::mode()))
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, window, cx| {
                let selected = items
                    .iter()
                    .position(|r| Some(&r.key()) == s.selected.as_ref());
                if e.keystroke.key == "enter" {
                    if let Some(row) = selected.and_then(|i| items.get(i)) {
                        s.activate(row, window, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                let filtering = !s.filter.read(cx).value().trim().is_empty();
                let collapsed = cx.global::<crate::theme::Settings>().collapsed.clone();
                let nodes: Vec<TreeNode> = items
                    .iter()
                    .map(|r| TreeNode {
                        depth: depths.get(&r.key()).copied().unwrap_or(0),
                        parent: !matches!(r, SidebarItem::Terminal(_)),
                        expanded: filtering || !collapsed.contains(&r.key()),
                    })
                    .collect();
                let Some(step) = tree_key(&nodes, selected, e.keystroke.key.as_str()) else {
                    return;
                };
                match step {
                    TreeStep::Select(i) => {
                        if let Some(row) = items.get(i) {
                            s.selected = Some(row.key());
                            s.follow(row, cx);
                            // Nearest: a row below the edge scrolls into view at the bottom
                            // instead of jumping to the top on every ↓ (the list stays put).
                            s.scroll.scroll_to_item(i, ScrollStrategy::Nearest);
                            cx.notify();
                        }
                    }
                    TreeStep::Fold(i, expand) => {
                        if let Some(row) = items.get(i).filter(|_| !filtering) {
                            let mut settings = cx.global::<crate::theme::Settings>().clone();
                            if expand {
                                settings.collapsed.remove(&row.key());
                            } else {
                                settings.collapsed.insert(row.key());
                            }
                            let _ = settings.save();
                            cx.set_global(settings);
                            cx.notify();
                        }
                    }
                }
                cx.stop_propagation();
            }))
            .child(content)
            .into_any_element()
    }
}

/// Tooltip and accessible-name detail of a sidebar terminal row. An
/// unreachable (v19) terminal is dimmed like a lost one; its reason leads.
pub(super) fn terminal_row_detail(t: &TerminalVm, badge: &pod_ui::StatusBadge) -> String {
    let detail = format!(
        "{} | {}",
        badge.detail(),
        crate::chrome::freshness(t.status.as_ref())
    );
    match t.lost_reason() {
        Some(reason) => format!("{reason} | {detail}"),
        None => detail,
    }
}

/// A sidebar row as the keyboard sees it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TreeNode {
    pub depth: usize,
    /// Repo/task rows fold; terminals are leaves.
    pub parent: bool,
    pub expanded: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TreeStep {
    Select(usize),
    /// Fold row `i` (true = expand).
    Fold(usize, bool),
}

/// WAI-ARIA tree keys (ui-13): ↑/↓ move (the first ↓ with nothing selected picks the
/// first row), Home/End, → expands a folded parent or enters its first child,
/// ← folds an open parent or moves to the parent row.
pub(crate) fn tree_key(nodes: &[TreeNode], selected: Option<usize>, key: &str) -> Option<TreeStep> {
    let last = nodes.len().checked_sub(1)?;
    let Some(i) = selected.filter(|i| *i <= last) else {
        return matches!(key, "down" | "up" | "home" | "right")
            .then_some(TreeStep::Select(if key == "up" { last } else { 0 }))
            .or((key == "end").then_some(TreeStep::Select(last)));
    };
    let node = nodes[i];
    match key {
        "down" => Some(TreeStep::Select((i + 1).min(last))),
        "up" => Some(TreeStep::Select(i.saturating_sub(1))),
        "home" => Some(TreeStep::Select(0)),
        "end" => Some(TreeStep::Select(last)),
        "right" if node.parent && !node.expanded => Some(TreeStep::Fold(i, true)),
        "right" if node.parent => nodes
            .get(i + 1)
            .filter(|n| n.depth > node.depth)
            .map(|_| TreeStep::Select(i + 1))
            .or(Some(TreeStep::Select(i))),
        "left" if node.parent && node.expanded => Some(TreeStep::Fold(i, false)),
        "left" => Some(TreeStep::Select(
            (0..i)
                .rev()
                .find(|j| nodes[*j].depth < node.depth)
                .unwrap_or(i),
        )),
        "right" => Some(TreeStep::Select(i)),
        _ => None,
    }
}

/// A task row's accessible name: title, agents and the counts the dot/badge show
/// (`응답 1 · 실패 1 …`, docs/10 §4.4), so a screen reader finds the task that needs the user.
pub(crate) fn task_accessible_name(t: &TaskVm, terminals: &[TerminalVm]) -> String {
    let kinds = crate::agent_kind::task_kinds(t, terminals);
    let summary = task_summary(&t.terminals, terminals);
    let mut name = t.title.clone();
    if !kinds.is_empty() {
        name = format!(
            "{name} · {}",
            kinds
                .iter()
                .map(|k| k.accessible_name())
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    if summary.total > 0 {
        name = format!("{name} · {}", crate::orch::summary_short(&summary));
    }
    name
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;
    use std::collections::BTreeSet;

    use super::{SidebarItem, TaskRow, TreeData};
    use crate::source::TestBackend;
    use crate::vm::{RepoVm, TaskVm, TerminalVm};

    /// Repo `sample` with task `sample/login` (a1 working), task `solo/t`
    /// without a repo (b1 blocked), and x1 in no task.
    fn data() -> (Vec<RepoVm>, Vec<TaskVm>, Vec<TerminalVm>) {
        let repos = vec![RepoVm {
            name: "sample".into(),
            path: "C:/fixtures/sample".into(),
            default_base: Some("main".into()),
        }];
        let mut solo = TestBackend::task("solo/t", "단독", "solo", &["b1"]);
        solo.repo = None;
        let tasks = vec![
            TestBackend::task("sample/login", "로그인", "sample", &["a1"]),
            solo,
        ];
        let terminals = vec![
            TestBackend::terminal("a1", "작업자", Some("sample/login"), "working"),
            TestBackend::terminal("b1", "리뷰 봇", Some("solo/t"), "blocked"),
            TestBackend::terminal("x1", "x 셸", None, "idle"),
        ];
        (repos, tasks, terminals)
    }

    fn label(t: &TerminalVm) -> String {
        t.name.clone().unwrap_or_else(|| t.id.clone())
    }

    fn keys(rows: Vec<SidebarItem>) -> Vec<String> {
        rows.iter().map(SidebarItem::key).collect()
    }

    #[test]
    fn tree_rows_nest_repo_task_terminal_and_fold() {
        let (repos, tasks, terminals) = data();
        let tree = TreeData {
            repos: &repos,
            tasks: &tasks,
            terminals: &terminals,
            label: &label,
        };
        let none = BTreeSet::new();
        let rows = tree.rows(&none, "");
        assert!(
            matches!(&rows[0], SidebarItem::Repo(name, _, 1) if name == "sample"),
            "{rows:?}"
        );
        assert_eq!(
            keys(rows),
            [
                "repo:sample",
                "task:sample/login",
                "terminal:a1",
                "task:solo/t",
                "terminal:b1",
                "terminal:x1"
            ]
        );
        let folded = BTreeSet::from(["repo:sample".to_string()]);
        assert_eq!(
            keys(tree.rows(&folded, "")),
            ["repo:sample", "task:solo/t", "terminal:b1", "terminal:x1"]
        );
        let folded = BTreeSet::from(["task:sample/login".to_string(), "task:solo/t".to_string()]);
        assert_eq!(
            keys(tree.rows(&folded, "")),
            [
                "repo:sample",
                "task:sample/login",
                "task:solo/t",
                "terminal:x1"
            ]
        );
        let depths = tree.depths();
        let depth = |key: &str| depths.get(key).copied();
        assert_eq!(
            [
                depth("repo:sample"),
                depth("task:sample/login"),
                depth("terminal:a1"),
                depth("task:solo/t"),
                depth("terminal:b1"),
                depth("terminal:x1"),
            ],
            [Some(0), Some(1), Some(2), Some(0), Some(1), None]
        );
    }

    #[test]
    fn tree_search_keeps_matches_and_the_rows_that_lead_to_them() {
        let (repos, tasks, terminals) = data();
        let tree = TreeData {
            repos: &repos,
            tasks: &tasks,
            terminals: &terminals,
            label: &label,
        };
        let none = BTreeSet::new();
        assert_eq!(
            keys(tree.rows(&none, "작업자")),
            ["repo:sample", "task:sample/login", "terminal:a1"],
            "a terminal's name keeps its task and repo"
        );
        assert_eq!(
            keys(tree.rows(&none, "단독")),
            ["task:solo/t", "terminal:b1"],
            "a task's title keeps its terminals"
        );
        assert_eq!(keys(tree.rows(&none, "x1")), ["terminal:x1"]);
        assert!(tree.rows(&none, "없는 이름").is_empty());
    }

    #[test]
    fn task_row_counts_answers_and_names_the_branch() {
        let (_, tasks, terminals) = data();
        let row = TaskRow::new(Some(&tasks[1]), &terminals);
        let summary = crate::orch::summary_of(tasks[1].terminals.iter(), &terminals);
        assert_eq!(
            row,
            TaskRow {
                title: "단독".into(),
                error: 0,
                blocked: 1,
                total: 1,
                // The full title leads: the row truncates it (W6).
                tooltip: format!("단독\npod/단독 · {}", crate::orch::summary_short(&summary)),
            }
        );
        let row = TaskRow::new(Some(&tasks[0]), &terminals);
        assert_eq!(
            (row.error, row.blocked, row.total),
            (0, 0, 1),
            "working: calm, no seal"
        );
        let mut failed = terminals.clone();
        failed.push(TestBackend::terminal("e1", "실패", Some("solo/t"), "error"));
        let mut exited = TestBackend::terminal("e2", "실패 종료", Some("solo/t"), "idle");
        exited.live = crate::vm::Liveness::Exited {
            code: Some(3),
            killed: false,
        };
        failed.push(exited);
        let mut task = tasks[1].clone();
        task.terminals.extend(["e1".into(), "e2".into()]);
        let row = TaskRow::new(Some(&task), &failed);
        assert_eq!(
            (row.error, row.blocked),
            (2, 1),
            "an error and a failed exit are errors; the answer still counts"
        );
        let gone = TaskRow::new(None, &terminals);
        assert_eq!(
            (gone.title.as_str(), gone.error, gone.blocked, gone.total),
            ("", 0, 0, 0)
        );
        assert!(gone.tooltip.starts_with("— · "), "{}", gone.tooltip);
    }
}
