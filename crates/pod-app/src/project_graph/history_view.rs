//! The project agent history section under the graph: one recent-first
//! list of the [`history`](super::history) entries with the discovery state
//! (loading, unavailable, off with the saved first-prompt setting and its
//! two opt-ins, not scanned yet), the page's own actions (다시 찾기, hidden
//! sessions, first prompts, 끄기, resume, open terminal), a refused settings
//! change with its retry, a pending resume and why an entry cannot be opened
//! or resumed. Every request goes through `sessions_ui`, so the page and this
//! section share one list, one set of settings and one pending state.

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

/// The status shown for an entry: a resume in flight says so (podd has not
/// answered, or its terminal is not listed yet); else the record's status.
pub(crate) fn shown_status(e: &Entry, sessions: &SessionsView) -> String {
    let pending = e
        .session
        .as_ref()
        .is_some_and(|s| sessions.resuming(&s.key));
    if pending {
        crate::sessions_ui::s::RESUMING.into()
    } else {
        status_label(&e.status)
    }
}

/// Why an entry offers neither 터미널 열기 nor 재개, from podd's own hints
/// (`running`, `pod_terminal`, the folder check): `None` when an action is
/// there or nothing blocks one.
pub(crate) fn blocked_note(e: &Entry) -> Option<String> {
    let s = e.session.as_ref()?;
    match &s.running {
        Some(r) => match r.pod_terminal.as_deref() {
            // 터미널 열기 offers the terminal it runs in.
            Some(t) if e.terminal.as_deref() == Some(t) => None,
            Some(t) => Some(copy::running_unlisted(t)),
            None => Some(copy::RUNNING_ELSEWHERE.into()),
        },
        None if !s.cwd_exists => Some(crate::sessions_ui::s::NO_FOLDER.into()),
        None => None,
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

/// The last component of a folder path (`C:\orca\ws\pod-feat\` -> `pod-feat`).
fn folder_name(path: &str) -> Option<&str> {
    path.trim()
        .trim_end_matches(['\\', '/'])
        .rsplit(['\\', '/'])
        .next()
        .filter(|n| !n.is_empty() && !n.ends_with(':'))
}

/// The facts line of an entry: agent, origin, last activity, task, session,
/// the linked worktree folder podd matched, branch.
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
        if let Some(w) = s.matched.worktree.as_deref().and_then(folder_name) {
            facts.push(w.to_string());
        }
        if let Some(b) = &s.branch {
            facts.push(b.clone());
        }
    }
    facts.join(" · ")
}

