//! Project agent graph (docs/09 §8.1): the agents of one registered
//! repository, the parent/child links podd recorded between them and their
//! work status, drawn as a graph in one dock panel.
//!
//! Opened from the "에이전트 그래프" action of a sidebar repository row or
//! local folder task row ([`model::ProjectKey`]); one panel follows the
//! project chosen last. Below the map, the project's agent history
//! ([`history`]) lists Pod's own agent terminals, including exited ones, with
//! the discovered Claude Code / Codex sessions of the project's folders
//! (docs/18, read through `sessions.list`). The graph reads the workspace's
//! task and terminal snapshot on every render and is repainted by the same
//! source events as the agent tree ([`Workspace::orch_data_changed`]): no
//! polling, no RPC. The history re-reads the shared `sessions.list` only when
//! the panel opens, on `sessions.changed` and after a reconnect.
//! The data side (membership, edges, layout) is [`model`].

pub mod copy;
pub mod history;
#[cfg(test)]
mod history_tests;
pub(crate) mod history_view;
pub(crate) mod map;
pub mod model;
#[cfg(test)]
mod qa;
#[cfg(test)]
mod tests;
pub(crate) mod view;

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::dock::{Panel, PanelEvent, PanelInfo, PanelState};
use gpui_kit::component::dock::{DockPlacement, PanelId, panel_handle};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use gpui_kit::base::motion::{self, Easing, Transition};

use crate::orch::{mode, tc, tokens};
use crate::qa_marks::QaId;
use crate::workspace::Workspace;
use map::{MapGeom, NodeFrame};
use model::{EdgeKind, ProjectGraph, ProjectKey};
use view::View;

pub const PROJECT_GRAPH_PANEL_NAME: &str = "PodProjectAgentGraph";

use map::PAD;
/// The right dock's share of the dock area when the graph opens it.
const DOCK_W: f32 = 480.;
/// Legend and connection-list line samples.
const LINE: f32 = 2.;

/// Scroll offset along one axis that shows the span `[start, start + len)`
/// (content coordinates) in a viewport of `view` px, a padding away from the
/// edge when there is room. A span longer than the viewport shows its start.
pub(crate) fn reveal_axis(off: f32, start: f32, len: f32, view: f32) -> f32 {
    let pad = PAD.min(((view - len) / 2.).max(0.));
    if start + off < pad || len > view {
        pad - start
    } else if start + len + off > view - pad {
        view - pad - start - len
    } else {
        off
    }
}

/// The width the right dock gets when the graph creates it, from the dock
/// area's measured width (`area` 0: not laid out yet → [`DOCK_W`]): half of
/// it, so the centre keeps room at small window sizes, but at least one whole
/// card, at most [`DOCK_W`], and never wider than the area itself (a dock
/// that overflows its column is clipped by it).
pub(crate) fn dock_width(area: f32) -> f32 {
    if area <= 0. {
        return DOCK_W;
    }
    let one_card = map::CARD_W + 2. * PAD;
    (area / 2.)
        .max(one_card)
        .min(DOCK_W)
        .min(area)
        .max(f32::from(gpui_kit::base::PANEL_MIN_SIZE))
}

/// The panel's box and the part of it actually on screen (the ancestors' clip:
/// a dock wider than its column, a scrolled or clipped layout region).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Viewport {
    pub(crate) area: Bounds<Pixels>,
    pub(crate) visible: Bounds<Pixels>,
}

impl Viewport {
    fn measured(&self) -> bool {
        self.visible.size.width > px(0.) && self.visible.size.height > px(0.)
    }
}

/// The graph of the repository `repo` from the workspace's current snapshot.
#[cfg(test)]
pub fn snapshot(ws: &Workspace, repo: &str) -> ProjectGraph {
    snapshot_for(ws, &ProjectKey::Repo(repo.to_string()))
}

/// The graph of a project (repository or local folder) from the
/// workspace's current snapshot.
pub fn snapshot_for(ws: &Workspace, key: &ProjectKey) -> ProjectGraph {
    let registered = key
        .repo()
        .is_some_and(|repo| ws.repos.iter().any(|r| r.name == repo));
    let label = |t: &crate::vm::TerminalVm| ws.label_of(t);
    model::build_for(key, registered, &ws.tasks, &ws.terminals, &label)
}

pub struct ProjectGraphPanel {
    workspace: WeakEntity<Workspace>,
    /// The project shown: a repository (its `RepoVm.name` / `TaskVm.repo`)
    /// or a local folder (its normalized path).
    pub(crate) project: ProjectKey,
    /// The panel's handle (tracked by the dock's tab group: not a tab stop).
    focus: FocusHandle,
    /// The graph: the tab stop with arrow-key navigation.
    graph_focus: FocusHandle,
    _forward_focus: Option<Subscription>,
    /// Selected node (terminal id): survives status changes and reordering.
    pub(crate) selected: Option<String>,
    /// The one node shown as a detail card (terminal id); the others are circles.
    pub(crate) expanded: Option<String>,
    /// The expanded card's "터미널 열기" button (a tab stop after the graph).
    pub(crate) open_focus: FocusHandle,
    /// The graph and card heights of the last render: keyboard reveal uses
    /// the same geometry the frame was drawn with.
    drawn: Option<(ProjectGraph, Vec<f32>)>,
    /// Last thing the panel could not do (a node podd no longer lists).
    pub(crate) notice: Option<String>,
    /// Zoom and pan of the map (kept across status updates and resizes,
    /// reset when the repository changes).
    pub(crate) view: View,
    /// A drag on empty map space: pointer and pan where it started.
    drag: Option<(Point<Pixels>, Point<Pixels>)>,
    /// The map viewport and the zoom tools, as last laid out (window px).
    pub(crate) map_view: Rc<Cell<Bounds<Pixels>>>,
    toolbar_box: Rc<Cell<Bounds<Pixels>>>,
    /// Pointer targets of the drawn nodes (viewport px): a drag never starts there.
    hits: Vec<Bounds<Pixels>>,
    /// The map's size in map units (the last frame).
    content: Size<Pixels>,
    /// Zoom out, zoom reset, zoom in, fit (tab stops after the graph).
    pub(crate) tool_focus: [FocusHandle; 4],
    /// A drag ends when the graph loses focus or the window deactivates.
    _gesture: Vec<Subscription>,
    /// Measured on every prepaint; the content is laid out in its visible part.
    pub(crate) viewport: Rc<Cell<Viewport>>,
    /// Bring the selected node back into view on the next render (the visible
    /// width, and with it the card width, changed).
    reveal_pending: bool,
    /// The external A2A peer section, while shown ([`crate::project_a2a`]).
    pub(crate) a2a: Option<Entity<crate::project_a2a::A2aSection>>,
    /// The header's A2A toggle (a tab stop before the graph).
    pub(crate) a2a_toggle: FocusHandle,
    /// The agent history is unfolded: `None` follows the default (open only
    /// while the map has no agent, so the live graph keeps its room).
    pub(crate) history_open: Option<bool>,
}

