//! "발견된 세션" page (docs/18 §7): agent sessions found on this PC, with
//! resume / register / hide. Discovery runs in podd (`sessions.*`); this
//! module only shows and asks. Uses the existing components and tokens.
//!
//! Layout (A-P7): this file owns the page's state ([`SessionsUi`]), the panel
//! with its dock identity (`PodSessions`) and the open / is-open entry points.
//! The actions a session offers, headings, ages and the card / page lines
//! are in [`model`]; the `sessions.*` requests with their busy / error
//! transitions and the resumed terminal in [`controller`]; the page and the
//! cards in [`view`]; the wording ([`s`]) in [`copy`]. Tests:
//! `sessions_ui::tests` (pure, and the page in the headless workspace against
//! a scripted podd on fixture data).

use gpui_kit::component::dock::panel_handle;
use gpui_kit::*;
use podd::protocol::SessionsList;

use crate::workspace::Workspace;

mod controller;
mod copy;
mod model;
#[cfg(test)]
mod tests;
pub(crate) mod transcript;
mod transcript_view;
mod view;

pub(crate) use copy::{
    enable_name, preview_before, preview_label, preview_name, s, settings_failed,
    view_conversation_name,
};

/// What the app knows about discovered sessions.
#[derive(Default)]
pub(crate) struct SessionsUi {
    pub list: Option<SessionsList>,
    pub loading: bool,
    /// A re-read was asked while `sessions.list` was in flight: read once
    /// more when it answers, so the page does not keep a stale list.
    pub reread: bool,
    pub scanning: bool,
    pub failed: bool,
    pub show_hidden: bool,
    /// A resumed terminal to open once the workspace lists it.
    pub pending_open: Option<String>,
    pub panel: Option<WeakEntity<SessionsPanel>>,
    /// A first read was queued by [`ensure_loaded`] and has not started.
    pub queued: bool,
    /// A `sessions.settings` change is in flight: its buttons wait (one
    /// change at a time, so a double click cannot send two).
    pub saving: bool,
    /// The last settings change podd refused, with its message: shown where
    /// the change was asked, with a retry that sends the same change.
    pub settings_error: Option<(podd::protocol::SessionsSettingsParams, String)>,
    /// Sessions whose `sessions.resume` is in flight or whose new terminal
    /// the workspace does not list yet (key → terminal id once podd
    /// answered): their resume buttons wait, and a second request is not sent.
    pub resuming: std::collections::BTreeMap<String, Option<String>>,
}

impl Global for SessionsUi {}

fn state(cx: &mut App) -> &mut SessionsUi {
    cx.default_global::<SessionsUi>()
}

/// What another view (the project agent history) reads of the page state.
#[derive(Clone, Debug, Default)]
pub(crate) struct SessionsView {
    pub list: Option<SessionsList>,
    pub loading: bool,
    pub scanning: bool,
    pub failed: bool,
    pub show_hidden: bool,
    /// A settings change is in flight.
    pub saving: bool,
    /// The last refused settings change's message (a retry resends it).
    pub settings_error: Option<String>,
    /// Session keys whose resume is pending.
    pub resuming: Vec<String>,
}

impl SessionsView {
    pub fn resuming(&self, key: &str) -> bool {
        self.resuming.iter().any(|k| k == key)
    }
}

pub(crate) fn snapshot(cx: &App) -> SessionsView {
    cx.try_global::<SessionsUi>()
        .map(|s| SessionsView {
            list: s.list.clone(),
            loading: s.loading,
            scanning: s.scanning,
            failed: s.failed,
            show_hidden: s.show_hidden,
            saving: s.saving,
            settings_error: s.settings_error.as_ref().map(|(_, m)| m.clone()),
            resuming: s.resuming.keys().cloned().collect(),
        })
        .unwrap_or_default()
}

/// Re-read `sessions.list` (one read at a time, as on the page).
pub(crate) fn reload(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    state(cx).queued = false;
    controller::refresh(ws, cx);
}

/// `sessions.changed` or a reconnect: re-read when a view shows the list.
pub(crate) fn changed(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    if page_open(cx) || ws.project_graph_open() {
        reload(ws, cx);
    }
}

/// Read the list once if nothing has (a view restored with the layout).
/// A failed read is not repeated here; the view offers a retry.
pub(crate) fn ensure_loaded(ws: &WeakEntity<Workspace>, cx: &mut App) {
    let st = state(cx);
    if st.list.is_some() || st.loading || st.failed || st.queued {
        return;
    }
    st.queued = true;
    let ws = ws.clone();
    cx.defer(move |cx| {
        if let Some(w) = ws.upgrade() {
            w.update(cx, |w, cx| {
                if std::mem::take(&mut state(cx).queued) {
                    controller::refresh(w, cx);
                }
            });
        }
    });
}

/// Turn discovery on (the explicit opt-in), then scan once, as the page does.
/// `preview: Some(false)` turns first prompts off in the same change, so the
/// first scan never stores one; `None` keeps the saved preview setting.
pub(crate) fn enable(ws: &WeakEntity<Workspace>, preview: Option<bool>, cx: &mut App) {
    controller::settings(
        ws,
        podd::protocol::SessionsSettingsParams {
            enabled: Some(true),
            preview,
        },
        cx,
    );
}

