//! Badges and count pills (W5), driven by [`StatusEmphasis`]:
//! calm = ink on a quiet face, settled = muted text, attention = the seal (filled
//! `danger.fg` with the `bg.surface` glyph colour) and a strong word.
//! Shapes use `radius.control`; there are no decorative full pills.
use super::buttons::{ControlState, Look};
use super::focus::{focus_ring, focus_style};
use super::icons::{Icon, icon_sized};
use crate::tokens::{SPACE, WEIGHT_REGULAR, WEIGHT_STRONG, color};
use crate::{Mode, StatusEmphasis, Tokens};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// Text over face of a badge at `emphasis`: `(fg, bg)`; `None` is no face.
pub fn badge_colors(emphasis: StatusEmphasis, t: &Tokens) -> (u32, Option<u32>) {
    match emphasis {
        StatusEmphasis::Calm => (t.text_secondary, Some(t.bg_hover)),
        StatusEmphasis::Settled => (t.text_muted, None),
        StatusEmphasis::Attention => {
            let seal = t.seal();
            (seal.glyph, Some(seal.fill))
        }
    }
}

/// Visible count text: exact up to 99, then `99+` (the accessible name keeps the exact number).
pub fn count_text(n: usize) -> String {
    if n > 99 { "99+".into() } else { n.to_string() }
}

/// A small count (응답 수, 실패 수, 변경 파일 수) at `emphasis`. Never the only carrier of
/// meaning: put it next to a word, or give the parent an accessible name with the count.
pub fn count_pill(n: usize, emphasis: StatusEmphasis, mode: Mode) -> Div {
    let t = Tokens::for_mode(mode);
    let (fg, bg) = badge_colors(emphasis, &t);
    div()
        .flex_shrink_0()
        .min_w(px(20.))
        .h(px(20.))
        .px(px(SPACE[1] + 2.))
        .rounded(px(crate::themes::metrics().radius.control))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(crate::tokens::TYPE_MIN))
        .font_weight(FontWeight(if emphasis == StatusEmphasis::Attention {
            WEIGHT_STRONG
        } else {
            WEIGHT_REGULAR
        } as f32))
        .text_color(color(fg))
        .when_some(bg, |d, bg| d.bg(color(bg)))
        .child(count_text(n))
}

/// Legacy count badge with caller colours. New code uses [`count_pill`].
pub fn count_badge(n: usize, fg: u32, bg: u32) -> Div {
    div()
        .flex_shrink_0()
        .min_w(px(20.))
        .h(px(20.))
        .px(px(SPACE[1] + 2.))
        .rounded(px(crate::themes::metrics().radius.control))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(crate::tokens::TYPE_MIN))
        .font_weight(FontWeight(WEIGHT_STRONG as f32))
        .text_color(color(fg))
        .bg(color(bg))
        .child(count_text(n))
}

/// A labelled badge (`Gate 2`, `승인 필요`, `읽기 전용`): optional leading mark, word, count.
/// [`Badge::render`] is a static status (UIA `Status`); [`Badge::render_button`] makes it a
/// focusable button (e.g. the Gate badge that opens the inbox).
pub struct Badge {
    pub id: ElementId,
    pub label: SharedString,
    pub name: Option<SharedString>,
    pub emphasis: StatusEmphasis,
    pub glyph: Option<Icon>,
    pub count: Option<usize>,
    pub state: ControlState,
    pub look: Look,
}
impl Badge {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            name: None,
            emphasis: StatusEmphasis::Calm,
            glyph: None,
            count: None,
            state: ControlState::Ready,
            look: Look::Rest,
        }
    }
    pub fn emphasis(mut self, emphasis: StatusEmphasis) -> Self {
        self.emphasis = emphasis;
        self
    }
    pub fn icon(mut self, glyph: Icon) -> Self {
        self.glyph = Some(glyph);
        self
    }
    pub fn count(mut self, n: usize) -> Self {
        self.count = Some(n);
        self
    }
    /// Accessible name; defaults to `label` plus the exact count.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = state;
        self
    }
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }
    fn accessible_name(&self) -> SharedString {
        self.name.clone().unwrap_or_else(|| match self.count {
            Some(n) => format!("{} {n}", self.label).into(),
            None => self.label.clone(),
        })
    }
    fn face(self, mode: Mode, interactive: bool) -> Stateful<Div> {
        let t = Tokens::for_mode(mode);
        let name = self.accessible_name();
        let enabled = self.state.interactive();
        let (fg, bg) = if self.state == ControlState::Disabled {
            (t.text_disabled, None)
        } else {
            badge_colors(self.emphasis, &t)
        };
        let attention = self.emphasis == StatusEmphasis::Attention;
        let hover = if attention { None } else { Some(t.bg_pressed) };
        let bg = match self.look {
            Look::Hover | Look::Pressed if interactive && enabled => hover.or(bg),
            _ => bg,
        };
        let glyph = match &self.state {
            ControlState::Loading => Some(Icon::LoaderCircle),
            ControlState::Error(_) => Some(Icon::OctagonX),
            _ => self.glyph,
        };
        div()
            .id(self.id)
            .aria_label(name)
            .when_some(self.state.error().map(|e| e.to_string()), |d, e| {
                d.aria_description(e)
            })
            .h(px(22.))
            .px(px(SPACE[2] - 2.))
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(SPACE[1]))
            .rounded(px(crate::themes::metrics().radius.control))
            .whitespace_nowrap()
            .text_size(px(crate::tokens::TYPE_MIN))
            .font_weight(FontWeight(if attention {
                WEIGHT_STRONG
            } else {
                WEIGHT_REGULAR
            } as f32))
            .text_color(color(fg))
            .when_some(bg, |d, bg| d.bg(color(bg)))
            .when_some(glyph, |d, g| d.child(icon_sized(g, 12., fg)))
            .child(self.label)
            .when_some(self.count, |d, n| d.child(count_text(n)))
            .when(interactive && enabled && self.look == Look::Focus, |d| {
                d.shadow(focus_ring(mode))
            })
            .when(interactive && enabled, |d| {
                d.cursor_pointer()
                    .when_some(hover, |d, h| d.hover(move |s| s.bg(color(h))))
                    .focus_visible(|s| focus_style(s, mode))
            })
    }
    /// Static badge (UIA `Status`).
    pub fn render(self, mode: Mode) -> Stateful<Div> {
        self.face(mode, false).role(Role::Status)
    }
    /// Focusable badge button: Enter/Space or click run `activate`.
    pub fn render_button(
        self,
        mode: Mode,
        activate: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let enabled = self.state.interactive();
        let focusable = self.state.focusable();
        let activate = std::rc::Rc::new(activate);
        let key = activate.clone();
        self.face(mode, true)
            .role(Role::Button)
            .tab_index(if focusable { 0 } else { -1 })
            .when(focusable && !enabled, |d| {
                d.focus_visible(|s| focus_style(s, mode))
            })
            .on_click(move |_, w, cx| {
                if enabled {
                    activate(w, cx);
                }
            })
            .on_key_down(move |e, w, cx| {
                if enabled && matches!(e.keystroke.key.as_str(), "enter" | "space") {
                    key(w, cx);
                    cx.stop_propagation();
                }
            })
    }
}
