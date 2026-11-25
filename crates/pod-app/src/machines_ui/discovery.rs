//! The explicit transport and Tailscale peer picker. Discovery runs off the UI
//! thread and never connects. Saving consumes a selection; connecting verifies
//! it again through pod-remote, so a stale list cannot bypass the binding check.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::base::Disableable;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::InputState;
use gpui_kit::*;
use pod_remote::ConnectionMethod;
use pod_remote::tailscale::{Binding, Status};

use super::board::Discovery;
use crate::qa_marks::QaId;
use crate::theme::tokens;

pub struct Picker {
    pub transport: Cell<ConnectionMethod>,
    status: RefCell<Option<Result<Status, String>>>,
    loading: Cell<bool>,
    discover: Option<Discovery>,
}

impl Picker {
    pub fn new(transport: ConnectionMethod, discover: Option<Discovery>) -> Self {
        Self {
            transport: Cell::new(transport),
            status: RefCell::default(),
            loading: Cell::new(false),
            discover,
        }
    }

    pub fn binding(&self, host: &str) -> Result<Option<Binding>, String> {
        if self.transport.get() == ConnectionMethod::Ssh {
            return Ok(None);
        }
        match self.status.borrow().as_ref() {
            Some(Ok(status)) => status.select(host).map(Some).map_err(|e| e.to_string()),
            Some(Err(e)) => Err(e.clone()),
            None => Err("먼저 Tailscale 기기 확인을 눌러 대상을 확인하세요.".into()),
        }
    }

    pub fn render(self: &Rc<Self>, host: &Entity<InputState>, cx: &App) -> Div {
        let mut body = div().flex().flex_col().gap_2();
        let mut choices = div().flex().gap_2();
        for (method, id, label) in [
            (
                ConnectionMethod::Tailscale,
                "machine-transport-tailscale",
                "Tailscale (기본)",
            ),
            (ConnectionMethod::Ssh, "machine-transport-ssh", "SSH (호환)"),
        ] {
            let selected = self.transport.get() == method;
            let label = if selected {
                format!("● {label}")
            } else {
                label.to_string()
            };
            let picker = self.clone();
            choices = choices.child(Button::new(id).label(label).qa_id(|| id.into()).on_click(
                move |_, window, _| {
                    picker.transport.set(method);
                    window.refresh();
                },
            ));
        }
        body = body.child(choices);
        if self.transport.get() == ConnectionMethod::Ssh {
            return body;
        }

        body = body.child(note(
            "Tailscale 사설 경로 위에 시스템 OpenSSH를 사용합니다. 대상 확인 후 저장하세요.",
        ));
        let label = if self.loading.get() {
            "기기 확인 중…"
        } else {
            "Tailscale 기기 확인 / 새로고침"
        };
        let picker = self.clone();
        body = body.child(
            Button::new("machine-tailscale-refresh")
                .label(label)
                .disabled(self.loading.get())
                .qa_id(|| "machine-tailscale-refresh".into())
                .on_click(move |_, window, cx| {
                    let Some(discover) = picker.discover.clone() else {
                        return;
                    };
                    picker.loading.set(true);
                    picker.status.borrow_mut().take();
                    let picker = picker.clone();
                    window
                        .spawn(cx, async move |cx| {
                            let result = cx
                                .background_executor()
                                .spawn(async move { discover() })
                                .await;
                            *picker.status.borrow_mut() = Some(result);
                            picker.loading.set(false);
                            let _ = cx.update(|window, _| window.refresh());
                        })
                        .detach();
                    window.refresh();
                }),
        );
        match self.status.borrow().as_ref() {
            Some(Err(e)) => body = body.child(note(e.clone()).text_color(rgb(tokens().danger_fg))),
            Some(Ok(status)) => {
                let mut peers = div()
                    .id("machine-tailscale-peers")
                    .max_h(px(120.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1();
                for (i, peer) in status.peers.iter().enumerate() {
                    let Some(ip) = peer.addresses.first() else {
                        continue;
                    };
                    let host = host.clone();
                    let address = ip.to_string();
                    let offline = !peer.online || peer.expired;
                    let label = format!(
                        "{} · {}{}",
                        peer.dns_name,
                        address,
                        if offline {
                            " · 오프라인/만료"
                        } else {
                            ""
                        }
                    );
                    peers = peers.child(
                        Button::new(SharedString::from(format!("machine-peer-{i}")))
                            .label(label)
                            .disabled(offline)
                            .qa_id(|| format!("machine-peer-{i}"))
                            .on_click(move |_, window, cx| {
                                // Explicit IP selection also handles short-name collisions.
                                host.update(cx, |h, cx| h.set_value(address.clone(), window, cx));
                            }),
                    );
                }
                if status.peers.is_empty() {
                    peers = peers.child(note("확인할 수 있는 원격 Tailscale 기기가 없습니다."));
                }
                body = body.child(peers);
                if let Ok(binding) = status.select(host.read(cx).value().trim()) {
                    body = body.child(note(format!(
                        "저장할 메시 IP: {} · 기기 {}",
                        binding.address, binding.peer_id
                    )));
                }
            }
            None => {}
        }
        body
    }
}

fn note(text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(rgb(tokens().text_muted))
        .child(text.into())
}
