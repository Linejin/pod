//! The conversation tab (docs/18 §8): the notice that the conversation is
//! read only on request and not stored, what the session offers (its Pod
//! terminal, a read-only note, the protected resume or the missing folder),
//! and the turns, with tool outputs collapsed until the user opens them.
//! There is no input. State and requests are in [`super::transcript`].

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::*;
use podd::protocol::{TranscriptItem, TranscriptRole};

use super::transcript::{Offer, Status, TranscriptPanel};
use super::{copy, s};
use crate::qa_marks::QaId;

impl Render for TranscriptPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = crate::theme::tokens();
        // A session resumed from this tab: show its terminal once listed.
        super::open_resumed_terminal(&self.workspace, window, cx);
        let m = &self.model;
        let title = m.target.title.clone();
        let mut body = div()
            .id("transcript-section")
            .role(Role::Group)
            .aria_label(copy::transcript_tab(&title))
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title.clone()),
            )
            .child(
                div()
                    .id("transcript-notice")
                    .qa_id(|| "transcript-notice".into())
                    .role(Role::Note)
                    .text_sm()
                    .text_color(rgb(t.text_secondary))
                    .child(s::TRANSCRIPT_NOTICE),
            );
        if m.status == Status::Off {
            return frame(
                body.child(
                    div()
                        .id("transcript-off")
                        .qa_id(|| "transcript-off".into())
                        .text_sm()
                        .child(s::TRANSCRIPT_OFF),
                ),
            );
        }
        body = body.child(self.offer_row(&title, cx));
        if let Status::Failed(message) = &m.status {
            let text = copy::transcript_failed(message);
            body = body.child(
                div()
                    .id("transcript-error")
                    .qa_id(|| "transcript-error".into())
                    .role(Role::Alert)
                    .aria_label(text.clone())
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .text_color(rgb(t.danger_fg))
                    .child(div().flex_1().min_w(px(160.)).child(text))
                    .child(
                        Button::new("transcript-retry")
                            .label(s::RETRY)
                            .compact()
                            .qa_id(|| "transcript-retry".into())
                            .on_click(cx.listener(|p, _, _, cx| p.retry(cx))),
                    ),
            );
        }
        if m.status == Status::Loading && m.items.is_empty() {
            return frame(
                body.child(
                    div()
                        .text_sm()
                        .text_color(rgb(t.text_muted))
                        .child(s::TRANSCRIPT_LOADING),
                ),
            );
        }
        if m.truncated {
            body = body.child(
                div()
                    .qa_id(|| "transcript-truncated".into())
                    .text_xs()
                    .text_color(rgb(t.text_muted))
                    .child(s::TRANSCRIPT_TRUNCATED),
            );
        }
        if m.skipped > 0 {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(rgb(t.text_muted))
                    .child(copy::transcript_skipped(m.skipped)),
            );
        }
        if m.items.is_empty() {
            return frame(body.child(div().text_sm().child(s::TRANSCRIPT_EMPTY)));
        }
        let mut list = div()
            .id("transcript-list")
            .role(Role::List)
            .aria_label(copy::transcript_tab(&title))
            .flex()
            .flex_col()
            .gap_2();
        for (i, item) in m.items.iter().enumerate() {
            let shown = m.expanded.contains(&i);
            list = list.child(item_el(i, item, shown, cx));
        }
        frame(body.child(list))
    }
}

fn frame(body: Stateful<Div>) -> Stateful<Div> {
    let t = crate::theme::tokens();
    div()
        .id("transcript-panel")
        .size_full()
        .overflow_y_scroll()
        .p_4()
        .bg(rgb(t.bg_surface))
        .text_color(rgb(t.text_primary))
        .child(body)
}