impl ProjectGraphPanel {
    pub fn new(
        workspace: WeakEntity<Workspace>,
        project: ProjectKey,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            workspace,
            project,
            focus: cx.focus_handle(),
            graph_focus: cx.focus_handle().tab_stop(true),
            _forward_focus: None,
            selected: None,
            expanded: None,
            open_focus: cx.focus_handle().tab_stop(true),
            drawn: None,
            notice: None,
            view: View::default(),
            drag: None,
            map_view: Rc::default(),
            toolbar_box: Rc::default(),
            hits: Vec::new(),
            content: Size::default(),
            tool_focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            _gesture: Vec::new(),
            viewport: Rc::default(),
            reveal_pending: false,
            a2a: None,
            a2a_toggle: cx.focus_handle().tab_stop(true),
            history_open: None,
        }
    }

    /// The project's display name (repository, or local folder name).
    fn label(&self, cx: &App) -> String {
        match (&self.project, self.workspace.upgrade()) {
            (ProjectKey::Local(_), Some(ws)) => self.project.label(&ws.read(cx).tasks),
            (ProjectKey::Local(p), None) => p.clone(),
            (ProjectKey::Repo(r), _) => r.clone(),
        }
    }

    /// The map geometry for the current visible width.
    pub(crate) fn geom(&self) -> MapGeom {
        let v = self.viewport.get();
        MapGeom::for_width(v.measured().then(|| f32::from(v.visible.size.width)))
    }

    /// Where node `id` ends up once the current expand / collapse finishes.
    pub(crate) fn target_frame(&self, id: &str) -> Option<NodeFrame> {
        let (g, heights) = self.drawn.as_ref()?;
        let i = g.index_of(id)?;
        let open: Vec<f32> = g
            .nodes
            .iter()
            .map(|n| f32::from(self.expanded.as_deref() == Some(n.id.as_str())))
            .collect();
        map::layout(g, self.geom(), heights, &open).get(i).copied()
    }

    /// Expand node `id` into its card (collapsing the open one), or collapse
    /// it when it is the open one. Selects it and keeps the result in view.
    pub(crate) fn toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        self.selected = Some(id.to_string());
        self.expanded = if self.expanded.as_deref() == Some(id) {
            None
        } else {
            Some(id.to_string())
        };
        self.reveal_node(id);
        // Again once the frame knows the map's new size (a card at the
        // bottom or right edge grows the map past the current pan range).
        self.reveal_pending = true;
        cx.notify();
    }

    /// Collapse the open card; focus returns to the graph (the card's button
    /// may have had it).
    pub(crate) fn collapse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.expanded.take() {
            self.selected = Some(id.clone());
            self.reveal_node(&id);
        }
        self.graph_focus.focus(window, cx);
        cx.notify();
    }

    /// Focusing the panel (its dock tab, the sidebar action) lands in the graph.
    pub fn forward_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._forward_focus = Some(cx.on_focus(&self.focus, window, |p, window, cx| {
            p.graph_focus.focus(window, cx)
        }));
        let blur = cx.on_blur(&self.graph_focus, window, |p, _, cx| p.end_drag(cx));
        let active = cx.observe_window_activation(window, |p, window, cx| {
            if !window.is_window_active() {
                p.end_drag(cx)
            }
        });
        self._gesture = vec![blur, active];
    }

    /// The map viewport's size (0 before the first layout).
    pub(crate) fn view_size(&self) -> Size<Pixels> {
        self.map_view.get().size
    }

    /// Zoom to `zoom` around the viewport's centre.
    pub(crate) fn zoom_to(&mut self, zoom: f32, cx: &mut Context<Self>) {
        let vs = self.view_size();
        let centre = point(vs.width / 2., vs.height / 2.);
        self.view = self.view.zoom_at(zoom, centre).clamped(self.content, vs);
        cx.notify();
    }

    pub(crate) fn zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        self.zoom_to(self.view.zoom * factor, cx);
    }

    /// Every node and curve in the visible viewport.
    pub(crate) fn fit_all(&mut self, cx: &mut Context<Self>) {
        self.view = View::fit(self.content, self.view_size());
        cx.notify();
    }

    /// Mouse down on the map: starts moving it, unless it landed on a node,
    /// a card control or the zoom tools (those keep their own clicks).
    fn start_drag(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let origin = self.map_view.get().origin;
        let local = at - origin;
        if self.hits.iter().any(|b| b.contains(&local)) || self.toolbar_box.get().contains(&at) {
            return;
        }
        self.drag = Some((at, self.view.pan));
        self.graph_focus.focus(window, cx);
        cx.notify();
    }

    /// The pointer moved during a drag; no button held means it was released
    /// where we did not see it (outside the window): the drag ends there.
    fn drag_to(&mut self, at: Point<Pixels>, pressed: Option<MouseButton>, cx: &mut Context<Self>) {
        let Some((start, pan)) = self.drag else {
            return;
        };
        if pressed != Some(MouseButton::Left) {
            self.end_drag(cx);
            return;
        }
        self.view.pan = pan + (at - start);
        self.view = self.view.clamped(self.content, self.view_size());
        cx.notify();
    }

    pub(crate) fn end_drag(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            cx.notify();
        }
    }

    /// Show another project, a repository or a local folder (keeps the panel
    /// and its place in the dock). `true` when the project changed: the saved
    /// layout is then stale and the caller must persist it. Nothing subscribes
    /// to the panel's own `PanelEvent`s: the workspace saves on the dock's
    /// `DockEvent`s only, and a retarget changes no dock structure.
    pub fn set_project(&mut self, project: ProjectKey, cx: &mut Context<Self>) -> bool {
        let changed = self.project != project;
        if changed {
            self.project = project;
            self.selected = None;
            self.expanded = None;
            self.notice = None;
            self.view = View::default();
            self.drag = None;
            self.history_open = None;
            cx.emit(PanelEvent::LayoutChanged);
            self.show_a2a_viewer(cx);
        }
        cx.notify();
        changed
    }

    /// Shows or hides the external A2A peer section of this project.
    pub(crate) fn toggle_a2a(&mut self, cx: &mut Context<Self>) {
        // External peers are configured per registered repository.
        if self.project.is_local() && self.a2a.is_none() {
            return;
        }
        if let Some(s) = self.a2a.take() {
            s.update(cx, |s, cx| s.set_viewer(None, cx));
        } else if let Some(ws) = self.workspace.upgrade() {
            self.a2a = Some(ws.update(cx, |w, cx| w.a2a_section(cx)));
            self.show_a2a_viewer(cx);
        }
        cx.notify();
    }

    fn show_a2a_viewer(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.a2a.clone() {
            let me = cx.entity().downgrade();
            let viewer = self.project.repo().map(|repo| (me, repo.to_string()));
            s.update(cx, |s, cx| s.set_viewer(viewer, cx));
        }
    }

    /// Open (or focus) the node's terminal; a node podd no longer lists only
    /// says so.
    pub(crate) fn activate(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = Some(id.clone());
        let Some(ws) = self.workspace.upgrade() else {
            return;
        };
        if ws.read(cx).terminal(&id).is_none() {
            self.notice = Some(copy::cannot_open(&id));
            cx.notify();
            return;
        }
        self.notice = None;
        cx.defer_in(window, move |_, window, cx| {
            ws.update(cx, |w, cx| w.open_terminal(&id, false, window, cx))
        });
        cx.notify();
    }

    /// Scroll node `id` into view where it ends up: its card when expanded,
    /// else its circle and caption.
    fn reveal_node(&mut self, id: &str) {
        if let Some(f) = self.target_frame(id) {
            let b = if f.t >= 1. {
                f.card
            } else {
                f.circle.union(&f.caption_abs())
            };
            self.reveal(b);
        }
    }

    /// Move the view so `b` (map coordinates) is visible. Not while the
    /// user is dragging the map: their gesture wins.
    fn reveal(&mut self, b: Bounds<Pixels>) {
        if self.drag.is_some() {
            return;
        }
        let vs = self.view_size();
        self.view = self.view.reveal(b, vs).clamped(self.content, vs);
    }

    /// Record the panel's box and its on-screen part (prepaint); a changed
    /// visible size re-renders the panel and keeps the selected node in view.
    fn measure(
        viewport: &Rc<Cell<Viewport>>,
        me: &WeakEntity<Self>,
        area: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let visible = area.intersect(&window.content_mask().bounds);
        let next = Viewport { area, visible };
        let before = viewport.replace(next);
        let shape = |v: Viewport| {
            (
                v.area.size,
                v.visible.size,
                v.visible.origin - v.area.origin,
            )
        };
        if shape(before) != shape(next) {
            let me = me.clone();
            cx.defer(move |cx| {
                let _ = me.update(cx, |p, cx| {
                    p.reveal_pending = true;
                    cx.notify();
                });
            });
        }
    }
}

