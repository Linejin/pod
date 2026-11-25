//! Geometry of the relationship map: parents on the left, children to their
//! right, each agent a circle that morphs in place into its detail card.
//!
//! Everything here is pure arithmetic over [`ProjectGraph`] positions
//! (`depth` → column, `col` → lane) and one openness value per node
//! (0 = circle, 1 = card, in between while it animates). The panel samples the
//! openness with `motion::transition` every frame and draws what [`layout`]
//! returns, so the cards, the neighbours they push aside and the curves that
//! join them always come from the same frame.

use gpui_kit::{Bounds, Pixels, Point, Size, point, px, size};

use super::model::ProjectGraph;

/// Padding around the map.
pub(crate) const PAD: f32 = 16.;
/// Circle of a node with children (the design's larger "lead") and of a leaf.
pub(crate) const D_PARENT: f32 = 56.;
pub(crate) const D_LEAF: f32 = 44.;
/// Vertical distance between lanes (a parent's caption sits below its circle).
pub(crate) const LANE: f32 = 96.;
/// Horizontal distance between columns: at most, and at least (narrow maps).
pub(crate) const STEP: f32 = 184.;
pub(crate) const STEP_TIGHT: f32 = 136.;
/// Caption beside a leaf circle / below a parent circle.
pub(crate) const CAPTION_W: f32 = 120.;
pub(crate) const CAPTION_H: f32 = 36.;
const CAPTION_GAP: f32 = 9.;
/// The detail card: widest, narrowest, corner radius.
pub(crate) const CARD_W: f32 = 236.;
pub(crate) const CARD_MIN_W: f32 = 180.;
pub(crate) const CARD_RADIUS: f32 = 10.;
/// One detail row, the gaps around the rows, the action button.
pub(crate) const ROW_H: f32 = 18.;
const ROWS_PAD: f32 = 8.;
pub(crate) const BUTTON_H: f32 = 26.;
const BUTTON_PAD: f32 = 10.;
/// Room a card keeps from the next column and the next lane.
const CARD_GAP: f32 = 24.;
/// The icon box inside the circle / the card header.
pub(crate) const ICON_BOX: f32 = 30.;
pub(crate) const ICON_INSET: f32 = 8.;

/// Duration of one expand / collapse (the approved sample's 420 ms).
pub(crate) const MORPH_MS: u64 = 420;

/// Horizontal geometry for the visible width of the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MapGeom {
    pub(crate) step: f32,
    pub(crate) card_w: f32,
}

impl MapGeom {
    /// For a map whose visible width is `visible` (`None`: not measured yet).
    /// Columns close up until a first-layer child's card fits beside its
    /// root in the visible width, but no closer than [`STEP_TIGHT`].
    pub(crate) fn for_width(visible: Option<f32>) -> Self {
        match visible {
            Some(w) if w > 0. => {
                let card_w = (w - 2. * PAD).clamp(CARD_MIN_W, CARD_W);
                // A leaf card's left edge is its circle's: PAD + D_PARENT/2 + step - D_LEAF/2.
                let fit = w - PAD * 2. - (D_PARENT - D_LEAF) / 2. - card_w;
                Self {
                    step: fit.clamp(STEP_TIGHT, STEP),
                    card_w,
                }
            }
            _ => Self {
                step: STEP,
                card_w: CARD_W,
            },
        }
    }
}

/// The circle diameter of a node (`parent`: it has children).
pub(crate) fn diameter(parent: bool) -> f32 {
    if parent { D_PARENT } else { D_LEAF }
}

/// Height of a card with `rows` detail rows under a header as tall as the
/// node's circle.
pub(crate) fn card_height(d: f32, rows: usize) -> f32 {
    d + ROWS_PAD * 2. + rows as f32 * ROW_H + BUTTON_H + BUTTON_PAD
}

/// Where the caption sits while the node is a circle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CaptionSide {
    /// A leaf: right of the circle.
    Right,
    /// A parent: below the circle (its right side is where its curves leave).
    Below,
}

