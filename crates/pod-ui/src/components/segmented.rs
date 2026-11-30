//! The one segmented control (W5): view toggles, `Git 작업 / 로컬 폴더`, `셸 / Claude / Codex`.
//!
//! The track is the frame tone (`bg.canvas`); the selected segment is a raised face
//! (`bg.overlay`, `border.subtle`) with the strong weight and `text.primary`, so the choice
//! reads without colour. Unselected segments are `text.secondary` and take `bg.pressed`
//! under the pointer. Every segment exposes its selection to UIA (radio: toggled; tab:
//! selected) plus its position in the set.
use super::buttons::{ControlState, Look};
use super::focus::{focus_ring, focus_style};
use super::icons::{Icon, icon_sized};
use crate::tokens::{HALF_SPACE, HEIGHTS, SPACE, WEIGHT_REGULAR, WEIGHT_STRONG, color};
use crate::{Mode, Tokens};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// UIA shape of a segmented control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SegmentRole {
    /// A single choice inside a form (`RadioGroup` / `RadioButton`, toggled).
    #[default]
    Radio,
    /// Switches the view below it (`TabList` / `Tab`, selected): review views, dialog modes.
    Tab,
}

/// One option of a [`SegmentedControl`].
#[derive(Clone, Debug)]
pub struct Segment {
    pub label: SharedString,
    /// Accessible name when it differs from the label (e.g. `밀도: 고밀도`).
    pub name: Option<SharedString>,
    pub glyph: Option<Icon>,
    pub enabled: bool,
}
impl Segment {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            name: None,
            glyph: None,
            enabled: true,
        }
    }
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn icon(mut self, glyph: Icon) -> Self {
        self.glyph = Some(glyph);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.enabled = !disabled;
        self
    }
}

/// The shared segmented control. The host owns the selection; `on_select` gets the new
/// index from a click, Enter/Space, or Left/Right/Home/End on the group.
pub struct SegmentedControl {
    pub id: ElementId,
    /// Group accessible name (`작업 종류`, `에이전트` …).
    pub name: SharedString,
    pub segments: Vec<Segment>,
    pub selected: usize,
    pub role: SegmentRole,
    pub state: ControlState,
    /// Optional per-segment focus handles; with them, arrow keys move focus with the selection.
    pub focus: Vec<FocusHandle>,
    /// Fixture-only pinned look of one segment: `(index, look)`.
    pub look: Option<(usize, Look)>,
    pub wrap: bool,
}
impl SegmentedControl {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        segments: impl IntoIterator<Item = Segment>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            segments: segments.into_iter().collect(),
            selected: 0,
            role: SegmentRole::Radio,
            state: ControlState::Ready,
            focus: Vec::new(),
            look: None,
            wrap: false,
        }
    }
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }
    pub fn role(mut self, role: SegmentRole) -> Self {
        self.role = role;
        self
    }
    /// Shorthand for `.role(SegmentRole::Tab)`.
    pub fn tabs(self) -> Self {
        self.role(SegmentRole::Tab)
    }
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = state;
        self
    }
    pub fn focus_handles(mut self, handles: Vec<FocusHandle>) -> Self {
        self.focus = handles;
        self
    }
    /// Wrap onto several lines when narrow (settings choices).
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }
    /// Pin a look on one segment for fixtures (gallery, captures).
    pub fn look(mut self, index: usize, look: Look) -> Self {
        self.look = Some((index, look));
        self
    }
    pub fn render(
        self,
        mode: Mode,
        on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let t = Tokens::for_mode(mode);
        let on_select = std::rc::Rc::new(on_select);
        let enabled = self.state.interactive();
        let len = self.segments.len();
        let selected = self.selected.min(len.saturating_sub(1));
        let usable: Vec<bool> = self.segments.iter().map(|s| s.enabled && enabled).collect();
        let error = self
            .state
            .error()
            .map(|e| SharedString::from(e.to_string()));
        let loading = self.state == ControlState::Loading;
        let focus = self.focus.clone();
        let keys = on_select.clone();
        let usable_keys = usable.clone();
        let id = self.id;
        let track = segmented(mode)
            .id("track")
            .role(match self.role {
                SegmentRole::Radio => Role::RadioGroup,
                SegmentRole::Tab => Role::TabList,
            })
            .aria_label(self.name)
            .aria_orientation(Orientation::Horizontal)
            .when_some(error.clone(), |d, e| d.aria_description(e))
            .when(self.wrap, |d| d.flex_wrap().min_w_0())
            .on_key_down(move |e, w, cx| {
                if e.keystroke.modifiers.modified() {
                    return;
                }
                if let Some(next) = segment_step(selected, &usable_keys, e.keystroke.key.as_str()) {
                    keys(next, w, cx);
                    if let Some(h) = focus.get(next) {
                        h.focus(w, cx);
                    }
                    cx.stop_propagation();
                }
            })
            .children(self.segments.into_iter().enumerate().map(|(i, s)| {
                let pick = on_select.clone();
                let look = self
                    .look
                    .filter(|(at, _)| *at == i)
                    .map(|(_, l)| l)
                    .unwrap_or_default();
                let glyph = if loading && i == selected {
                    Some(Icon::LoaderCircle)
                } else {
                    s.glyph
                };
                let mut el = segment_face(
                    ("segment", i),
                    s.label.clone(),
                    s.name.unwrap_or(s.label),
                    glyph,
                    i == selected,
                    usable[i],
                    self.role,
                    look,
                    mode,
                    move |w, cx| pick(i, w, cx),
                )
                .aria_position_in_set(i + 1)
                .aria_size_of_set(len);
                if let Some(h) = self.focus.get(i) {
                    el = el.track_focus(h);
                }
                el
            }));
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(SPACE[1]))
            .child(track)
            .when_some(error, |d, e| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE[1]))
                        .text_color(color(t.danger_fg))
                        .child(icon_sized(Icon::OctagonX, 14., t.danger_fg))
                        .child(e),
                )
            })
            .id(id)
    }
}

