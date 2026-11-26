//! The project agent history section under the graph: one recent-first
//! list of the [`history`](super::history) entries with the discovery state
//! (loading, unavailable, off with its opt-in button, not scanned yet) and the
//! page's own actions (다시 찾기, hidden sessions, resume, open terminal).
//! Every request goes through `sessions_ui`, so the page and this section
//! share one list and one set of settings.

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::copy;
use super::history::{Entry, EntryStatus};
use crate::orch::{tc, tokens};
use crate::qa_marks::QaId;
use crate::sessions_ui::SessionsView;
use crate::workspace::Workspace;

/// The line under the heading for the discovery state; `None` when the list
/// is in and on.
pub(crate) fn discovery_line(s: &SessionsView) -> Option<&'static str> {
    match &s.list {
        None if s.failed && !s.loading => Some(copy::HISTORY_UNAVAILABLE),
        None => Some(copy::HISTORY_LOADING),
        Some(l) if !l.enabled => Some(copy::HISTORY_OFF),
        Some(l) if l.scanned_ms.is_none() => Some(copy::HISTORY_NOT_SCANNED),
        Some(l) if l.truncated => Some(copy::HISTORY_TRUNCATED),
        Some(_) => None,
    }
}

pub(crate) fn status_label(s: &EntryStatus) -> String {
    match s {
        EntryStatus::Running(_) => copy::RUNNING_POD.into(),
        EntryStatus::Exited(Some(code)) => copy::exited(*code),
        EntryStatus::Exited(None) => copy::EXITED.into(),
        EntryStatus::Lost => copy::LOST.into(),
        EntryStatus::NotListed => copy::NOT_LISTED_SHORT.into(),
        EntryStatus::Discovered(state) => {
            use crate::sessions_ui::s;
            use podd::protocol::SessionState as S;
            match state {
                S::RunningPod => s::RUNNING_POD,
                S::RunningOther => s::RUNNING_OTHER,
                S::Resumable => s::RESUMABLE,
                S::Stale => s::STALE,
            }
            .into()
        }
    }
}

/// Where the entry comes from: Pod's own record, or the agent's store only
/// (with how the agent says it was started, when it records that).
pub(crate) fn origin_label(e: &Entry) -> String {
    match (e.pod, e.origin()) {
        (true, _) => copy::ORIGIN_POD.into(),
        (false, Some(o)) => copy::origin_outside(o),
        (false, None) => copy::ORIGIN_OUTSIDE.into(),
    }
}

/// The facts line of an entry: agent, origin, last activity, task, session.
pub(crate) fn facts_line(e: &Entry, task_title: Option<String>, now: u64) -> String {
    let mut facts = vec![
        e.kind.name(),
        origin_label(e),
        copy::last_activity(e.last_ms, now),
    ];
    if let Some(t) = task_title {
        facts.push(t);
    }
    if let Some(s) = &e.session {
        facts.push(copy::session_ref(
            s.agent.label(),
            s.id.get(..8).unwrap_or(&s.id),
        ));
        if let Some(b) = &s.branch {
            facts.push(b.clone());
        }
    }
    facts.join(" · ")
}