/// The section: folded, one line with the count, what the list holds and
/// the unfold button (the map keeps its room); unfolded, the tools, the
/// discovery state with its controls and the list.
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
    let enabled = sessions.list.as_ref().map(|l| l.enabled);
    let busy = sessions.scanning || sessions.saving;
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
    let pod = entries.iter().filter(|e| e.pod).count();
    let summary = copy::history_summary(pod, entries.len() - pod, enabled);
    let heading = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_wrap()
        .gap_x_2()
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tc(t.text_muted))
                .child(copy::history_heading(entries.len())),
        )
        .child(
            div()
                .qa_id(|| "history-summary".into())
                .text_color(tc(t.text_muted))
                .child(summary.clone()),
        );
    let frame = div()
        .id("graph-history")
        .qa_id(|| "graph-history".into())
        .role(Role::Group)
        .aria_label(format!("{} · {summary}", copy::HISTORY))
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
    let page_ws = ws.clone();
    let mut tools = div().flex().flex_wrap().items_center().gap_1();
    if enabled == Some(true) {
        let preview = sessions.list.as_ref().is_some_and(|l| l.preview);
        let (scan_ws, hidden_ws, preview_ws, off_ws) =
            (ws.clone(), ws.clone(), ws.clone(), ws.clone());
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
            )
            // The page's own settings, mirrored here.
            .child(
                Button::new("history-preview")
                    .label(crate::sessions_ui::preview_label(preview))
                    .compact()
                    .loading(sessions.saving)
                    .accessibility_label(crate::sessions_ui::preview_name(preview))
                    .qa_id(|| "history-preview".into())
                    .on_click(move |_, _, cx| {
                        crate::sessions_ui::set_preview(&preview_ws, !preview, cx)
                    }),
            )
            .child(
                Button::new("history-disable")
                    .label(crate::sessions_ui::s::DISABLE)
                    .compact()
                    .loading(sessions.saving)
                    .accessibility_label(crate::sessions_ui::s::DISABLE)
                    .qa_id(|| "history-disable".into())
                    .on_click(move |_, _, cx| crate::sessions_ui::disable(&off_ws, cx)),
            );
    }
    tools = tools.child(
        Button::new("history-open-page")
            .label(crate::sessions_ui::s::OPEN_ALL)
            .compact()
            .qa_id(|| "history-open-page".into())
            .on_click(move |_, window, cx| {
                if let Some(w) = page_ws.upgrade() {
                    w.update(cx, |w, cx| crate::sessions_ui::open_page(w, window, cx));
                }
            }),
    );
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
        if let Some(l) = sessions.list.as_ref().filter(|l| !l.enabled) {
            // Before the opt-in: what the saved first-prompt setting does,
            // and a way to turn it off in the same change.
            let (on, bare) = (ws.clone(), ws.clone());
            let preview = l.preview;
            d = d
                .child(
                    div()
                        .w_full()
                        .qa_id(|| "history-preview-before".into())
                        .child(crate::sessions_ui::preview_before(preview)),
                )
                .child(
                    Button::new("history-enable")
                        .label(crate::sessions_ui::s::ENABLE)
                        .primary()
                        .compact()
                        .loading(busy)
                        .accessibility_label(crate::sessions_ui::enable_name(preview))
                        .qa_id(|| "history-enable".into())
                        .on_click(move |_, _, cx| crate::sessions_ui::enable(&on, None, cx)),
                )
                .when(preview, |d| {
                    d.child(
                        Button::new("history-enable-no-preview")
                            .label(crate::sessions_ui::s::ENABLE_NO_PREVIEW)
                            .compact()
                            .loading(busy)
                            .qa_id(|| "history-enable-no-preview".into())
                            .on_click(move |_, _, cx| {
                                crate::sessions_ui::enable(&bare, Some(false), cx)
                            }),
                    )
                });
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
    // A refused settings change stays here with a retry (and its toast).
    let error_line = sessions.settings_error.as_ref().map(|m| {
        let again = ws.clone();
        let text = crate::sessions_ui::settings_failed(m);
        div()
            .id("history-settings-error")
            .qa_id(|| "history-settings-error".into())
            .role(Role::Alert)
            .aria_label(text.clone())
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .text_color(tc(t.danger_fg))
            .child(div().flex_1().min_w(px(120.)).child(text))
            .child(
                Button::new("history-settings-retry")
                    .label(crate::sessions_ui::s::RETRY)
                    .compact()
                    .loading(sessions.saving)
                    .qa_id(|| "history-settings-retry".into())
                    .on_click(move |_, _, cx| crate::sessions_ui::retry_settings(&again, cx)),
            )
    });
    let empty = entries.is_empty();
    let rows: Vec<AnyElement> = entries
        .into_iter()
        .enumerate()
        .map(|(i, e)| row(i, e, ws, sessions, task_title, now))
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
                .child(toggle),
        )
        .child(tools)
        .child(div().text_color(tc(t.text_muted)).child(if local {
            copy::HISTORY_HINT_LOCAL
        } else {
            copy::HISTORY_HINT
        }))
        .children(state_line)
        .children(error_line)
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
    sessions: &SessionsView,
    task_title: &dyn Fn(&str) -> Option<String>,
    now: u64,
) -> AnyElement {
    let t = tokens();
    let status = shown_status(&e, sessions);
    let pending = e
        .session
        .as_ref()
        .is_some_and(|s| sessions.resuming(&s.key));
    let note = if pending { None } else { blocked_note(&e) };
    let facts = facts_line(&e, e.task.as_deref().and_then(task_title), now);
    let name = match &note {
        Some(n) => format!("{} · {status} · {facts} · {n}", e.title),
        None => format!("{} · {status} · {facts}", e.title),
    };
    let qa = format!("history-entry:{}", e.id);
    let mut actions = div().flex().flex_shrink_0().gap_1();
    if let Some(id) = e.terminal.clone() {
        let open_ws = ws.clone();
        let qa_open = e.id.clone();
        actions = actions.child(
            Button::new(("history-open", i))
                .label(copy::OPEN_TERMINAL)
                .compact()
                .accessibility_label(copy::open_entry(&e.title))
                .qa_id(move || format!("history-open:{qa_open}"))
                .on_click(move |_, window, cx| {
                    if let Some(w) = open_ws.upgrade() {
                        w.update(cx, |w, cx| w.open_terminal(&id, false, window, cx));
                    }
                }),
        );
    }
    // 대화 보기 (docs/18 §8): discovered sessions only, listed only while
    // discovery is on; read on request, never stored.
    if let Some(s) = e.session.clone()
        && sessions.list.as_ref().is_some_and(|l| l.enabled)
    {
        let (view_ws, title) = (ws.clone(), e.title.clone());
        let qa_key = s.key.clone();
        actions = actions.child(
            Button::new(("history-conversation", i))
                .label(crate::sessions_ui::s::VIEW_CONVERSATION)
                .compact()
                .accessibility_label(crate::sessions_ui::view_conversation_name(&e.title))
                .qa_id(move || format!("history-conversation:{qa_key}"))
                .on_click(move |_, window, cx| {
                    crate::sessions_ui::view_conversation(&view_ws, &s, title.clone(), window, cx)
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
                // In flight until podd answers and the terminal is listed:
                // inert, so a second click cannot start a second agent.
                .loading(pending)
                .accessibility_label(copy::resume_entry(&e.title))
                .qa_id(move || format!("history-resume:{qa_key}"))
                .on_click(move |_, _, cx| {
                    crate::sessions_ui::resume(&resume_ws, s.key.clone(), title.clone(), cx)
                }),
        );
    }
    let qa_note = e.id.clone();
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
                .child(div().truncate().text_color(tc(t.text_muted)).child(facts))
                .children(note.map(|n| {
                    div()
                        .qa_id(move || format!("history-note:{qa_note}"))
                        .text_color(tc(t.warning_fg))
                        .child(n)
                })),
        )
        .child(actions)
        .into_any_element()
}