impl EventEmitter<PanelEvent> for ProjectGraphPanel {}

impl Focusable for ProjectGraphPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for ProjectGraphPanel {
    fn panel_name(&self) -> &'static str {
        PROJECT_GRAPH_PANEL_NAME
    }

    fn dump(&self, _cx: &App) -> PanelState {
        let mut s = PanelState::new(PROJECT_GRAPH_PANEL_NAME);
        s.info = PanelInfo::panel(self.project.state());
        s
    }

    fn on_removed(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = self.a2a.take() {
            s.update(cx, |s, cx| s.set_viewer(None, cx));
        }
        if let Some(ws) = self.workspace.upgrade() {
            cx.defer(move |cx| ws.update(cx, |w, cx| w.orch_panel_removed(cx)));
        }
    }
}

impl gpui_kit::component::dock::Panel for ProjectGraphPanel {
    fn tab_name(&self, cx: &App) -> Option<SharedString> {
        Some(copy::tab_name(&self.label(cx)).into())
    }

    fn title(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().child(copy::tab_name(&self.label(cx)))
    }

    fn inner_padding(&self, _: &App) -> bool {
        false
    }
}

/// How a detail value is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tone {
    Normal,
    Muted,
    Warn,
}

/// One detail row of a card: a label and the value the app has for it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub(crate) label: &'static str,
    pub(crate) value: String,
    pub(crate) tone: Tone,
}

/// What one node shows (circle caption and detail card), gathered before drawing.
struct Card {
    node: model::GraphNode,
    badge: Option<pod_ui::StatusBadge>,
    spoken: String,
    rows: Vec<Row>,
    height: f32,
}

/// The detail rows of node `i`: kind, task, group, parent, children, status
/// provenance, podd's blocked reason (only when it sent one) and diagnostics.
/// Nothing here is invented: a value the records do not hold is left out.
pub(crate) fn rows(g: &ProjectGraph, i: usize, ws: &Workspace) -> Vec<Row> {
    let n = &g.nodes[i];
    let row = |label, value: String, tone| Row { label, value, tone };
    let mut out = vec![
        row(copy::ROW_KIND, n.kind.name().to_string(), Tone::Normal),
        row(
            copy::ROW_TASK,
            n.task_title.clone().unwrap_or_else(|| copy::NO_TASK.into()),
            if n.task_title.is_some() {
                Tone::Normal
            } else {
                Tone::Muted
            },
        ),
    ];
    if let Some(group) = &n.group {
        out.push(row(copy::ROW_GROUP, group.clone(), Tone::Normal));
    }
    out.push(match (&n.note, n.parent, n.via) {
        (Some(note), _, _) => row(copy::ROW_PARENT, copy::note_text(note), Tone::Warn),
        (None, Some(p), Some(via)) => row(
            copy::ROW_PARENT,
            copy::parent_value(&node_title(&g.nodes[p]), via),
            Tone::Normal,
        ),
        _ => row(copy::ROW_PARENT, copy::ROOT.into(), Tone::Muted),
    });
    if !n.children.is_empty() {
        let names: Vec<String> = n
            .children
            .iter()
            .map(|&c| node_title(&g.nodes[c]))
            .collect();
        out.push(row(copy::ROW_CHILDREN, names.join(", "), Tone::Normal));
    }
    let status = ws.terminal(&n.id).and_then(|t| t.status.as_ref());
    if let Some(s) = status {
        out.push(row(
            copy::ROW_EVIDENCE,
            copy::evidence(s.source.as_deref(), s.confidence),
            Tone::Muted,
        ));
        if s.state == crate::vm::AgentState::Blocked
            && let Some(kind) = s.kind.as_deref()
        {
            out.push(row(
                copy::ROW_ACTIVITY,
                copy::blocked_activity(kind),
                Tone::Warn,
            ));
        }
    }
    let mut diag: Vec<&str> = Vec::new();
    if !n.present {
        diag.push(copy::NOT_LISTED);
    }
    if !ws.conn.is_connected() {
        diag.push(copy::DIAG_STALE);
    } else if n.present && !ws.caps.status {
        diag.push(copy::DIAG_NO_STATUS);
    }
    if g.duplicates.contains(&n.id) {
        diag.push(copy::DIAG_DUPLICATE);
    }
    out.push(if diag.is_empty() {
        row(copy::ROW_DIAGNOSIS, copy::DIAG_OK.into(), Tone::Muted)
    } else {
        row(copy::ROW_DIAGNOSIS, diag.join(" · "), Tone::Warn)
    });
    out
}

fn cards(g: &ProjectGraph, ws: &Workspace) -> Vec<Card> {
    let connected = ws.conn.is_connected();
    g.nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let badge = ws.terminal(&n.id).map(|t| {
                let mut b = crate::orch::terminal_badge(t);
                if !connected {
                    b.stale_since = Some(crate::strings::CONNECTION_LOST.into());
                }
                b
            });
            let status = match &badge {
                Some(b) => b.label(),
                None => copy::NOT_LISTED.into(),
            };
            let mut spoken = format!(
                "{} {} · {} · {status}",
                n.kind.accessible_name(),
                node_title(n),
                copy::task_text(n.task_title.as_deref(), n.group.as_deref()),
            );
            match (&n.note, n.parent, n.via) {
                (Some(note), _, _) => spoken = format!("{spoken} · {}", copy::note_text(note)),
                (None, Some(p), Some(via)) => {
                    spoken = format!(
                        "{spoken} · {}",
                        copy::parent_text(&node_title(&g.nodes[p]), via)
                    )
                }
                _ => {}
            }
            if !n.children.is_empty() {
                spoken = format!("{spoken} · {}", copy::children_text(n.children.len()));
            }
            let rows = rows(g, i, ws);
            let height = map::card_height(map::diameter(!n.children.is_empty()), rows.len());
            Card {
                node: n.clone(),
                badge,
                spoken,
                rows,
                height,
            }
        })
        .collect()
}