/// The section: folded, one line with the count and the unfold button (the
/// map keeps its room); unfolded, the tools, the discovery state and the list.
#[allow(clippy::too_many_arguments)]
pub(crate) fn section(
    local: bool,
    open: bool,
    panel: WeakEntity<super::ProjectGraphPanel>,
    entries: Vec<Entry>,
    sessions: &SessionsView,
    ws: &WeakEntity<Workspace>,
    task_title: &dyn Fn(&str) -> Option<String>,
    now: u64,
) -> AnyElement {
    let t = tokens();
    let enabled = sessions.list.as_ref().is_some_and(|l| l.enabled);
    let toggle = Button::new("history-toggle")
        .label(if open {
            copy::HISTORY_FOLD
        } else {
            copy::HISTORY_UNFOLD
        })
        .compact()
        .accessibility_label(copy::history_toggle_name(open, entries.len()))
        .qa_id(|| "history-toggle".into())
        .on_click(move |_, _, cx| {
            let _ = panel.update(cx, |p, cx| {
                p.history_open = Some(!open);
                cx.notify();
            });
        });
    let heading = div()
        .flex_1()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tc(t.text_muted))
        .child(copy::history_heading(entries.len()));
    let frame = div()
        .id("graph-history")
        .qa_id(|| "graph-history".into())
        .role(Role::Group)
        .aria_label(copy::HISTORY)
        .flex_shrink_0()
        .px_3()
        .py_2()
        .flex()
        .flex_col()
        .gap_1()
        .border_t_1()
        .border_color(tc(t.border_subtle))
        .text_xs()
        .text_color(tc(t.text_secondary));
    if !open {
        return frame
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(heading)
                    .child(toggle),
            )
            .into_any_element();
    }
    let mut tools = div().flex().flex_wrap().items_center().gap_1();
    if enabled {
        let (scan_ws, hidden_ws) = (ws.clone(), ws.clone());
        tools = tools
            .child(
                Button::new("history-rescan")
                    .label(crate::sessions_ui::s::RESCAN)
                    .compact()
                    .loading(sessions.scanning)
                    .accessibility_label(copy::HISTORY_RESCAN_NAME)
                    .qa_id(|| "history-rescan".into())
                    .on_click(move |_, _, cx| crate::sessions_ui::rescan(&scan_ws, cx)),
            )
            .child(
                Button::new("history-hidden")
                    .label(if sessions.show_hidden {
                        crate::sessions_ui::s::HIDE_HIDDEN
                    } else {
                        crate::sessions_ui::s::SHOW_HIDDEN
                    })
                    .compact()
                    .qa_id(|| "history-hidden".into())
                    .on_click(move |_, _, cx| crate::sessions_ui::toggle_hidden(&hidden_ws, cx)),
            );
    }
    let state_line = discovery_line(sessions).map(|line| {
        let mut d = div()
            .id("history-discovery")
            .qa_id(|| "history-discovery".into())
            .role(Role::Status)
            .aria_label(line)
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(div().flex_1().min_w(px(120.)).child(line));
        if sessions.list.as_ref().is_some_and(|l| !l.enabled) {
            let on = ws.clone();
            d = d.child(
                Button::new("history-enable")
                    .label(crate::sessions_ui::s::ENABLE)
                    .primary()
                    .compact()
                    .loading(sessions.scanning)
                    .accessibility_label(crate::sessions_ui::s::ENABLE)
                    .qa_id(|| "history-enable".into())
                    .on_click(move |_, _, cx| crate::sessions_ui::enable(&on, cx)),
            );
        } else if sessions.list.is_none() && sessions.failed && !sessions.loading {
            let again = ws.clone();
            d = d.child(
                Button::new("history-retry")
                    .label(copy::HISTORY_RETRY)
                    .compact()
                    .qa_id(|| "history-retry".into())
                    .on_click(move |_, _, cx| {
                        if let Some(w) = again.upgrade() {
                            w.update(cx, crate::sessions_ui::reload);
                        }
                    }),
            );
        } else if sessions
            .list
            .as_ref()
            .is_some_and(|l| l.scanned_ms.is_none())
        {
            let scan_ws = ws.clone();
            d = d.child(
                Button::new("history-scan")
                    .label(crate::sessions_ui::s::RESCAN)
                    .compact()
                    .loading(sessions.scanning)
                    .qa_id(|| "history-scan".into())
                    .on_click(move |_, _, cx| crate::sessions_ui::rescan(&scan_ws, cx)),
            );
        }
        d
    });
    let empty = entries.is_empty();
    let rows: Vec<AnyElement> = entries
        .into_iter()
        .enumerate()
        .map(|(i, e)| row(i, e, ws, task_title, now))
        .collect();
    frame
        .max_h(px(280.))
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(heading)
                .child(tools)
                .child(toggle),
        )
        .child(div().text_color(tc(t.text_muted)).child(if local {
            copy::HISTORY_HINT_LOCAL
        } else {
            copy::HISTORY_HINT
        }))
        .children(state_line)
        .when(empty, |d| {
            d.child(
                div()
                    .qa_id(|| "history-empty".into())
                    .child(copy::HISTORY_EMPTY),
            )
        })
        .when(!empty, |d| {
            d.child(
                div()
                    .id("history-list")
                    .role(Role::List)
                    .aria_label(copy::HISTORY)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(rows),
            )
        })
        .into_any_element()
}

fn row(
    i: usize,
    e: Entry,
    ws: &WeakEntity<Workspace>,
    task_title: &dyn Fn(&str) -> Option<String>,
    now: u64,
) -> AnyElement {
    let t = tokens();
    let status = status_label(&e.status);
    let facts = facts_line(&e, e.task.as_deref().and_then(task_title), now);
    let name = format!("{} · {status} · {facts}", e.title);
    let qa = format!("history-entry:{}", e.id);
    let mut actions = div().flex().flex_shrink_0().gap_1();
    if let Some(id) = e.terminal.clone() {
        let open_ws = ws.clone();
        actions = actions.child(
            Button::new(("history-open", i))
                .label(copy::OPEN_TERMINAL)
                .compact()
                .accessibility_label(copy::open_entry(&e.title))
                .on_click(move |_, window, cx| {
                    if let Some(w) = open_ws.upgrade() {
                        w.update(cx, |w, cx| w.open_terminal(&id, false, window, cx));
                    }
                }),
        );
    }
    if e.resumable()
        && let Some(s) = e.session.clone()
    {
        let (resume_ws, title) = (ws.clone(), e.title.clone());
        let qa_key = s.key.clone();
        actions = actions.child(
            Button::new(("history-resume", i))
                .label(crate::sessions_ui::s::RESUME)
                .compact()
                .accessibility_label(copy::resume_entry(&e.title))
                .qa_id(move || format!("history-resume:{qa_key}"))
                .on_click(move |_, _, cx| {
                    crate::sessions_ui::resume(&resume_ws, s.key.clone(), title.clone(), cx)
                }),
        );
    }
    div()
        .id(("history-entry", i))
        .qa_id(move || qa)
        .role(Role::ListItem)
        .aria_label(name)
        .flex()
        .items_center()
        .gap_2()
        .py_1()
        .child(crate::agent_kind::mark_el(
            &format!("history-{i}"),
            &e.kind,
            12.,
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(tc(t.text_primary))
                                .child(e.title.clone()),
                        )
                        .child(div().flex_shrink_0().child(status)),
                )
                .child(div().truncate().text_color(tc(t.text_muted)).child(facts)),
        )
        .child(actions)
        .into_any_element()
}