impl TranscriptPanel {
    /// What the session offers now: its Pod terminal, a read-only note (it
    /// runs in another app), the protected resume, or why it cannot resume.
    fn offer_row(&self, title: &str, cx: &mut Context<Self>) -> AnyElement {
        let t = crate::theme::tokens();
        let m = &self.model;
        let key = m.target.key.clone();
        let mut row = div()
            .id("transcript-offer")
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2();
        if m.state.is_none() {
            return row.into_any_element();
        }
        match m.offer() {
            Offer::OpenTerminal(term) => {
                let ws = self.workspace.clone();
                row = row.child(
                    Button::new("transcript-open")
                        .label(s::OPEN_TERMINAL)
                        .compact()
                        .primary()
                        .accessibility_label(copy::action_name(title, s::OPEN_TERMINAL))
                        .qa_id(|| "transcript-open".into())
                        .on_click(move |_, window, cx| {
                            super::controller::open_terminal(&ws, term.clone(), window, cx)
                        }),
                );
            }
            Offer::ReadOnly => {
                row = row.child(
                    div()
                        .id("transcript-read-only")
                        .qa_id(|| "transcript-read-only".into())
                        .role(Role::Note)
                        .text_sm()
                        .text_color(rgb(t.warning_fg))
                        .child(s::TRANSCRIPT_READ_ONLY),
                );
            }
            Offer::Resume => {
                let pending = super::snapshot(cx).resuming(&key);
                let (ws, title2) = (self.workspace.clone(), title.to_string());
                row = row.child(
                    Button::new("transcript-resume")
                        .label(s::RESUME)
                        .compact()
                        .primary()
                        .loading(pending)
                        .accessibility_label(copy::action_name(title, s::RESUME))
                        .qa_id(|| "transcript-resume".into())
                        .on_click(move |_, _, cx| {
                            super::resume(&ws, key.clone(), title2.clone(), cx)
                        }),
                );
            }
            Offer::NoFolder => {
                row = row.child(
                    div()
                        .qa_id(|| "transcript-no-folder".into())
                        .text_sm()
                        .text_color(rgb(t.text_secondary))
                        .child(s::NO_FOLDER),
                );
            }
        }
        if m.following() {
            row = row.child(
                div()
                    .qa_id(|| "transcript-following".into())
                    .text_xs()
                    .text_color(rgb(t.text_muted))
                    .child(s::TRANSCRIPT_FOLLOWING),
            );
        }
        row.into_any_element()
    }
}

fn item_el(
    i: usize,
    item: &TranscriptItem,
    shown: bool,
    cx: &mut Context<TranscriptPanel>,
) -> AnyElement {
    let t = crate::theme::tokens();
    let (label, fg) = match item.role {
        TranscriptRole::User => (s::ROLE_USER, t.accent_fg),
        TranscriptRole::Agent => (s::ROLE_AGENT, t.text_primary),
        TranscriptRole::Tool => (s::ROLE_TOOL, t.text_muted),
    };
    let head = match (&item.role, &item.tool) {
        (TranscriptRole::Tool, Some(name)) => format!("{label} · {name}"),
        _ => label.to_string(),
    };
    let mut el = div()
        .id(("transcript-item", i))
        .qa_id(move || format!("transcript-item:{i}"))
        .role(Role::ListItem)
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .rounded_md()
        .border_1()
        .border_color(rgb(t.border_subtle))
        .bg(rgb(t.bg_raised))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(fg))
                .child(head),
        );
    if !item.text.is_empty() {
        el = el.child(div().text_sm().child(item.text.clone()));
    }
    if let Some(out) = &item.tool_output {
        let name = item.tool.clone().unwrap_or_else(|| s::ROLE_TOOL.into());
        el = el.child(
            Button::new(("transcript-output", i))
                .label(if shown {
                    s::HIDE_OUTPUT
                } else {
                    s::SHOW_OUTPUT
                })
                .compact()
                .accessibility_label(copy::output_toggle_name(&name, shown))
                .qa_id(move || format!("transcript-output:{i}"))
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.model.toggle_output(i);
                    cx.notify();
                })),
        );
        if shown {
            el = el.child(
                div()
                    .qa_id(move || format!("transcript-output-text:{i}"))
                    .p_2()
                    .rounded_sm()
                    .bg(rgb(t.bg_hover))
                    .text_xs()
                    .font_family("Consolas")
                    .child(out.clone()),
            );
            if item.output_truncated {
                el = el.child(
                    div()
                        .text_xs()
                        .text_color(rgb(t.text_muted))
                        .child(s::OUTPUT_TRUNCATED),
                );
            }
        }
    }
    el.into_any_element()
}