/// Left/Right/Home/End over the enabled segments; `None` = not a navigation key.
pub fn segment_step(current: usize, enabled: &[bool], key: &str) -> Option<usize> {
    let len = enabled.len();
    if len == 0 {
        return None;
    }
    let pick = |mut range: Box<dyn Iterator<Item = usize>>| range.find(|i| enabled[*i]);
    match key {
        "left" | "up" => pick(Box::new((0..current.min(len)).rev())),
        "right" | "down" => pick(Box::new(current + 1..len)),
        "home" => pick(Box::new(0..len)),
        "end" => pick(Box::new((0..len).rev())),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn segment_face(
    id: impl Into<ElementId>,
    label: SharedString,
    name: SharedString,
    glyph: Option<Icon>,
    selected: bool,
    enabled: bool,
    role: SegmentRole,
    look: Look,
    mode: Mode,
    activate: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let t = Tokens::for_mode(mode);
    let activate = std::rc::Rc::new(activate);
    let key = activate.clone();
    let fg = if !enabled {
        t.text_disabled
    } else if selected {
        t.text_primary
    } else {
        t.text_secondary
    };
    let face = if selected {
        Some(t.bg_overlay)
    } else {
        match look {
            Look::Hover | Look::Pressed if enabled => Some(t.bg_pressed),
            _ => None,
        }
    };
    let el = div().id(id);
    let el = match role {
        SegmentRole::Radio => el.role(Role::RadioButton).aria_toggled(if selected {
            Toggled::True
        } else {
            Toggled::False
        }),
        SegmentRole::Tab => el.role(Role::Tab).aria_selected(selected),
    };
    el.aria_label(name)
        .tab_index(if enabled { 0 } else { -1 })
        .h(px(HEIGHTS[2]))
        .px(px(SPACE[3] - 2.))
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(SPACE[2] - 2.))
        .rounded(px(crate::themes::metrics().radius.control))
        .whitespace_nowrap()
        .text_color(color(fg))
        .font_weight(FontWeight(if selected {
            WEIGHT_STRONG
        } else {
            WEIGHT_REGULAR
        } as f32))
        .border_1()
        .border_color(color(if selected {
            t.border_subtle
        } else {
            t.bg_canvas
        }))
        .when_some(face, |d, bg| d.bg(color(bg)))
        .when(selected, |d| d.shadow(crate::tokens::elevation(1, mode)))
        .when(enabled && !selected, |d| {
            d.cursor_pointer()
                .hover(|s| s.bg(color(t.bg_pressed)).text_color(color(t.text_primary)))
        })
        .when(enabled, |d| d.focus_visible(|s| focus_style(s, mode)))
        .when(enabled && look == Look::Focus, |d| {
            d.shadow(focus_ring(mode))
        })
        .when_some(glyph, |d, g| d.child(icon_sized(g, 14., fg)))
        .child(label)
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

/// One option of a segmented control (legacy free function; prefer [`SegmentedControl`]).
/// A radio button whose toggled state is the selection, so the choice never rests on colour.
pub fn segment(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    glyph: Option<Icon>,
    selected: bool,
    mode: Mode,
    activate: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let label = label.into();
    choice(
        id,
        label.clone(),
        label,
        glyph,
        selected,
        true,
        mode,
        activate,
    )
}

/// [`segment`] with its own accessible name (e.g. `밀도: 고밀도`) and an enabled flag.
#[allow(clippy::too_many_arguments)]
pub fn choice(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    name: impl Into<SharedString>,
    glyph: Option<Icon>,
    selected: bool,
    enabled: bool,
    mode: Mode,
    activate: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    segment_face(
        id,
        label.into(),
        name.into(),
        glyph,
        selected,
        enabled,
        SegmentRole::Radio,
        Look::Rest,
        mode,
        activate,
    )
}
/// The segmented track (container for [`segment`]s): `bg.canvas`, a 2px inset.
pub fn segmented(mode: Mode) -> Div {
    let t = Tokens::for_mode(mode);
    div()
        .flex()
        .items_center()
        .gap(px(HALF_SPACE))
        .p(px(HALF_SPACE))
        .rounded(px(crate::themes::metrics().radius.control + HALF_SPACE))
        .bg(color(t.bg_canvas))
}
/// [`segmented`] as a named radio group (`테마`, `밀도` …); wraps when narrow.
pub fn radio_group(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    mode: Mode,
) -> Stateful<Div> {
    segmented(mode)
        .id(id)
        .role(Role::RadioGroup)
        .aria_label(name.into())
        .flex_wrap()
        .min_w_0()
}