/// One node of one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NodeFrame {
    /// 0 = circle, 1 = card.
    pub(crate) t: f32,
    pub(crate) d: f32,
    /// The circle (moved by the neighbours' cards) and the card it becomes.
    pub(crate) circle: Bounds<Pixels>,
    pub(crate) card: Bounds<Pixels>,
    /// The drawn surface and its corner radius.
    pub(crate) surface: Bounds<Pixels>,
    pub(crate) radius: f32,
    /// The caption, relative to the surface origin.
    pub(crate) caption: Bounds<Pixels>,
    pub(crate) side: CaptionSide,
}

impl NodeFrame {
    /// Where curves meet this node: the middle of its header row, which stays
    /// where the circle's centre was while the surface grows.
    pub(crate) fn anchor_y(&self) -> Pixels {
        self.surface.origin.y + px(self.d / 2.)
    }

    /// The frame through a zoom / pan (sizes, radius and caption scale too).
    pub(crate) fn scaled(&self, v: super::view::View) -> Self {
        let z = v.zoom;
        let rel = |b: Bounds<Pixels>| Bounds::new(b.origin * z, super::view::scale(b.size, z));
        Self {
            t: self.t,
            d: self.d * z,
            circle: v.bounds(self.circle),
            card: v.bounds(self.card),
            surface: v.bounds(self.surface),
            radius: self.radius * z,
            caption: rel(self.caption),
            side: self.side,
        }
    }

    /// The caption in map coordinates.
    pub(crate) fn caption_abs(&self) -> Bounds<Pixels> {
        Bounds::new(self.surface.origin + self.caption.origin, self.caption.size)
    }

    /// The pointer target that toggles the node: the header row, plus the
    /// caption while it is outside the surface.
    pub(crate) fn head(&self) -> Bounds<Pixels> {
        let header = Bounds::new(
            self.surface.origin,
            size(self.surface.size.width, px(self.d)),
        );
        if self.t >= 0.5 {
            header
        } else {
            header.union(&self.caption_abs())
        }
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_bounds(a: Bounds<Pixels>, b: Bounds<Pixels>, t: f32) -> Bounds<Pixels> {
    let f = |x: Pixels, y: Pixels| px(lerp(f32::from(x), f32::from(y), t));
    Bounds::new(
        point(f(a.origin.x, b.origin.x), f(a.origin.y, b.origin.y)),
        size(
            f(a.size.width, b.size.width),
            f(a.size.height, b.size.height),
        ),
    )
}

/// The surface between the circle and the card: one rectangle whose size and
/// corner radius change together (never a swap of two elements).
pub(crate) fn morph(circle: Bounds<Pixels>, card: Bounds<Pixels>, t: f32) -> (Bounds<Pixels>, f32) {
    let t = t.clamp(0., 1.);
    let d = f32::from(circle.size.width);
    (lerp_bounds(circle, card, t), lerp(d / 2., CARD_RADIUS, t))
}

/// Whole-pixel edges, as GPUI lays the element out: the curves then meet
/// exactly the edges that are drawn.
fn snap(b: Bounds<Pixels>) -> Bounds<Pixels> {
    let (l, t) = (f32::from(b.left()).round(), f32::from(b.top()).round());
    let (r, btm) = (f32::from(b.right()).round(), f32::from(b.bottom()).round());
    Bounds::new(point(px(l), px(t)), size(px(r - l), px(btm - t)))
}

/// The caption box relative to the surface: beside/below the circle at 0,
/// in the card header after the icon at 1.
fn caption(d: f32, side: CaptionSide, card_w: f32, t: f32) -> Bounds<Pixels> {
    let (x0, y0) = match side {
        CaptionSide::Right => (d + CAPTION_GAP, d / 2. - CAPTION_H / 2.),
        CaptionSide::Below => (d / 2. - CAPTION_W / 2., d + 4.),
    };
    let x1 = ICON_INSET * 2. + ICON_BOX;
    let w1 = (card_w - x1 - 30.).max(40.);
    Bounds::new(
        point(
            px(lerp(x0, x1, t)),
            px(lerp(y0, d / 2. - CAPTION_H / 2., t)),
        ),
        size(px(lerp(CAPTION_W, w1, t)), px(CAPTION_H)),
    )
}

/// How far a node's card pushes the columns right of it and the lanes below
/// it, at full openness.
fn push(d: f32, card_w: f32, card_h: f32, step: f32) -> (f32, f32) {
    let x = (d / 2. + (card_w - d) + CARD_GAP + D_PARENT / 2. - step).max(0.);
    let y = (d / 2. + (card_h - d) + CARD_GAP + D_PARENT / 2. - LANE).max(0.);
    (x, y)
}

/// One frame of the map. `heights[i]` is node `i`'s card height and `open[i]`
/// its openness. Columns right of an opening card and lanes below it move
/// away by that card's push times its openness, so nothing hides under a card
/// and every value is continuous in `open`.
pub(crate) fn layout(
    g: &ProjectGraph,
    geom: MapGeom,
    heights: &[f32],
    open: &[f32],
) -> Vec<NodeFrame> {
    let t_of = |i: usize| open.get(i).copied().unwrap_or(0.).clamp(0., 1.);
    let pushes: Vec<(f32, f32)> = g
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let d = diameter(!n.children.is_empty());
            let h = heights.get(i).copied().unwrap_or(d);
            push(d, geom.card_w, h, geom.step)
        })
        .collect();
    g.nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let parent = !n.children.is_empty();
            let d = diameter(parent);
            let mut sx = 0.;
            let mut sy = 0.;
            for (j, m) in g.nodes.iter().enumerate() {
                let tj = t_of(j);
                if j == i || tj == 0. {
                    continue;
                }
                if n.depth > m.depth {
                    sx += pushes[j].0 * tj;
                }
                if n.col > m.col {
                    sy += pushes[j].1 * tj;
                }
            }
            let cx = PAD + D_PARENT / 2. + n.depth as f32 * geom.step + sx;
            let cy = PAD + LANE / 2. + n.col * LANE + sy;
            let circle = Bounds::new(point(px(cx - d / 2.), px(cy - d / 2.)), size(px(d), px(d)));
            let h = heights.get(i).copied().unwrap_or(d).max(d);
            let card = Bounds::new(circle.origin, size(px(geom.card_w), px(h)));
            let t = t_of(i);
            let (surface, radius) = morph(circle, card, t);
            let surface = snap(surface);
            let side = if parent {
                CaptionSide::Below
            } else {
                CaptionSide::Right
            };
            NodeFrame {
                t,
                d,
                circle,
                card,
                surface,
                radius,
                caption: caption(d, side, geom.card_w, t),
                side,
            }
        })
        .collect()
}