/// `리더 (t1)`; the id alone when the name is the id.
fn node_title(n: &model::GraphNode) -> String {
    if n.name == n.id {
        n.id.clone()
    } else {
        format!("{} ({})", n.name, n.id)
    }
}

fn edge_color(kind: EdgeKind, t: &pod_ui::Tokens) -> u32 {
    match kind {
        EdgeKind::StartedTask => t.accent_fg,
        EdgeKind::RanTerminal => t.info_fg,
    }
}

/// A legend / list sample of an edge kind: solid for 작업 시작, dashed for pod run.
fn line_sample(kind: EdgeKind, w: f32, t: &pod_ui::Tokens) -> Div {
    let color = tc(edge_color(kind, t));
    match kind {
        EdgeKind::StartedTask => div().flex_shrink_0().w(px(w)).h(px(LINE)).bg(color),
        EdgeKind::RanTerminal => div()
            .flex_shrink_0()
            .w(px(w))
            .h(px(LINE))
            .flex()
            .gap(px(2.))
            .children((0..3).map(move |_| div().flex_1().h_full().bg(color))),
    }
}

/// One curve of one frame, in map coordinates.
struct Link {
    #[cfg_attr(not(test), allow(dead_code))]
    qa: String,
    points: [Point<Pixels>; 4],
    color: Hsla,
    width: f32,
    dashed: bool,
    #[cfg_attr(not(test), allow(dead_code))]
    active: bool,
}

/// The parent → child curves of a frame. Edges of `focus` (the open card,
/// else the selected node) are drawn stronger.
fn links(
    g: &ProjectGraph,
    frames: &[NodeFrame],
    focus: Option<usize>,
    t: &pod_ui::Tokens,
) -> Vec<Link> {
    g.edges
        .iter()
        .map(|e| {
            let active = focus.is_some_and(|f| f == e.from || f == e.to);
            let color = tc(edge_color(e.kind, t));
            Link {
                qa: format!("{}->{}", g.nodes[e.from].id, g.nodes[e.to].id),
                points: map::link(&frames[e.from], &frames[e.to]),
                color: if active { color } else { color.opacity(0.55) },
                width: if active { 2.5 } else { 1.5 },
                dashed: e.kind == EdgeKind::RanTerminal,
                active,
            }
        })
        .collect()
}

