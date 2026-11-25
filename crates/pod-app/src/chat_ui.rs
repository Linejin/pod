//! A panel-local, memory-only conversation view; terminal lifetime is independent.
use crate::source::PoddSource;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Disableable as _, Sizable as _};
use gpui_kit::*;
use podd::protocol::*;
use std::time::Duration;

pub struct ChatView {
    source: PoddSource,
    terminal: String,
    session: Option<String>,
    snapshot: Option<ChatSnapshot>,
    input: Entity<InputState>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    prefer_input: bool,
    _input_focus: Subscription,
    _submit: Subscription,
    error: Option<String>,
    visible: bool,
    busy: bool,
    sending: bool,
    /// Even if podd is restarted, this panel will not automatically retry an
    /// ambiguous write. Keep the draft for inspection in that case.
    uncertain: bool,
    _poll: Task<()>,
}

impl ChatView {
    pub fn new(
        source: PoddSource,
        terminal: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("같은 세션에 후속 메시지"));
        let input_focus = input.read(cx).focus_handle(cx);
        let input_focus = cx.on_focus(&input_focus, window, |s, _, _| s.prefer_input = true);
        let submit = cx.subscribe_in(&input, window, |s, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { shift: false, .. }) {
                s.send(window, cx);
            }
        });
        let poll = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                if this
                    .update(cx, |s, cx| {
                        if s.visible {
                            s.refresh(cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            source,
            terminal,
            session: None,
            snapshot: None,
            input,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            prefer_input: false,
            _input_focus: input_focus,
            _submit: submit,
            error: None,
            visible: false,
            busy: false,
            sending: false,
            uncertain: false,
            _poll: poll,
        }
    }

    pub fn show(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.visible = visible;
        if visible {
            self.refresh(cx);
        }
    }

    pub fn preferred_focus(&self, cx: &App) -> FocusHandle {
        if self.prefer_input {
            self.input.read(cx).focus_handle(cx)
        } else {
            self.focus.clone()
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.sending {
            return;
        }
        self.busy = true;
        let call = self.source.call::<AgentChatRead>(&ChatReadParams {
            terminal: self.terminal.clone(),
            session: self.session.clone(),
        });
        cx.spawn(async move |this, cx| {
            let result = call.await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                match result {
                    Ok(snapshot) => {
                        if s.session.as_ref().is_some_and(|id| id != &snapshot.session) {
                            s.error = Some("세션 ID 불일치: 다른 대화를 표시하지 않습니다. CLI에서 확인하세요.".into());
                        } else {
                            s.session = Some(snapshot.session.clone());
                            s.snapshot = Some(snapshot);
                            if !s.uncertain {
                                s.error = None;
                            }
                        }
                    }
                    Err(e) => {
                        // Do not display old content as a newly verified session.
                        s.error = Some(e.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn can_send(&self) -> bool {
        !self.busy
            && !self.sending
            && !self.uncertain
            && self.error.is_none()
            && self
                .snapshot
                .as_ref()
                .is_some_and(|s| s.ticket.is_some() && s.state == ChatState::Idle)
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_send() {
            return;
        }
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        let s = self.snapshot.as_mut().unwrap();
        let Some(ticket) = s.ticket.take() else {
            return;
        };
        let call = self.source.call::<AgentChatSend>(&ChatSendParams {
            terminal: self.terminal.clone(),
            session: s.session.clone(),
            ticket,
            text: text.clone(),
        });
        self.sending = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = call.await;
            let _ = this.update_in(cx, |s, window, cx| {
                s.sending = false;
                match result {
                    Ok(receipt) if receipt.outcome == "accepted" => {
                        if s.input.read(cx).value().as_ref() == text {
                            s.input.update(cx, |i, cx| i.set_value("", window, cx));
                        }
                        s.refresh(cx);
                    }
                    _ => {
                        s.uncertain = true;
                        s.error = Some("전송 결과를 확인할 수 없습니다. 자동 재전송하지 않습니다. CLI에서 대화를 확인하세요. 초안은 유지됩니다.".into());
                    }
                }
                cx.notify();
            });
        }).detach();
    }
}

impl Focusable for ChatView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ChatView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = crate::theme::tokens();
        let mut body = div()
            .id("agent-chat-history")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .p_3()
            .flex()
            .flex_col()
            .gap_3();
        if let Some(error) = &self.error {
            body = body.child(div().text_color(rgb(t.warning_fg)).child(error.clone()));
        } else if let Some(s) = &self.snapshot {
            body = body
                .child(div().text_xs().text_color(rgb(t.text_muted)).child(format!(
                    "{} · {} · {}\n{}",
                    s.provider, s.session, s.version, s.cwd
                )))
                .child(div().text_sm().child(s.notice.clone()));
            if s.truncated {
                body = body.child(div().text_xs().child("최근 100개 항목 중 사용자/응답 메시지를 표시합니다. 이전 대화는 CLI에서 확인하세요."));
            }
            for m in &s.messages {
                body =
                    body.child(
                        div()
                            .p_2()
                            .rounded_md()
                            .bg(rgb(t.bg_chrome))
                            .child(div().text_xs().text_color(rgb(t.text_muted)).child(
                                match m.role {
                                    ChatRole::User => "사용자",
                                    ChatRole::Assistant => "Codex",
                                },
                            ))
                            .child(div().text_sm().child(m.text.clone())),
                    );
            }
        } else {
            body = body.child("같은 에이전트 세션과 터미널 소유권 확인 중…");
        }
        div().size_full().flex().flex_col().track_focus(&self.focus)
            .child(body)
            .child(div().flex().gap_2().p_2().items_center()
                .child(div().flex_1().child(Input::new(&self.input).aria_label("이 터미널 세션의 후속 메시지")))
                .child(Button::new("agent-chat-send").small().label("보내기")
                    .disabled(!self.can_send())
                    .on_click(cx.listener(|s, _, w, cx| s.send(w, cx)))))
            .child(div().px_2().pb_2().text_xs().text_color(rgb(t.text_muted))
                .child("승인·로그인·슬래시 명령은 CLI에서 처리하세요. 전환은 작업을 다시 시작하지 않습니다."))
    }
}

#[cfg(test)]
mod tests {
    use super::ChatView;
    use crate::agent_kind::AgentKind;
    use crate::native_qa::{Harness, seed_two_tasks};
    use crate::panel::TerminalPanel;
    use crate::source::SourceError;
    use gpui_kit::{Entity, Focusable};
    use podd::protocol::*;
    use serde_json::json;
    use std::cell::Cell;
    use std::rc::Rc;

    fn panel(h: &mut Harness, id: &str) -> Entity<TerminalPanel> {
        let ws = h.ws.clone();
        h.cx.update(|w, cx| {
            ws.update(cx, |ws, cx| ws.open_terminal(id, false, w, cx));
            ws.read(cx)
                .live_panels()
                .into_iter()
                .find(|p| p.read(cx).terminal_id == id)
                .unwrap()
        })
    }

    fn fixture(h: &mut Harness, state: Rc<Cell<u8>>, sends: Rc<Cell<usize>>) {
        h.backend.rpc = Some(Box::new(move |method, p| match method {
            "agent.chat.read" if state.get() == 3 => Some(Err(SourceError {
                code: None,
                message: "fixture: disconnected".into(),
            })),
            "agent.chat.read" => Some(Ok(json!({
                "session":if state.get()==5 { "wrong-session".into() } else { format!("session-{}", p["terminal"].as_str().unwrap()) },
                "cwd":"C:/fixtures/task", "provider":"Codex", "version":"0.172.0",
                "state":match state.get() { 1 => "working", 2 => "approval", _ => "idle" },
                "messages":[{"id":"u1","role":"user","text":"fixture prompt"},{"id":"a1","role":"assistant","text":"fixture response"}],
                "truncated":false,"ticket":if state.get()==0 { Some("fixture-ticket") } else { None }, "notice":"fixture status"
            }))),
            "agent.chat.send" => {
                sends.set(sends.get() + 1);
                Some(Ok(if state.get() == 4 {
                    json!({"outcome":"unknown"})
                } else {
                    json!({"outcome":"accepted","turn":"turn-2"})
                }))
            }
            _ => None,
        }));
    }

    #[test]
    fn running_toggle_keeps_terminal_session_draft_and_focus() {
        let mut h = Harness::new("chat-toggle", seed_two_tasks);
        fixture(&mut h, Rc::new(Cell::new(1)), Rc::new(Cell::new(0)));
        let p = panel(&mut h, "w1");
        let (view, chat) = h.cx.update(|w, cx| {
            p.update(cx, |p, cx| {
                p.set_agent(AgentKind::Codex, cx);
                p.set_chat_visible(true, w, cx);
                (p.view.entity_id(), p.chat.clone())
            })
        });
        h.settle();
        h.cx.update(|w, cx| {
            chat.update(cx, |s, cx| {
                assert_eq!(s.snapshot.as_ref().unwrap().state, ChatState::Working);
                assert!(!s.can_send());
                s.input
                    .update(cx, |i, cx| i.set_value("draft for w1", w, cx));
            })
        });
        for visible in [false, true, false, true] {
            h.cx.update(|w, cx| {
                p.update(cx, |p, cx| {
                    p.set_chat_visible(visible, w, cx);
                    assert_eq!(p.view.entity_id(), view);
                    assert!(p.focus_handle(cx).is_focused(w));
                })
            });
            h.settle();
        }
        h.keys("ctrl-shift-h");
        h.settle();
        h.cx.update(|_, cx| assert!(!chat.read(cx).visible));
        h.keys("ctrl-shift-h");
        h.settle();
        h.cx.update(|_, cx| assert!(chat.read(cx).visible));
        h.cx.update(|_, cx| {
            let s = chat.read(cx);
            assert_eq!(s.session.as_deref(), Some("session-w1"));
            assert_eq!(s.input.read(cx).value().as_ref(), "draft for w1");
            assert_eq!(s.snapshot.as_ref().unwrap().messages.len(), 2);
        });
        assert!(
            h.backend.typed.is_empty(),
            "toggle must never inject terminal input"
        );
        assert!(
            !h.backend
                .calls
                .iter()
                .any(|m| m.starts_with("agent.chat.send")
                    || m.starts_with("terminal.run")
                    || m.starts_with("terminal.kill"))
        );
    }

    #[test]
    fn once_only_send_approval_reconnect_and_task_isolation() {
        let mut h = Harness::new("chat-send", seed_two_tasks);
        let state = Rc::new(Cell::new(0));
        let sends = Rc::new(Cell::new(0));
        fixture(&mut h, state.clone(), sends.clone());
        let p = panel(&mut h, "w1");
        let chat = h.cx.update(|w, cx| {
            p.update(cx, |p, cx| {
                p.set_agent(AgentKind::Codex, cx);
                p.set_chat_visible(true, w, cx);
                p.chat.clone()
            })
        });
        h.settle();
        h.cx.update(|w, cx| {
            chat.update(cx, |s, cx| {
                s.input.update(cx, |i, cx| i.set_value("one prompt", w, cx));
                s.send(w, cx);
                s.send(w, cx);
            })
        });
        h.settle();
        assert_eq!(sends.get(), 1);
        for phase in [2, 3, 5, 0] {
            state.set(phase);
            h.cx.update(|_, cx| chat.update(cx, ChatView::refresh));
            h.settle();
            h.cx.update(|_, cx| assert_eq!(chat.read(cx).can_send(), phase == 0));
        }
        state.set(4);
        h.cx.update(|w, cx| {
            chat.update(cx, |s, cx| {
                s.input
                    .update(cx, |i, cx| i.set_value("uncertain draft", w, cx));
                s.send(w, cx);
            })
        });
        h.settle();
        state.set(0);
        h.cx.update(|_, cx| chat.update(cx, ChatView::refresh));
        h.settle();
        h.cx.update(|w, cx| {
            chat.update(cx, |s, cx| {
                assert!(s.uncertain);
                assert!(!s.can_send());
                assert_eq!(s.input.read(cx).value().as_ref(), "uncertain draft");
                s.send(w, cx);
            })
        });
        assert_eq!(sends.get(), 2, "uncertain writes are never retried");
        let other = panel(&mut h, "b1");
        h.cx.update(|w, cx| {
            other.update(cx, |p, cx| {
                p.set_agent(AgentKind::Shell, cx);
                p.set_chat_visible(true, w, cx);
                assert!(!p.chat.read(cx).visible);
                assert_eq!(p.chat.read(cx).input.read(cx).value().as_ref(), "");
                assert!(p.chat.read(cx).session.is_none());
            })
        });
        assert!(h.backend.typed.is_empty());
    }
}
