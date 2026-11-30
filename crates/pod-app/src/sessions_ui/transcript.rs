//! The read-only conversation of a discovered session (docs/18 §8): a tab in
//! the center dock that asks podd's `sessions.transcript` for the end of the
//! session's record when the user opens it, then, while the session runs and
//! the tab is open, for the lines added after the cursor about every
//! [`POLL_EVERY`] (one request in flight at most).
//!
//! Nothing here is stored: the tab's layout entry has no content and is not
//! restored, and closing the tab drops the text from memory. There is no way
//! to type into a session that runs in another app; a session that runs in a
//! Pod terminal offers that terminal, and one that does not run offers the
//! existing protected resume (`sessions.resume`).
//!
//! [`TranscriptModel`] is the plain state machine (no window, no requests);
//! [`TranscriptPanel`] sends what it asks for and schedules the polls; the
//! view is in `transcript_view.rs`.

use std::collections::BTreeSet;
use std::time::Duration;

use gpui_kit::component::dock::panel_handle;
use gpui_kit::*;
use podd::protocol::{
    DiscoveredAgent, SessionRunning, SessionState, SessionsList, SessionsTranscript,
    SessionsTranscriptParams, TranscriptItem, sessions_codes,
};

use crate::source::SourceError;
use crate::workspace::Workspace;

/// Poll period while the session runs and the tab is open.
pub(crate) const POLL_EVERY: Duration = Duration::from_secs(2);
/// Items kept in memory while following a running session (the oldest go).
pub(crate) const KEEP_ITEMS: usize = 2000;
/// Dock identity of the tab (never restored: `layout::keep_leaf` drops it).
pub(crate) const PANEL_NAME: &str = "PodSessionTranscript";

/// What the tab is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub key: String,
    pub agent: DiscoveredAgent,
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Status {
    Loading,
    Shown,
    /// Discovery is off: nothing is shown and nothing is asked.
    Off,
    /// The last request failed: the old items stay, with 다시 시도.
    Failed(String),
}

/// What the tab offers, from the latest run state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Offer {
    /// Runs in this Pod terminal.
    OpenTerminal(String),
    /// Runs in another app's terminal: read only, no buttons.
    ReadOnly,
    Resume,
    NoFolder,
}

pub(crate) fn offer(running: Option<&SessionRunning>, cwd_exists: bool) -> Offer {
    match running {
        Some(r) => match &r.pod_terminal {
            Some(t) => Offer::OpenTerminal(t.clone()),
            None => Offer::ReadOnly,
        },
        None if cwd_exists => Offer::Resume,
        None => Offer::NoFolder,
    }
}

/// What to do after a reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    /// Ask again now (the tail, after a reset).
    Now,
    /// Ask again after [`POLL_EVERY`].
    Later,
    Stop,
}

#[derive(Debug)]
pub(crate) struct TranscriptModel {
    pub target: Target,
    pub status: Status,
    pub items: Vec<TranscriptItem>,
    /// Cursor of the next request; `None`: ask for the end of the record.
    pub next: Option<u64>,
    pub truncated: bool,
    pub skipped: u32,
    pub state: Option<SessionState>,
    pub running: Option<SessionRunning>,
    pub cwd_exists: bool,
    pub in_flight: bool,
    /// Tool items whose output is shown (collapsed by default).
    pub expanded: BTreeSet<usize>,
    pub closed: bool,
    /// A reset was just answered with a tail read; a second reset in a row
    /// waits for the next poll instead of asking again at once.
    reset_reread: bool,
}

impl TranscriptModel {
    pub fn new(target: Target) -> Self {
        TranscriptModel {
            target,
            status: Status::Loading,
            items: Vec::new(),
            next: None,
            truncated: false,
            skipped: 0,
            state: None,
            running: None,
            cwd_exists: false,
            in_flight: false,
            expanded: BTreeSet::new(),
            closed: false,
            reset_reread: false,
        }
    }

    /// The next request, or `None` while one is in flight, after closing or
    /// while discovery is off. Marks it in flight.
    pub fn request(&mut self) -> Option<SessionsTranscriptParams> {
        if self.in_flight || self.closed || self.status == Status::Off {
            return None;
        }
        self.in_flight = true;
        if matches!(self.status, Status::Failed(_)) && self.items.is_empty() {
            self.status = Status::Loading;
        }
        Some(SessionsTranscriptParams {
            agent: Some(self.target.agent),
            id: self.target.id.clone(),
            after: self.next,
        })
    }