/// Turn discovery off (podd forgets what it read; hidden flags and links stay).
pub(crate) fn disable(ws: &WeakEntity<Workspace>, cx: &mut App) {
    controller::settings(
        ws,
        podd::protocol::SessionsSettingsParams {
            enabled: Some(false),
            preview: None,
        },
        cx,
    );
}

/// Show first prompts or not (turning them off deletes the stored ones).
pub(crate) fn set_preview(ws: &WeakEntity<Workspace>, on: bool, cx: &mut App) {
    controller::settings(
        ws,
        podd::protocol::SessionsSettingsParams {
            enabled: None,
            preview: Some(on),
        },
        cx,
    );
}

/// Send the refused settings change again.
pub(crate) fn retry_settings(ws: &WeakEntity<Workspace>, cx: &mut App) {
    controller::retry_settings(ws, cx);
}

/// 다시 찾기: scan the stores again.
pub(crate) fn rescan(ws: &WeakEntity<Workspace>, cx: &mut App) {
    controller::scan(ws, false, cx);
}

/// Show or hide hidden sessions (shared with the page).
pub(crate) fn toggle_hidden(ws: &WeakEntity<Workspace>, cx: &mut App) {
    controller::toggle_hidden(ws, cx);
}

/// `sessions.resume` (podd refuses a running session); the new terminal
/// opens once the workspace lists it.
pub(crate) fn resume(ws: &WeakEntity<Workspace>, key: String, title: String, cx: &mut App) {
    controller::resume(ws, key, title, cx);
}

/// Open a resumed terminal once the workspace lists it (any view showing
/// the list calls this while it renders).
pub(crate) fn open_resumed_terminal(ws: &WeakEntity<Workspace>, window: &mut Window, cx: &mut App) {
    controller::open_resumed(ws, window, cx);
}

/// `sessions.transcript`: the one place the app asks for a session's
/// conversation (docs/18 §8). Only the conversation tab calls it, when the
/// user opened it and while it follows a running session.
pub(crate) fn transcript_call(
    source: &crate::source::PoddSource,
    p: &podd::protocol::SessionsTranscriptParams,
) -> impl std::future::Future<
    Output = Result<podd::protocol::SessionsTranscript, crate::source::SourceError>,
> + use<> {
    source.call::<podd::protocol::SessionsTranscriptMethod>(p)
}

/// 대화 보기: open the session's read-only conversation tab.
pub(crate) fn view_conversation(
    ws: &WeakEntity<Workspace>,
    x: &podd::protocol::DiscoveredSession,
    title: String,
    window: &mut Window,
    cx: &mut App,
) {
    let target = transcript::Target {
        key: x.key.clone(),
        agent: x.agent,
        id: x.id.clone(),
        title,
    };
    if let Some(w) = ws.upgrade() {
        w.update(cx, |w, cx| transcript::open(w, target, window, cx));
    }
}

/// Is the page open (the workspace's empty state must not cover it)?
pub(crate) fn page_open(cx: &App) -> bool {
    cx.try_global::<SessionsUi>()
        .and_then(|s| s.panel.as_ref())
        .is_some_and(|p| p.upgrade().is_some())
}

/// Open (or focus) the page in the center dock.
pub(crate) fn open_page(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    use gpui_kit::component::dock::{DockPlacement, PanelId};
    if let Some(p) = state(cx).panel.as_ref().and_then(|p| p.upgrade()) {
        ws.dock.update(cx, |d, cx| {
            d.select_panel(PanelId::from(p.entity_id()), window, cx)
        });
        let focus = p.read(cx).focus.clone();
        focus.focus(window, cx);
        controller::refresh(ws, cx);
        return;
    }
    let workspace = cx.entity().downgrade();
    let panel = cx.new(|cx| {
        let sub = workspace
            .upgrade()
            .map(|w| cx.observe(&w, |_, _, cx| cx.notify()));
        SessionsPanel {
            workspace,
            focus: cx.focus_handle(),
            _sub: sub,
        }
    });
    state(cx).panel = Some(panel.downgrade());
    let focus = panel.read(cx).focus.clone();
    ws.dock.update(cx, |d, cx| {
        d.add_panel_view(panel_handle(panel), DockPlacement::Center, None, window, cx)
    });
    focus.focus(window, cx);
    controller::refresh(ws, cx);
    ws.touch(cx);
}

pub(crate) struct SessionsPanel {
    workspace: WeakEntity<Workspace>,
    focus: FocusHandle,
    _sub: Option<Subscription>,
}

impl EventEmitter<gpui_kit::base::dock::PanelEvent> for SessionsPanel {}
impl Focusable for SessionsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl gpui_kit::base::dock::Panel for SessionsPanel {
    fn panel_name(&self) -> &'static str {
        "PodSessions"
    }
    fn dump(&self, _: &App) -> gpui_kit::base::dock::PanelState {
        gpui_kit::base::dock::PanelState::new("PodSessions")
    }
    fn on_removed(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.defer(|cx| state(cx).panel = None);
    }
}
impl gpui_kit::component::dock::Panel for SessionsPanel {
    fn tab_name(&self, _: &App) -> Option<SharedString> {
        Some(s::SECTION.into())
    }
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(s::SECTION)
    }
}
