//! Zoom and pan of the relationship map: one transform from map coordinates
//! (what [`super::map::layout`] returns) to the map viewport, used for the
//! circles, cards, curves and pointer targets of the same frame.

use gpui_kit::{Bounds, Pixels, Point, Size, point, px, size};

/// Zoom limits and the button / key step. The lower limit lets "fit" show a
/// few hundred agents at once, and a tall single column in a short narrow
/// dock: under `ink-seal` (sidebar 256, gap 6) an 822×760 window leaves a
/// 274×326 map for 36 roots laid out 3366 px tall, which needs 9.6 %.
pub(crate) const MIN_ZOOM: f32 = 0.05;
pub(crate) const MAX_ZOOM: f32 = 2.0;
pub(crate) const ZOOM_STEP: f32 = 1.25;
/// Below this, captions and card text are left out (they would be unreadable).
pub(crate) const TEXT_MIN_ZOOM: f32 = 0.45;
/// Ctrl+wheel: zoom factor per pixel of wheel travel.
const WHEEL_ZOOM: f32 = 0.002;

/// The map's zoom and its offset in the viewport (viewport px).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct View {
    pub(crate) zoom: f32,
    pub(crate) pan: Point<Pixels>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 1.,
            pan: point(px(0.), px(0.)),
        }
    }
}

fn f(p: Pixels) -> f32 {
    f32::from(p)
}

/// A size times a zoom.
pub(crate) fn scale(s: Size<Pixels>, z: f32) -> Size<Pixels> {
    size(s.width * z, s.height * z)
}

/// The pan range along one axis: content larger than the view can be moved
/// until either edge meets the view's edge; smaller content stays inside.
fn clamp_axis(pan: f32, content: f32, view: f32) -> f32 {
    let (a, b) = (0f32, view - content);
    pan.clamp(a.min(b), a.max(b))
}

impl View {
    pub(crate) fn point(&self, p: Point<Pixels>) -> Point<Pixels> {
        point(p.x * self.zoom + self.pan.x, p.y * self.zoom + self.pan.y)
    }

    /// Map → viewport.
    pub(crate) fn bounds(&self, b: Bounds<Pixels>) -> Bounds<Pixels> {
        Bounds::new(self.point(b.origin), scale(b.size, self.zoom))
    }

    /// Viewport → map.
    pub(crate) fn to_map(self, p: Point<Pixels>) -> Point<Pixels> {
        point(
            (p.x - self.pan.x) / self.zoom,
            (p.y - self.pan.y) / self.zoom,
        )
    }

    /// Kept inside the pan range for a map of `content` (map units) in `view`.
    pub(crate) fn clamped(self, content: Size<Pixels>, view: Size<Pixels>) -> Self {
        if view.width <= px(0.) || view.height <= px(0.) {
            return self;
        }
        let c = scale(content, self.zoom);
        Self {
            zoom: self.zoom,
            pan: point(
                px(clamp_axis(f(self.pan.x), f(c.width), f(view.width))),
                px(clamp_axis(f(self.pan.y), f(c.height), f(view.height))),
            ),
        }
    }

    /// Zoomed to `zoom` (limited) with the map point under `anchor`
    /// (viewport px) staying under it.
    pub(crate) fn zoom_at(self, zoom: f32, anchor: Point<Pixels>) -> Self {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let under = self.to_map(anchor);
        Self {
            zoom,
            pan: point(anchor.x - under.x * zoom, anchor.y - under.y * zoom),
        }
    }

    /// Ctrl+wheel by `dy` pixels (negative: away from the user, zoom in).
    pub(crate) fn wheel_zoom(self, dy: f32, anchor: Point<Pixels>) -> Self {
        self.zoom_at(self.zoom * (-dy * WHEEL_ZOOM).exp(), anchor)
    }

    /// The whole map (`content`, map units) inside `view`, centred, never
    /// enlarged past 100 %.
    pub(crate) fn fit(content: Size<Pixels>, view: Size<Pixels>) -> Self {
        if content.width <= px(0.) || content.height <= px(0.) {
            return Self::default();
        }
        // A pixel of room on each side: edges round to whole pixels.
        let (vw, vh) = (f(view.width) - 2., f(view.height) - 2.);
        let zoom = (vw / f(content.width))
            .min(vh / f(content.height))
            .min(1.)
            .clamp(MIN_ZOOM, MAX_ZOOM);
        let c = scale(content, zoom);
        Self {
            zoom,
            pan: point((view.width - c.width) / 2., (view.height - c.height) / 2.),
        }
    }