    /// Poll again while the tab is open, the session runs and the last read
    /// worked.
    pub fn following(&self) -> bool {
        !self.closed && self.status == Status::Shown && self.running.is_some()
    }

    pub fn offer(&self) -> Offer {
        offer(self.running.as_ref(), self.cwd_exists)
    }

    pub fn answered(&mut self, r: Result<SessionsTranscript, SourceError>) -> Next {
        self.in_flight = false;
        if self.closed || self.status == Status::Off {
            return Next::Stop;
        }
        let t = match r {
            Ok(t) => t,
            Err(e) if e.code == Some(sessions_codes::DISCOVERY_OFF) => {
                self.discovery_off();
                return Next::Stop;
            }
            Err(e) => {
                self.status = Status::Failed(e.message);
                return Next::Stop;
            }
        };
        self.state = Some(t.state);
        self.running = t.running;
        self.cwd_exists = t.cwd_exists;
        if t.reset {
            // The record was truncated or replaced: read its end once.
            self.next = None;
            if std::mem::replace(&mut self.reset_reread, true) {
                return if self.following() {
                    Next::Later
                } else {
                    Next::Stop
                };
            }
            return Next::Now;
        }
        let tail = self.next.is_none();
        self.reset_reread = false;
        if tail {
            self.items = t.items;
            self.expanded.clear();
            self.truncated = t.truncated;
            self.skipped = t.skipped;
        } else {
            self.items.extend(t.items);
            self.skipped += t.skipped;
        }
        if self.items.len() > KEEP_ITEMS {
            let drop = self.items.len() - KEEP_ITEMS;
            self.items.drain(..drop);
            self.expanded = self
                .expanded
                .iter()
                .filter_map(|i| i.checked_sub(drop))
                .collect();
            self.truncated = true;
        }
        self.next = Some(t.next);
        self.status = Status::Shown;
        if self.following() {
            Next::Later
        } else {
            Next::Stop
        }
    }

    /// Discovery was turned off: forget the text, ask nothing more.
    pub fn discovery_off(&mut self) {
        self.status = Status::Off;
        self.items.clear();
        self.expanded.clear();
        self.next = None;
        self.truncated = false;
        self.skipped = 0;
        self.running = None;
    }

    /// The session list (re-read on `sessions.changed`) has newer run state.
    /// Returns whether polling should start now.
    pub fn listed(&mut self, list: &SessionsList) -> bool {
        if !list.enabled {
            if self.status != Status::Off {
                self.discovery_off();
            }
            return false;
        }
        let Some(x) = list.sessions.iter().find(|x| x.key == self.target.key) else {
            return false;
        };
        let was_following = self.following();
        self.state = Some(x.state);
        self.running = x.running.clone();
        self.cwd_exists = x.cwd_exists;
        !was_following && self.following() && !self.in_flight
    }

    pub fn toggle_output(&mut self, i: usize) {
        if !self.expanded.remove(&i) {
            self.expanded.insert(i);
        }
    }

    /// The tab closed: drop the text; a reply in flight is ignored.
    pub fn close(&mut self) {
        self.closed = true;
        self.items.clear();
        self.expanded.clear();
    }
}

/// Open tabs by session key (one per session).
#[derive(Default)]
struct Open(std::collections::BTreeMap<String, WeakEntity<TranscriptPanel>>);
impl Global for Open {}

pub(crate) struct TranscriptPanel {
    pub(super) workspace: WeakEntity<Workspace>,
    /// podd, cloned at open (requests never borrow the workspace).
    source: crate::source::PoddSource,
    pub(super) focus: FocusHandle,
    pub(crate) model: TranscriptModel,
    poll: Option<Task<()>>,
    _list: Subscription,
}