/// Paints the curves under the nodes, every frame from the same geometry as
/// the surfaces (`window.paint_path` with cubic Béziers).
fn links_canvas(links: Vec<Link>) -> impl IntoElement {
    canvas(
        move |bounds, _, _| {
            #[cfg(test)]
            for l in &links {
                let [s, _, _, e] = l.points;
                let o = bounds.origin;
                let (s, e) = (o + s, o + e);
                let one = size(px(1.), px(1.));
                let lo = point(s.x.min(e.x), s.y.min(e.y));
                let hi = point(s.x.max(e.x), s.y.max(e.y));
                let qa = &l.qa;
                crate::qa_marks::record(
                    format!("graph-edge:{qa}"),
                    Bounds::new(
                        lo,
                        size((hi.x - lo.x).max(px(1.)), (hi.y - lo.y).max(px(1.))),
                    ),
                );
                crate::qa_marks::record(format!("graph-edge-start:{qa}"), Bounds::new(s, one));
                crate::qa_marks::record(format!("graph-edge-end:{qa}"), Bounds::new(e, one));
                if l.active {
                    crate::qa_marks::record(format!("graph-edge-active:{qa}"), Bounds::new(s, one));
                }
            }
            (bounds, links)
        },
        |_, (bounds, links), window, _| {
            let o = bounds.origin;
            for l in links {
                let mut b = PathBuilder::stroke(px(l.width));
                if l.dashed {
                    b = b.dash_array(&[px(5.), px(4.)]);
                }
                let [s, c1, c2, e] = l.points;
                b.move_to(o + s);
                b.cubic_bezier_to(o + e, o + c1, o + c2);
                if let Ok(path) = b.build() {
                    window.paint_path(path, l.color);
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The open / close motion: the approved sample's 420 ms and its curve.
fn morph_policy() -> Transition {
    Transition::new(std::time::Duration::from_millis(map::MORPH_MS)).easing(Easing::CubicBezier {
        x1: 0.22,
        y1: 1.,
        x2: 0.36,
        y2: 1.,
    })
}

impl ProjectGraphPanel {
    /// One node of one frame, already in viewport coordinates (`f` is the
    /// map frame through the view transform, `z` its zoom): a single surface
    /// whose size and corners follow `f` (circle at 0, card at 1), its icon
    /// and caption moving into the header, the details fading in inside the
    /// growing surface.
    #[allow(clippy::too_many_arguments)]
    fn node(
        &self,
        c: Card,
        f: NodeFrame,
        z: f32,
        text: bool,
        on: bool,
        open: bool,
        me: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = tokens();
        let m = mode();
        let n = &c.node;
        let id = n.id.clone();
        let parent = !n.children.is_empty();
        let s = |v: f32| px(v * z);
        let rel = |b: Bounds<Pixels>| (b.origin - f.surface.origin, b.size);
        let ease = |a: f32, b: f32| a + (b - a) * f.t;
        // Details appear in the second half of the growth (and leave first).
        let detail_alpha = ((f.t - 0.45) / 0.55).clamp(0., 1.);
        let mut shadows = Vec::new();
        if on {
            shadows.push(BoxShadow {
                inset: false,
                color: tc(t.accent_fg),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(2.),
            });
        }
        if f.t > 0. {
            shadows.push(BoxShadow {
                inset: false,
                color: tc(t.overlay_scrim).opacity(0.35 * f.t),
                offset: point(px(0.), s(6.)),
                blur_radius: s(18.),
                spread_radius: px(0.),
            });
        }
        let d = f.d; // viewport px
        let icon_box = s(map::ICON_BOX);

        // Icon: centred in the circle, then at the header's left.
        let icon_x = ease(d / 2. - map::ICON_BOX * z / 2., map::ICON_INSET * z);
        let icon = div()
            .absolute()
            .left(px(icon_x))
            .top(px(d / 2.) - icon_box / 2.)
            .size(icon_box)
            .rounded(s(8.))
            .bg(tc(t.bg_selected).opacity(f.t))
            .flex()
            .items_center()
            .justify_center()
            .child(crate::agent_kind::mark_el(
                &format!("graph-{}", n.id),
                &n.kind,
                (if parent { 20. } else { 18. }) * z,
            ));

        // Caption: name and status, beside / below the circle, then in the header.
        let centred = f.side == map::CaptionSide::Below && f.t < 0.5;
        let caption = text.then(|| {
            let status = match &c.badge {
                Some(b) => {
                    let (glyph, fg) = b.glyph(m);
                    div()
                        .flex()
                        .items_center()
                        .gap(s(4.))
                        .when(centred, |d| d.justify_center())
                        .min_w_0()
                        .text_size(s(12.))
                        .text_color(tc(fg))
                        .child(pod_ui::icon_sized(glyph, 12. * z, fg))
                        .child(div().min_w_0().truncate().child(b.label()))
                }
                None => div()
                    .text_size(s(12.))
                    .truncate()
                    .text_color(tc(t.text_muted))
                    .child(copy::NOT_LISTED_SHORT),
            };
            let (cap_at, cap_size) = (f.caption.origin, f.caption.size);
            div()
                .absolute()
                .left(cap_at.x)
                .top(cap_at.y)
                .w(cap_size.width)
                .h(cap_size.height)
                .flex()
                .flex_col()
                .justify_center()
                .when(centred, |d| d.items_center())
                .min_w_0()
                .text_size(s(13.))
                .line_height(s(17.))
                .child(
                    div()
                        .max_w_full()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(n.name.clone()),
                )
                .child(status)
        });

        // The pointer target that toggles: the header (and the caption outside it).
        let (head_at, head_size) = rel(f.head());
        let head = {
            let id = id.clone();
            let me = me.clone();
            let tip = c.spoken.clone();
            div()
                .id(SharedString::from(format!("graph-node-head-{}", n.id)))
                .qa_id({
                    let id = id.clone();
                    move || format!("graph-node-head:{id}")
                })
                .absolute()
                .left(head_at.x)
                .top(head_at.y)
                .w(head_size.width)
                .h(head_size.height)
                .cursor_pointer()
                .on_click(move |_, window, cx| {
                    let _ = me.update(cx, |p, cx| {
                        p.graph_focus.focus(window, cx);
                        p.toggle(&id, cx);
                    });
                })
                .when(!open && f.t == 0., |d| {
                    d.tooltip(move |w, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(tip.clone())
                            .max_w(px(480.))
                            .build(w, cx)
                    })
                })
        };

        let details = (text && f.t > 0.).then(|| {
            let rows: Vec<AnyElement> = c
                .rows
                .iter()
                .map(|r| {
                    let fg = match r.tone {
                        Tone::Normal => t.text_primary,
                        Tone::Muted => t.text_muted,
                        Tone::Warn => t.warning_fg,
                    };
                    div()
                        .h(s(map::ROW_H))
                        .flex()
                        .items_center()
                        .gap(s(6.))
                        .min_w_0()
                        .child(
                            div()
                                .flex_shrink_0()
                                .w(s(30.))
                                .text_color(tc(t.text_muted))
                                .child(r.label),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(tc(fg))
                                .child(r.value.clone()),
                        )
                        .into_any_element()
                })
                .collect();
            let button = open.then(|| {
                let id = id.clone();
                let label = copy::open_terminal_label(&node_title(n), n.present);
                let fg = if n.present {
                    t.text_primary
                } else {
                    t.text_disabled
                };
                div()
                    .id("graph-open-terminal")
                    .qa_id({
                        let id = id.clone();
                        move || format!("graph-open-terminal:{id}")
                    })
                    .role(Role::Button)
                    .aria_label(label)
                    .track_focus(&self.open_focus)
                    .tab_index(0)
                    .mt(s(8.))
                    .h(s(map::BUTTON_H))
                    .px(s(8.))
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(s(6.))
                    .rounded(px(pod_ui::themes::metrics().radius.control))
                    .border_1()
                    .border_color(tc(t.border_subtle))
                    .bg(tc(t.bg_raised))
                    .text_color(tc(fg))
                    .cursor_pointer()
                    .hover(|s| s.bg(tc(t.bg_hover)))
                    .focus_visible(|s| pod_ui::focus_style(s, m))
                    .child(pod_ui::icon_sized(
                        pod_ui::Icon::SquareTerminal,
                        12. * z,
                        fg,
                    ))
                    .child(copy::OPEN_TERMINAL)
                    // Pointer and keyboard: GPUI turns Enter/Space on the
                    // focused button into one click (on key-up).
                    .on_click(
                        cx.listener(move |p, _, window, cx| p.activate(id.clone(), window, cx)),
                    )
            });
            div()
                .absolute()
                .left_0()
                .top(px(d))
                .w(f.surface.size.width)
                .h((f.surface.size.height - px(d)).max(px(0.)))
                .overflow_hidden()
                .border_t_1()
                .border_color(tc(t.border_subtle).opacity(detail_alpha))
                .opacity(detail_alpha)
                .child(
                    div()
                        .w(f.card.size.width - px(2.))
                        .px(s(9.))
                        .py(s(8.))
                        .flex()
                        .flex_col()
                        .text_size(s(12.))
                        .line_height(s(16.))
                        .children(rows)
                        .children(button),
                )
        });

        let collapse = (text && f.t > 0.).then(|| {
            div()
                .absolute()
                .right(s(9.))
                .top(px(d / 2.) - s(9.))
                .size(s(18.))
                .flex()
                .items_center()
                .justify_center()
                .opacity(detail_alpha)
                .child(pod_ui::icon_sized(
                    pod_ui::Icon::Minus,
                    14. * z,
                    t.text_muted,
                ))
        });

        let spoken = format!("{} · {}", c.spoken, copy::expanded_text(open));
        let qa = n.id.clone();
        div()
            .id(SharedString::from(format!("graph-node-{}", n.id)))
            .qa_id(move || format!("graph-node:{qa}"))
            .role(Role::TreeItem)
            .aria_label(spoken)
            .aria_selected(on)
            .aria_expanded(open)
            .absolute()
            .left(f.surface.origin.x)
            .top(f.surface.origin.y)
            .w(f.surface.size.width)
            .h(f.surface.size.height)
            .rounded(px(f.radius))
            .border_1()
            .border_color(tc(if open || on {
                t.accent_fg
            } else {
                t.border_subtle
            }))
            .bg(tc(if parent && f.t < 1. {
                t.bg_selected
            } else {
                t.bg_raised
            }))
            .shadow(shadows)
            .text_color(tc(t.text_primary))
            .when(!n.present, |d| d.opacity(0.75))
            .children(details)
            .child(icon)
            .children(caption)
            .children(collapse)
            .child(head)
            .into_any_element()
    }

    /// The map's zoom controls: zoom out, the current zoom (click: back to
    /// 100 %), zoom in, fit everything. Each is a tab stop after the graph.
    fn toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = tokens();
        let m = mode();
        let z = self.view.zoom;
        let button = |id: &'static str,
                      focus: &FocusHandle,
                      label: String,
                      icon: Option<pod_ui::Icon>,
                      text: Option<String>,
                      act: fn(&mut Self, &mut Context<Self>)| {
            div()
                .id(id)
                .qa_id(move || id.to_string())
                .role(Role::Button)
                .aria_label(label.clone())
                .track_focus(focus)
                .tab_index(0)
                .h(px(24.))
                .min_w(px(24.))
                .px(px(4.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(pod_ui::themes::metrics().radius.control))
                .text_xs()
                .text_color(tc(t.text_secondary))
                .cursor_pointer()
                .hover(|s| s.bg(tc(t.bg_hover)))
                .focus_visible(|s| pod_ui::focus_style(s, m))
                .children(icon.map(|i| pod_ui::icon_sized(i, 14., t.text_secondary)))
                .children(text)
                .tooltip(move |w, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(label.clone()).build(w, cx)
                })
                .on_click(cx.listener(move |p, _, _, cx| act(p, cx)))
        };
        let [out, reset, inn, fit] = &self.tool_focus;
        let measure = self.toolbar_box.clone();
        div()
            .id("graph-zoom-tools")
            .qa_id(|| "graph-zoom-tools".into())
            .role(Role::Toolbar)
            .aria_label(copy::ZOOM_TOOLS)
            // Over the map: a click on a tool must not reach a node beneath.
            .occlude()
            .absolute()
            .top(px(8.))
            .right(px(8.))
            .p(px(2.))
            .flex()
            .items_center()
            .gap(px(2.))
            .rounded(px(pod_ui::themes::metrics().radius.control))
            .border_1()
            .border_color(tc(t.border_subtle))
            .bg(tc(t.bg_raised))
            .child(
                canvas(move |b, _, _| measure.set(b), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
            .child(button(
                "graph-zoom-out",
                out,
                copy::ZOOM_OUT.into(),
                Some(pod_ui::Icon::Minus),
                None,
                |p, cx| p.zoom_by(1. / view::ZOOM_STEP, cx),
            ))
            .child(button(
                "graph-zoom-reset",
                reset,
                copy::zoom_reset_label(z),
                None,
                Some(view::percent(z)),
                |p, cx| p.zoom_to(1., cx),
            ))
            .child(button(
                "graph-zoom-in",
                inn,
                copy::ZOOM_IN.into(),
                Some(pod_ui::Icon::Plus),
                None,
                |p, cx| p.zoom_by(view::ZOOM_STEP, cx),
            ))
            .child(button(
                "graph-zoom-fit",
                fit,
                copy::ZOOM_FIT.into(),
                Some(pod_ui::Icon::Maximize2),
                Some(copy::ZOOM_FIT_SHORT.into()),
                |p, cx| p.fit_all(cx),
            ))
            .into_any_element()
    }
}

impl Render for ProjectGraphPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens();
        let m = mode();
        let Some(ws) = self.workspace.upgrade() else {
            return div().into_any_element();
        };
        let (g, cards, conn, status_cap) = {
            let w = ws.read(cx);
            let g = snapshot_for(w, &self.project);
            let cards = cards(&g, w);
            (g, cards, w.conn.clone(), w.caps.status)
        };
        // The history reads the discovered sessions the app already keeps
        // (`sessions.list`); a panel restored before anything read them asks once.
        crate::sessions_ui::ensure_loaded(&self.workspace, cx);
        crate::sessions_ui::open_resumed_terminal(&self.workspace, window, cx);
        let history = {
            let sessions = crate::sessions_ui::snapshot(cx);
            let w = ws.read(cx);
            let entries = history::build(
                &self.project,
                &g,
                &w.repos,
                &w.tasks,
                &w.terminals,
                sessions.list.as_ref(),
            );
            let title = |id: &str| w.task(id).map(|k| k.title.clone());
            history_view::section(
                self.project.is_local(),
                self.history_open.unwrap_or(g.nodes.is_empty()),
                cx.entity().downgrade(),
                entries,
                &sessions,
                &self.workspace,
                &title,
                crate::orch::now_ms(),
            )
        };
        let selected = self.selected.as_deref().and_then(|id| g.index_of(id));
        // A node that left the graph cannot stay open.
        if self
            .expanded
            .as_deref()
            .is_some_and(|id| g.index_of(id).is_none())
        {
            self.expanded = None;
        }
        let expanded_id = self.expanded.clone();
        let expanded = expanded_id.as_deref();
        let me = cx.entity().downgrade();
        let geom = self.geom();

        // Header: what the graph shows, counts, the two relations.
        let legend = |kind: EdgeKind| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(line_sample(kind, 16., &t))
                .child(copy::edge_kind(kind))
        };
        let header = div()
            .px_3()
            .py_2()
            .flex()
            .flex_col()
            .gap_1()
            .border_b_1()
            .border_color(tc(t.border_subtle))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(pod_ui::icon_sized(
                        if self.project.is_local() {
                            pod_ui::Icon::FolderOpen
                        } else {
                            pod_ui::Icon::FolderGit2
                        },
                        14.,
                        t.text_muted,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(g.repo.clone()),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(tc(t.text_muted))
                            .child(copy::summary(g.tasks, g.nodes.len(), g.edges.len())),
                    )
                    .when(!self.project.is_local(), |d| {
                        d.child(crate::project_a2a::toggle(
                            self.a2a.is_some(),
                            &self.a2a_toggle,
                            me.clone(),
                        ))
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(tc(t.text_muted))
                    .child(copy::HINT),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .text_xs()
                    .text_color(tc(t.text_secondary))
                    .child(legend(EdgeKind::StartedTask))
                    .child(legend(EdgeKind::RanTerminal)),
            );

        // Banners: daemon state first (stale data), then data problems.
        let banner = |id: &'static str, icon: pod_ui::Icon, text: String, fg: u32, bg: u32| {
            div()
                .id(id)
                .qa_id(move || id.to_string())
                .role(Role::Status)
                .aria_label(text.clone())
                .mx_3()
                .mt_2()
                .px_2()
                .py_1()
                .rounded_sm()
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .bg(tc(bg))
                .text_color(tc(fg))
                .child(pod_ui::icon_sized(icon, 14., fg))
                .child(div().flex_1().min_w_0().child(text))
        };
        let mut banners: Vec<AnyElement> = Vec::new();
        match &conn {
            crate::vm::ConnState::Connected { .. } => {}
            crate::vm::ConnState::Connecting => banners.push(
                banner(
                    "graph-connecting",
                    pod_ui::Icon::LoaderCircle,
                    copy::CONNECTING.into(),
                    t.info_fg,
                    t.info_bg,
                )
                .into_any_element(),
            ),
            crate::vm::ConnState::Reconnecting { .. } => banners.push(
                banner(
                    "graph-disconnected",
                    pod_ui::Icon::WifiOff,
                    copy::DISCONNECTED.into(),
                    t.warning_fg,
                    t.warning_bg,
                )
                .into_any_element(),
            ),
        }
        if conn.is_connected() && !status_cap && !g.nodes.is_empty() {
            banners.push(
                banner(
                    "graph-no-status",
                    pod_ui::Icon::CircleHelp,
                    copy::NO_STATUS.into(),
                    t.text_secondary,
                    t.bg_raised,
                )
                .into_any_element(),
            );
        }
        if !g.duplicates.is_empty() {
            banners.push(
                banner(
                    "graph-duplicates",
                    pod_ui::Icon::TriangleAlert,
                    copy::duplicates(&g.duplicates),
                    t.warning_fg,
                    t.warning_bg,
                )
                .into_any_element(),
            );
        }
        if let Some(n) = &self.notice {
            banners.push(
                banner(
                    "graph-notice",
                    pod_ui::Icon::Info,
                    n.clone(),
                    t.text_secondary,
                    t.bg_raised,
                )
                .into_any_element(),
            );
        }

        let body: AnyElement = if g.nodes.is_empty() {
            self.hits.clear();
            let (title, text) = if g.known {
                (copy::EMPTY_TITLE, copy::EMPTY_BODY)
            } else {
                (copy::UNKNOWN_TITLE, copy::UNKNOWN_BODY)
            };
            let id = if g.known {
                "graph-empty"
            } else {
                "graph-unknown"
            };
            div()
                .p_3()
                .qa_id(move || id.to_string())
                .child(pod_ui::Frame::new(id, pod_ui::FrameKind::Empty, title, text).render(m, []))
                .into_any_element()
        } else {
            // One openness per node, sampled every frame: 0 circle, 1 card.
            // `motion::transition` requests the next frame while it runs and
            // settles at once when the app's reduced-motion setting is on.
            let open: Vec<f32> = g
                .nodes
                .iter()
                .map(|n| {
                    let target = f32::from(expanded == Some(n.id.as_str()));
                    motion::transition(
                        ("project-graph-open", SharedString::from(n.id.clone())),
                        target,
                        morph_policy(),
                        window,
                        cx,
                    )
                })
                .collect();
            let heights: Vec<f32> = cards.iter().map(|c| c.height).collect();
            let frames = map::layout(&g, geom, &heights, &open);
            let targets: Vec<f32> = g
                .nodes
                .iter()
                .map(|n| f32::from(expanded == Some(n.id.as_str())))
                .collect();
            let settled = map::layout(&g, geom, &heights, &targets);
            let extent = {
                let (a, b) = (map::extent(&frames), map::extent(&settled));
                size(a.width.max(b.width), a.height.max(b.height))
            };
            self.content = extent;
            self.drawn = Some((g.clone(), heights));
            // A resize or a growing map must not leave the view off the map
            // (but never fight a drag in progress).
            let vs = self.view_size();
            if self.drag.is_none() {
                self.view = self.view.clamped(extent, vs);
            }
            if std::mem::take(&mut self.reveal_pending)
                && let Some(i) = selected
            {
                let id = g.nodes[i].id.clone();
                self.reveal_node(&id);
            }
            // Everything below is drawn through the same view transform.
            let v = self.view;
            let text = v.shows_text();
            let shown: Vec<NodeFrame> = frames.iter().map(|f| f.scaled(v)).collect();
            self.hits = shown.iter().map(|f| f.surface.union(&f.head())).collect();
            let open_at = expanded.and_then(|id| g.index_of(id));
            let curves = links(&g, &shown, open_at.or(selected), &t);
            // The open card is drawn last (on top while neighbours move).
            let mut order: Vec<usize> = (0..cards.len()).collect();
            order.sort_by_key(|&i| (Some(i) == open_at, frames[i].t > 0.));
            let mut cards: Vec<Option<Card>> = cards.into_iter().map(Some).collect();
            let nodes: Vec<AnyElement> = order
                .into_iter()
                .filter_map(|i| {
                    let c = cards[i].take()?;
                    Some(self.node(
                        c,
                        shown[i],
                        v.zoom,
                        text,
                        selected == Some(i),
                        open_at == Some(i),
                        &me,
                        cx,
                    ))
                })
                .collect();
            let keys = g.clone();
            let measure = self.map_view.clone();
            let dragging = self.drag.is_some();
            let drag_me = me.clone();
            div()
                .id("project-graph")
                .qa_id(|| "project-graph".into())
                .track_focus(&self.graph_focus)
                .tab_index(0)
                .role(Role::Tree)
                .aria_label(copy::graph_label(&g.repo, g.nodes.len(), g.edges.len()))
                .focus_visible(|s| pod_ui::focus_style(s, m))
                .relative()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .when(dragging, |d| d.cursor_grabbing())
                .on_key_down(cx.listener(move |p, e: &KeyDownEvent, window, cx| {
                    let key = e.keystroke.key.as_str();
                    // Escape folds the open card from the graph or from
                    // the card's own button; otherwise it is not ours.
                    if key == "escape" {
                        if p.expanded.is_some() {
                            p.collapse(window, cx);
                            cx.stop_propagation();
                        }
                        return;
                    }
                    // Keys on the card's button and the zoom tools are theirs.
                    if !p.graph_focus.is_focused(window) {
                        return;
                    }
                    let plain = !e.keystroke.modifiers.control
                        && !e.keystroke.modifiers.alt
                        && !e.keystroke.modifiers.platform;
                    match key {
                        "+" | "=" if plain => {
                            p.zoom_by(view::ZOOM_STEP, cx);
                            cx.stop_propagation();
                            return;
                        }
                        "-" if plain => {
                            p.zoom_by(1. / view::ZOOM_STEP, cx);
                            cx.stop_propagation();
                            return;
                        }
                        "0" if plain => {
                            p.zoom_to(1., cx);
                            cx.stop_propagation();
                            return;
                        }
                        _ => {}
                    }
                    let at = p.selected.as_deref().and_then(|id| keys.index_of(id));
                    if matches!(key, "enter" | "space") {
                        if let Some(i) = at {
                            p.toggle(&keys.nodes[i].id.clone(), cx);
                            cx.stop_propagation();
                        }
                        return;
                    }
                    if let Some(next) = model::graph_key(&keys, at, key) {
                        let id = keys.nodes[next].id.clone();
                        p.selected = Some(id.clone());
                        p.reveal_node(&id);
                        cx.notify();
                        cx.stop_propagation();
                    }
                }))
                // Wheel: scroll the map; Ctrl+wheel: zoom at the pointer.
                .on_scroll(cx.listener(|p, e: &ScrollEvent, _, cx| {
                    let origin = p.map_view.get().origin;
                    let mut d = e.delta.pixel_delta(px(20.));
                    if e.modifiers.control {
                        p.view = p.view.wheel_zoom(f32::from(d.y), e.position - origin);
                    } else {
                        if e.modifiers.shift && d.x == px(0.) {
                            d = point(d.y, d.x);
                        }
                        p.view.pan += d;
                    }
                    p.view = p.view.clamped(p.content, p.view_size());
                    cx.notify();
                    cx.stop_propagation();
                }))
                // Drag on empty map space moves the map (nodes and curves together).
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|p, e: &MouseDownEvent, window, cx| {
                        p.start_drag(e.position, window, cx);
                    }),
                )
                .child(
                    canvas(
                        move |b, _, _| measure.set(b),
                        move |_, _, window, _| {
                            if !dragging {
                                return;
                            }
                            // Window-wide while dragging: the gesture follows
                            // the pointer off the map and always ends.
                            let me = drag_me.clone();
                            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                                if phase == DispatchPhase::Bubble {
                                    let _ = me.update(cx, |p, cx| {
                                        p.drag_to(e.position, e.pressed_button, cx)
                                    });
                                }
                            });
                            let me = drag_me.clone();
                            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                                if phase == DispatchPhase::Bubble {
                                    let _ = me.update(cx, |p, cx| p.end_drag(cx));
                                }
                            });
                        },
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .child(links_canvas(curves))
                .children(nodes)
                .child(self.toolbar(cx))
                .into_any_element()
        };

        // The relations as text (screen readers, and when the canvas is scrolled away).
        let connections: AnyElement = {
            let items: Vec<AnyElement> = g
                .edges
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    let text = copy::edge_text(
                        &node_title(&g.nodes[e.from]),
                        &node_title(&g.nodes[e.to]),
                        e.kind,
                    );
                    let qa = format!("graph-link:{}->{}", g.nodes[e.from].id, g.nodes[e.to].id);
                    div()
                        .id(("graph-link", i))
                        .qa_id(move || qa)
                        .role(Role::ListItem)
                        .aria_label(text.clone())
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(line_sample(e.kind, 12., &t))
                        .child(div().flex_1().min_w_0().truncate().child(text))
                        .into_any_element()
                })
                .collect();
            div()
                .id("graph-connections")
                .role(Role::List)
                .aria_label(copy::CONNECTIONS)
                .flex_shrink_0()
                .max_h(px(140.))
                .overflow_y_scroll()
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .gap_1()
                .border_t_1()
                .border_color(tc(t.border_subtle))
                .text_xs()
                .text_color(tc(t.text_secondary))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tc(t.text_muted))
                        .child(copy::CONNECTIONS),
                )
                .when(items.is_empty(), |d| d.child(copy::NO_CONNECTIONS))
                .children(items)
                .into_any_element()
        };

        // The content takes only the part of the panel that is on screen: a
        // dock wider than its column (dense layout, small window) is clipped by
        // the column, and the graph must not scroll nodes into the clipped part.
        let vp = self.viewport.get();
        let content = div()
            .id("project-graph-content")
            .qa_id(|| "project-graph-content".into())
            .absolute()
            .map(|d| {
                if vp.measured() {
                    let at = vp.visible.origin - vp.area.origin;
                    d.left(at.x)
                        .top(at.y)
                        .w(vp.visible.size.width)
                        .h(vp.visible.size.height)
                } else {
                    d.top_0().left_0().size_full()
                }
            })
            .flex()
            .flex_col()
            .text_color(tc(t.text_primary))
            .child(header)
            .children(banners)
            .child(body)
            .when(!g.nodes.is_empty(), |d| d.child(connections))
            .child(history)
            .when_some(self.a2a.clone(), |d, s| d.child(s));
        let (viewport, measure_me) = (self.viewport.clone(), me.clone());
        div()
            .id("project-graph-panel")
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(tc(t.bg_surface))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        Self::measure(&viewport, &measure_me, bounds, window, cx)
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(content)
            .into_any_element()
    }
}