    /// Moved just enough that `b` (map units) is in view (its start when it
    /// is larger than the view).
    pub(crate) fn reveal(self, b: Bounds<Pixels>, view: Size<Pixels>) -> Self {
        if view.width <= px(0.) || view.height <= px(0.) {
            return self;
        }
        let v = self.bounds(b);
        let x = super::reveal_axis(
            f(self.pan.x),
            f(v.origin.x - self.pan.x),
            f(v.size.width),
            f(view.width),
        );
        let y = super::reveal_axis(
            f(self.pan.y),
            f(v.origin.y - self.pan.y),
            f(v.size.height),
            f(view.height),
        );
        Self {
            zoom: self.zoom,
            pan: point(px(x), px(y)),
        }
    }

    /// Captions and card text are drawn at this zoom.
    pub(crate) fn shows_text(&self) -> bool {
        self.zoom >= TEXT_MIN_ZOOM
    }
}

/// The percentage label of a zoom (`100%`).
pub(crate) fn percent(zoom: f32) -> String {
    format!("{:.0}%", zoom * 100.)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let v = View {
            zoom: 1.,
            pan: point(px(-40.), px(10.)),
        };
        let anchor = point(px(120.), px(80.));
        let under = v.to_map(anchor);
        for z in [0.5, 1.6, 0.01, 9.] {
            let w = v.zoom_at(z, anchor);
            assert!((MIN_ZOOM..=MAX_ZOOM).contains(&w.zoom));
            let p = w.point(under);
            assert!((p.x - anchor.x).abs() < px(0.01) && (p.y - anchor.y).abs() < px(0.01));
        }
        assert!(v.wheel_zoom(-100., anchor).zoom > 1.);
        assert!(v.wheel_zoom(100., anchor).zoom < 1.);
    }

    #[test]
    fn panning_stops_at_the_map_edges() {
        let view = size(px(300.), px(200.));
        let big = size(px(1000.), px(800.));
        let v = View {
            zoom: 1.,
            pan: point(px(50.), px(-5000.)),
        }
        .clamped(big, view);
        assert_eq!(
            v.pan,
            point(px(0.), px(-600.)),
            "edges meet the view's edges"
        );
        // A small map stays inside the view.
        let small = View {
            zoom: 1.,
            pan: point(px(-20.), px(500.)),
        }
        .clamped(size(px(100.), px(50.)), view);
        assert_eq!(small.pan, point(px(0.), px(150.)));
    }

    #[test]
    fn fit_shows_everything_centred_and_never_enlarges() {
        let view = size(px(300.), px(200.));
        let v = View::fit(size(px(600.), px(1000.)), view);
        assert!((v.zoom - 0.198).abs() < 1e-4, "{}", v.zoom);
        let all = v.bounds(b(0., 0., 600., 1000.));
        assert!(all.left() >= px(0.) && all.right() <= px(300.) + px(0.01));
        assert!(all.top() >= px(-0.01) && all.bottom() <= px(200.) + px(0.01));
        assert_eq!(View::fit(size(px(100.), px(50.)), view).zoom, 1.);
        // Hundreds of lanes still fit (lower limit).
        assert_eq!(View::fit(size(px(400.), px(20000.)), view).zoom, MIN_ZOOM);
        // The ink-seal narrow dock (qa `..._under_ink_seal`): 36 roots in one column fit
        // below 10 % instead of clamping with the first root above the map.
        let dock = size(px(274.), px(326.));
        let column = size(px(347.), px(3366.));
        let v = View::fit(column, dock);
        assert!(v.zoom < 0.1 && v.zoom > MIN_ZOOM, "{}", v.zoom);
        let all = v.bounds(b(0., 0., 347., 3366.));
        assert!(all.top() >= px(0.) && all.bottom() <= px(326.));
    }

    #[test]
    fn reveal_moves_the_pan_at_any_zoom() {
        let view = size(px(300.), px(200.));
        let v = View {
            zoom: 0.5,
            pan: point(px(0.), px(0.)),
        };
        let r = v.reveal(b(1000., 600., 100., 50.), view);
        let shown = r.bounds(b(1000., 600., 100., 50.));
        assert!(shown.left() >= px(0.) && shown.right() <= px(300.));
        assert!(shown.top() >= px(0.) && shown.bottom() <= px(200.));
        assert_eq!(percent(0.5), "50%");
    }
}