impl TranscriptPanel {
    fn new(
        workspace: WeakEntity<Workspace>,
        source: crate::source::PoddSource,
        target: Target,
        cx: &mut Context<Self>,
    ) -> Self {
        // Newer run state and "off" come with the session list.
        let list = cx.observe_global::<super::SessionsUi>(|p: &mut Self, cx| {
            let Some(list) = cx
                .try_global::<super::SessionsUi>()
                .and_then(|s| s.list.clone())
            else {
                return;
            };
            if p.model.listed(&list) {
                p.fetch(cx);
            } else if !p.model.following() {
                p.poll = None;
            }
            cx.notify();
        });
        TranscriptPanel {
            workspace,
            source,
            focus: cx.focus_handle(),
            model: TranscriptModel::new(target),
            poll: None,
            _list: list,
        }
    }

    /// Send the next request (none while one is in flight).
    pub(crate) fn fetch(&mut self, cx: &mut Context<Self>) {
        let Some(p) = self.model.request() else {
            return;
        };
        let call = super::transcript_call(&self.source, &p);
        cx.spawn(async move |this, cx| {
            let r = call.await;
            let _ = this.update(cx, |p, cx| {
                match p.model.answered(r) {
                    Next::Now => p.fetch(cx),
                    Next::Later => p.schedule(cx),
                    Next::Stop => p.poll = None,
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn schedule(&mut self, cx: &mut Context<Self>) {
        self.poll = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(POLL_EVERY).await;
            let _ = this.update(cx, |p, cx| {
                p.poll = None;
                if p.model.following() {
                    p.fetch(cx);
                }
            });
        }));
    }

    /// 다시 시도 after a failure.
    pub(crate) fn retry(&mut self, cx: &mut Context<Self>) {
        self.fetch(cx);
    }
}

/// Open (or focus) the conversation tab of a session and read its end.
pub(crate) fn open(
    ws: &mut Workspace,
    target: Target,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    use gpui_kit::component::dock::{DockPlacement, PanelId};
    if let Some(p) = cx
        .try_global::<Open>()
        .and_then(|o| o.0.get(&target.key))
        .and_then(WeakEntity::upgrade)
    {
        ws.dock.update(cx, |d, cx| {
            d.select_panel(PanelId::from(p.entity_id()), window, cx)
        });
        let focus = p.read(cx).focus.clone();
        focus.focus(window, cx);
        return;
    }
    let workspace = cx.entity().downgrade();
    let key = target.key.clone();
    let source = ws.source.clone();
    let panel = cx.new(|cx| TranscriptPanel::new(workspace, source, target, cx));
    cx.default_global::<Open>().0.insert(key, panel.downgrade());
    let focus = panel.read(cx).focus.clone();
    ws.dock.update(cx, |d, cx| {
        d.add_panel_view(
            panel_handle(panel.clone()),
            DockPlacement::Center,
            None,
            window,
            cx,
        )
    });
    focus.focus(window, cx);
    panel.update(cx, |p, cx| p.fetch(cx));
}

/// The open tab of a session, if any (tests).
#[cfg(test)]
pub(crate) fn panel_of(key: &str, cx: &App) -> Option<Entity<TranscriptPanel>> {
    cx.try_global::<Open>()
        .and_then(|o| o.0.get(key))
        .and_then(WeakEntity::upgrade)
}

impl EventEmitter<gpui_kit::base::dock::PanelEvent> for TranscriptPanel {}
impl Focusable for TranscriptPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl gpui_kit::base::dock::Panel for TranscriptPanel {
    fn panel_name(&self) -> &'static str {
        PANEL_NAME
    }
    /// Only the name: the conversation is never written into the layout.
    fn dump(&self, _: &App) -> gpui_kit::base::dock::PanelState {
        gpui_kit::base::dock::PanelState::new(PANEL_NAME)
    }
    fn on_removed(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.model.close();
        self.poll = None;
        let key = self.model.target.key.clone();
        cx.defer(move |cx| {
            if let Some(o) = cx.try_global::<Open>()
                && o.0.contains_key(&key)
            {
                cx.default_global::<Open>().0.remove(&key);
            }
        });
    }
}
impl gpui_kit::component::dock::Panel for TranscriptPanel {
    fn tab_name(&self, _: &App) -> Option<SharedString> {
        Some(super::copy::transcript_tab(&self.model.target.title).into())
    }
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(super::copy::transcript_tab(&self.model.target.title))
    }
}
