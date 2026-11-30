//! Pod design language v1. All colors are opaque sRGB except the modal scrim.
use gpui_kit::{Hsla, rgb, rgba};
use std::sync::atomic::{AtomicBool, Ordering};
static HIGH_CONTRAST: AtomicBool = AtomicBool::new(false);
/// App-local preview; never changes the Windows accessibility setting.
pub fn set_high_contrast(enabled: bool) {
    HIGH_CONTRAST.store(enabled, Ordering::Relaxed);
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
}
/// Resolved colour tokens (docs/10 §D4.4 roles) of the active style theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tokens {
    pub bg_canvas: u32,
    pub bg_chrome: u32,
    pub bg_surface: u32,
    pub bg_raised: u32,
    pub bg_overlay: u32,
    pub bg_hover: u32,
    pub bg_pressed: u32,
    pub bg_selected: u32,
    pub border_subtle: u32,
    pub border_strong: u32,
    pub border_control: u32,
    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    pub text_disabled: u32,
    pub accent_fg: u32,
    pub focus_ring: u32,
    pub action_primary_bg: u32,
    pub action_primary_hover: u32,
    pub action_primary_pressed: u32,
    pub action_primary_fg: u32,
    pub success_fg: u32,
    pub success_bg: u32,
    pub warning_fg: u32,
    pub warning_bg: u32,
    pub danger_fg: u32,
    pub danger_bg: u32,
    pub info_fg: u32,
    pub info_bg: u32,
    pub diff_add_bg: u32,
    pub diff_add_fg: u32,
    pub diff_del_bg: u32,
    pub diff_del_fg: u32,
    /// `0xRRGGBBAA`.
    pub overlay_scrim: u32,
    pub terminal_bg: u32,
    pub terminal_fg: u32,
    pub terminal_selection: u32,
    pub terminal_cursor: u32,
    /// Agent marks (docs/10 §D5.11): optional `agent.<id>` in a palette, else
    /// derived from the service's hue family to clear 3:1 on every surface.
    pub agent_claude: u32,
    pub agent_codex: u32,
    pub agent_gemini: u32,
    pub agent_aider: u32,
}
impl Tokens {
    /// The active style theme's palette for `mode` (its high-contrast palette while
    /// the OS contrast theme or the in-app preview is on).
    pub fn for_mode(mode: Mode) -> Self {
        let a = crate::themes::active();
        match (mode, HIGH_CONTRAST.load(Ordering::Relaxed)) {
            (Mode::Dark, false) => a.dark,
            (Mode::Light, false) => a.light,
            (Mode::Dark, true) => a.hc_dark,
            (Mode::Light, true) => a.hc_light,
        }
    }
}
/// How loudly a status speaks (W4 contract for W5–W7, DESIGN.md › Status emphasis).
/// Calm states are ink strokes, settled ones sink to grey, and only states that need a
/// person get the seal. Colour never carries the meaning alone: every state keeps its own
/// shape and word, and approval vs error share the seal colour but never the shape or word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StatusEmphasis {
    /// Working, waiting, unknown: an outlined mark in `text.secondary`, regular label.
    Calm,
    /// Done, exited: `text.muted`, regular label.
    Settled,
    /// Needs approval, error: the seal, a filled mark with a strong label.
    Attention,
}
/// The attention ("seal", 인주) colour role: the fill and the glyph drawn on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seal {
    /// `danger.fg`: the one saturated mark on a calm screen.
    pub fill: u32,
    /// `bg.surface`: the glyph or count stamped into the fill (≥ 4.5:1 by the B24 gate,
    /// which checks `danger.fg` on `bg.surface`).
    pub glyph: u32,
}
impl Tokens {
    pub fn seal(&self) -> Seal {
        Seal {
            fill: self.danger_fg,
            glyph: self.bg_surface,
        }
    }
    /// Mark/label colour of a status at `emphasis` (the seal fill for attention).
    pub fn status_fg(&self, emphasis: StatusEmphasis) -> u32 {
        match emphasis {
            StatusEmphasis::Calm => self.text_secondary,
            StatusEmphasis::Settled => self.text_muted,
            StatusEmphasis::Attention => self.danger_fg,
        }
    }
}
pub fn high_contrast() -> bool {
    HIGH_CONTRAST.load(Ordering::Relaxed)
}
pub fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}
pub fn alpha(hex: u32) -> Hsla {
    rgba(hex).into()
}
pub const SPACE: [f32; 8] = [0., 4., 8., 12., 16., 24., 32., 48.];
pub const HALF_SPACE: f32 = 2.;
pub const RADII: [f32; 6] = [0., 4., 6., 8., 12., 999.];
pub const TREE_INDENT: f32 = 16.;
pub const ICON_SIZE: f32 = 16.;
pub const HIT_AREA: f32 = 28.;
pub const FOCUS_RING: f32 = 2.;
pub const FOCUS_OFFSET: f32 = 2.;
pub const HEIGHTS: [f32; 5] = [36., 32., 28., 24., 32.];
/// The type scale (W4, docs/10 §D5.12, DESIGN.md › Typography): five roles, two weights.
/// Screens name a role, never a size; the size follows the UI body size (the style's
/// `density.ui_font` shifted by the user's font size), so `quiet` keeps 13 and `ink-seal` 14.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TypeRole {
    /// Time, counts, secondary notes, the status bar.
    Meta,
    /// Body text and descriptions.
    Body,
    /// Task names, field labels, selected segments: Body's size at the strong weight.
    Label,
    /// Section and panel titles.
    Title,
    /// Dialog and empty-state titles.
    Headline,
}
pub const WEIGHT_REGULAR: u16 = 400;
pub const WEIGHT_STRONG: u16 = 600;
/// Korean text needs at least 1.45× leading; line heights round up to the 2px grid.
pub const KOREAN_LINE_HEIGHT: f32 = 1.45;
/// Reference body size of the scale (`ink-seal`'s `density.ui_font`).
pub const TYPE_BODY: f32 = 14.;
/// `(role, size, line height, weight)` at [`TYPE_BODY`] = 14: 12/18 · 14/22 · 14/22 · 16/24 · 22/32.
pub const TYPE_SCALE: [(TypeRole, f32, f32, u16); 5] = [
    (TypeRole::Meta, 12., 18., WEIGHT_REGULAR),
    (TypeRole::Body, 14., 22., WEIGHT_REGULAR),
    (TypeRole::Label, 14., 22., WEIGHT_STRONG),
    (TypeRole::Title, 16., 24., WEIGHT_STRONG),
    (TypeRole::Headline, 22., 32., WEIGHT_STRONG),
];
/// Smallest text anywhere (the No-Shrink rule: density never pushes meta below this).
pub const TYPE_MIN: f32 = 12.;
/// One resolved step of the scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeStep {
    pub size: f32,
    pub line_height: f32,
    pub weight: u16,
}
impl TypeRole {
    pub const ALL: [Self; 5] = [
        Self::Meta,
        Self::Body,
        Self::Label,
        Self::Title,
        Self::Headline,
    ];
    /// The step for a UI body size (the active theme font size): sizes keep their distance
    /// from Body, Meta never drops below [`TYPE_MIN`], leading is ≥ 1.45 on the 2px grid.
    pub fn at(self, body: f32) -> TypeStep {
        let (_, size, _, weight) = TYPE_SCALE[self as usize];
        let size = (body + size - TYPE_BODY).max(TYPE_MIN);
        TypeStep {
            size,
            line_height: ((size * KOREAN_LINE_HEIGHT) / 2.).ceil() * 2.,
            weight,
        }
    }
    /// The step under the current GPUI theme font size (what `apply_theme` and pod-app set).
    pub fn step(self, cx: &gpui_kit::App) -> TypeStep {
        self.at(f32::from(
            gpui_kit::component::theme::Theme::global(cx).font_size,
        ))
    }
}
impl TypeStep {
    /// Size, line height and weight on any text-bearing element.
    pub fn apply<E: gpui_kit::Styled>(self, el: E) -> E {
        el.text_size(gpui_kit::px(self.size))
            .line_height(gpui_kit::px(self.line_height))
            .font_weight(gpui_kit::FontWeight(self.weight as f32))
    }
}
pub const UI_FONTS: [&str; 4] = [
    "Segoe UI Variable Text",
    "Segoe UI",
    "Malgun Gothic",
    "Noto Sans CJK KR",
];
pub const MONO_FONTS: [&str; 2] = ["Cascadia Mono", "Consolas"];
pub fn contrast(a: u32, b: u32) -> f64 {
    fn lum(c: u32) -> f64 {
        let channel = |shift| {
            let v = ((c >> shift) & 255u32) as f64 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }
    let (a, b) = (lum(a), lum(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Durations in ms: instant, fast, normal, slow. Reduced motion resolves all to zero.
pub const MOTION_MS: [u64; 4] = [0, 100, 160, 220];
pub const ACTIVITY_MS: u64 = 1000;
pub const EASING_ENTER: [f32; 4] = [0.16, 1., 0.3, 1.];
pub const EASING_EXIT: [f32; 4] = [0.4, 0., 1., 1.];
pub const EASING_MOVE: [f32; 4] = [0.2, 0., 0., 1.];
/// (offset y, blur, dark color, light color), no spread and no dock shadow.
pub const ELEVATION: [(f32, f32, u32, u32); 3] = [
    (0., 0., 0, 0),
    (4., 12., 0x00000040, 0x2030471f),
    (12., 32., 0x00000066, 0x2030472e),
];
pub fn elevation(level: usize, mode: Mode) -> Vec<gpui_kit::BoxShadow> {
    // High contrast: no shadows (docs/10 §D4.4); outlines carry the separation.
    if level == 0 || high_contrast() {
        return Vec::new();
    }
    let (y, blur, dark, light) = ELEVATION[level.min(2)];
    vec![gpui_kit::BoxShadow {
        inset: false,
        color: alpha(if mode == Mode::Dark { dark } else { light }),
        offset: gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(y)),
        blur_radius: gpui_kit::px(blur),
        spread_radius: gpui_kit::px(0.),
    }]
}

#[cfg(test)]
mod type_scale_tests {
    use super::*;

    /// W4 typeset: at most five steps and two weights, Korean leading ≥ 1.45, and the
    /// W3 candidates at body 14 (Headline 22/600 · Title 16/600 · Label 14/600 · Body 14/400 · Meta 12/400).
    #[test]
    fn one_scale_five_steps_two_weights_korean_leading() {
        let at14: Vec<_> = TypeRole::ALL.iter().map(|r| r.at(14.)).collect();
        let got: Vec<_> = at14
            .iter()
            .map(|s| (s.size, s.line_height, s.weight))
            .collect();
        assert_eq!(
            got,
            [
                (12., 18., 400),
                (14., 22., 400),
                (14., 22., 600),
                (16., 24., 600),
                (22., 32., 600)
            ]
        );
        for (i, (role, ..)) in TYPE_SCALE.iter().enumerate() {
            assert_eq!(*role as usize, i, "table order is the enum order");
        }
        let mut weights: Vec<_> = TYPE_SCALE.iter().map(|s| s.3).collect();
        weights.dedup();
        weights.sort();
        weights.dedup();
        assert_eq!(weights, [WEIGHT_REGULAR, WEIGHT_STRONG]);
        for body in [12., 13., 14., 15., 18., 24.] {
            let steps: Vec<_> = TypeRole::ALL.iter().map(|r| r.at(body)).collect();
            for s in &steps {
                assert!(
                    s.line_height / s.size >= KOREAN_LINE_HEIGHT,
                    "{body}: {s:?}"
                );
                assert_eq!(s.line_height % 2., 0., "2px grid");
                assert!(s.size >= TYPE_MIN, "no-shrink");
            }
            assert_eq!(steps[1].size, body, "Body is the UI size");
            assert_eq!(
                steps[1].size, steps[2].size,
                "Label differs from Body by weight only"
            );
            assert!(steps[3].size > steps[1].size && steps[4].size > steps[3].size);
        }
        // quiet (13) keeps its meta at 12 and body at 13.
        assert_eq!(
            (TypeRole::Meta.at(13.).size, TypeRole::Body.at(13.).size),
            (12., 13.)
        );
    }
}