impl Workspace {
    /// Show the agent graph of `repo`: focus the open panel (now showing
    /// `repo`), else open it in the right dock.
    pub fn open_project_graph(&mut self, repo: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_project(ProjectKey::Repo(repo.to_string()), window, cx)
    }

    /// Show the agent graph and history of a project (a repository or a
    /// local folder): focus the open panel (now showing it), else open it
    /// in the right dock. Re-reads the discovered sessions for the history.
    pub fn open_project(
        &mut self,
        project: ProjectKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::sessions_ui::reload(self, cx);
        if let Some(p) = self.orch.graph_panel.as_ref().and_then(|w| w.upgrade()) {
            if p.update(cx, |p, cx| p.set_project(project, cx)) {
                self.schedule_save(cx);
            }
            let pid = PanelId::from(p.entity_id());
            self.dock
                .update(cx, |a, cx| a.select_panel(pid, window, cx));
            p.read(cx).focus_handle(cx).focus(window, cx);
            cx.notify();
            return;
        }
        let ws = cx.entity().downgrade();
        let panel = cx.new(|cx| ProjectGraphPanel::new(ws, project, cx));
        panel.update(cx, |p, cx| p.forward_focus(window, cx));
        self.orch.graph_panel = Some(panel.downgrade());
        let focus = panel.read(cx).focus_handle(cx);
        // Seeds a new right dock only; an existing one keeps the user's width.
        let width = dock_width(f32::from(self.dock.read(cx).bounds().size.width));
        self.dock.update(cx, |a, cx| {
            a.add_panel_view(
                panel_handle(panel),
                DockPlacement::Right,
                Some(px(width)),
                window,
                cx,
            )
        });
        focus.focus(window, cx);
        cx.notify();
    }