/// The map's content size for a frame (everything drawn, plus the padding).
pub(crate) fn extent(frames: &[NodeFrame]) -> Size<Pixels> {
    let mut w = 0f32;
    let mut h = 0f32;
    for f in frames {
        let cap = f.caption_abs();
        w = w
            .max(f32::from(f.surface.right()))
            .max(f32::from(cap.right()));
        h = h
            .max(f32::from(f.surface.bottom()))
            .max(f32::from(cap.bottom()));
    }
    size(px(w + PAD), px(h + PAD))
}

/// A parent → child curve: from the middle of the parent's right edge to the
/// middle of the child's left edge (header row), horizontal at both ends.
/// Returns start, the two control points, end.
pub(crate) fn link(from: &NodeFrame, to: &NodeFrame) -> [Point<Pixels>; 4] {
    let start = point(from.surface.right(), from.anchor_y());
    let end = point(to.surface.left(), to.anchor_y());
    let bend = start.x + (end.x - start.x) * 0.52;
    [start, point(bend, start.y), point(bend, end.y), end]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_graph::model::GraphNode;

    fn node(
        id: &str,
        depth: usize,
        col: f32,
        parent: Option<usize>,
        children: Vec<usize>,
    ) -> GraphNode {
        GraphNode {
            id: id.into(),
            kind: crate::agent_kind::AgentKind::Claude,
            name: id.into(),
            task: None,
            task_title: None,
            group: None,
            present: true,
            parent,
            via: parent.map(|_| super::super::model::EdgeKind::StartedTask),
            note: None,
            children,
            depth,
            col,
        }
    }

    /// lead → (a, b, c), the approved sample's shape.
    fn fan() -> ProjectGraph {
        ProjectGraph {
            nodes: vec![
                node("lead", 0, 1., None, vec![1, 2, 3]),
                node("a", 1, 0., Some(0), vec![]),
                node("b", 1, 1., Some(0), vec![]),
                node("c", 1, 2., Some(0), vec![]),
            ],
            cols: 3,
            rows: 2,
            ..Default::default()
        }
    }

    fn f(b: Pixels) -> f32 {
        f32::from(b)
    }

    #[test]
    fn parents_sit_left_of_their_children_as_circles() {
        let g = fan();
        let geom = MapGeom::for_width(Some(700.));
        let fr = layout(&g, geom, &[200.; 4], &[0.; 4]);
        assert_eq!(f(fr[0].surface.size.width), D_PARENT);
        assert_eq!(f(fr[1].surface.size.width), D_LEAF);
        assert_eq!(fr[0].radius, D_PARENT / 2., "a circle");
        for c in 1..4 {
            assert!(
                fr[c].surface.left() > fr[0].surface.right(),
                "child right of parent"
            );
        }
        assert_eq!(
            fr[0].anchor_y(),
            fr[2].anchor_y(),
            "parent centred on its middle child"
        );
        assert_eq!(
            (fr[0].side, fr[1].side),
            (CaptionSide::Below, CaptionSide::Right)
        );
    }

    #[test]
    fn the_surface_morphs_continuously_from_its_own_place() {
        let circle = Bounds::new(point(px(100.), px(40.)), size(px(44.), px(44.)));
        let card = Bounds::new(circle.origin, size(px(236.), px(190.)));
        let mut last = (circle, 22.);
        for step in 1..=10 {
            let t = step as f32 / 10.;
            let (b, r) = morph(circle, card, t);
            assert_eq!(
                b.origin, circle.origin,
                "grows from the circle's own corner"
            );
            assert!(b.size.width > last.0.size.width && b.size.height > last.0.size.height);
            assert!(r < last.1, "corners straighten as it grows");
            // No jump bigger than a tenth of the travel.
            assert!(f(b.size.width - last.0.size.width) <= (236. - 44.) / 10. + 0.01);
            last = (b, r);
        }
        assert_eq!(last, (card, CARD_RADIUS));
        assert_eq!(morph(circle, card, 0.), (circle, 22.));
    }

    #[test]
    fn an_open_card_pushes_later_columns_and_lower_lanes_continuously() {
        let g = fan();
        let geom = MapGeom::for_width(Some(320.));
        assert_eq!(geom.step, STEP_TIGHT);
        let heights = [card_height(D_PARENT, 6), 190., 190., 190.];
        let closed = layout(&g, geom, &heights, &[0.; 4]);
        let half = layout(&g, geom, &heights, &[0.5, 0., 0., 0.]);
        let open = layout(&g, geom, &heights, &[1., 0., 0., 0.]);
        // The lead's card clears its children's column.
        assert!(open[1].surface.left() >= open[0].surface.right() + px(CARD_GAP - 0.5));
        let mid = f(half[1].surface.left());
        assert!(mid > f(closed[1].surface.left()) && mid < f(open[1].surface.left()));
        // The curve still leaves from the card's right edge and reaches the child.
        let [s, _, _, e] = link(&open[0], &open[1]);
        assert_eq!(s.x, open[0].surface.right());
        assert_eq!(e.x, open[1].surface.left());
        assert_eq!(e.y, open[1].anchor_y());
        // A worker's card pushes the lanes below it, not the one above.
        let worker = layout(&g, geom, &heights, &[0., 0., 1., 0.]);
        assert_eq!(worker[1].surface.origin, closed[1].surface.origin);
        assert!(worker[3].circle.top() >= worker[2].card.bottom() + px(CARD_GAP - 0.5));
    }

    #[test]
    fn narrow_maps_get_a_card_that_fits() {
        assert_eq!(MapGeom::for_width(None).card_w, CARD_W);
        assert_eq!(MapGeom::for_width(Some(246.)).card_w, 214.);
        assert_eq!(MapGeom::for_width(Some(120.)).card_w, CARD_MIN_W);
        assert_eq!(MapGeom::for_width(Some(800.)).step, STEP);
        // A ~415 px dock: columns close up so a child's card stays on screen.
        let dock = MapGeom::for_width(Some(415.));
        assert_eq!(dock.step, 415. - 32. - 6. - CARD_W);
        assert!(PAD + D_PARENT / 2. + dock.step - D_LEAF / 2. + dock.card_w + PAD <= 415.);
    }
}