    /// Show a project's agent history: its graph panel (as [`Self::open_project`])
    /// with the history unfolded. The map, its relations and its zoom stay.
    pub fn open_project_history(
        &mut self,
        project: ProjectKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_project(project, window, cx);
        if let Some(p) = self.orch.graph_panel.as_ref().and_then(|w| w.upgrade()) {
            p.update(cx, |p, cx| {
                p.history_open = Some(true);
                cx.notify();
            });
        }
    }

    /// The project an open graph shows (the agent tree's context).
    pub(crate) fn open_graph_project(&self, cx: &App) -> Option<ProjectKey> {
        self.orch
            .graph_panel
            .as_ref()
            .and_then(|w| w.upgrade())
            .map(|p| p.read(cx).project.clone())
    }

    /// A repository row was selected in the sidebar: an open graph follows it
    /// (without taking focus). Must not touch the sidebar (it may be updating).
    pub(crate) fn follow_project_selection(&mut self, repo: &str, cx: &mut Context<Self>) {
        self.follow_project(ProjectKey::Repo(repo.to_string()), cx)
    }

    /// [`Self::follow_project_selection`] for any project (a local folder row too).
    pub(crate) fn follow_project(&mut self, project: ProjectKey, cx: &mut Context<Self>) {
        if let Some(p) = self.orch.graph_panel.as_ref().and_then(|w| w.upgrade())
            && p.update(cx, |p, cx| p.set_project(project, cx))
        {
            self.schedule_save(cx);
        }
    }

    /// Is the project graph panel open (its history follows `sessions.changed`)?
    pub(crate) fn project_graph_open(&self) -> bool {
        self.orch
            .graph_panel
            .as_ref()
            .is_some_and(|w| w.upgrade().is_some())
    }

    /// The open graph panel.
    #[cfg(test)]
    pub(crate) fn project_graph_panel(&self) -> Option<Entity<ProjectGraphPanel>> {
        self.orch.graph_panel.as_ref().and_then(|w| w.upgrade())
    }
}
