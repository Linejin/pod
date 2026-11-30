//! Control state and the button family (W5): exactly three kinds — primary, ghost and
//! danger — plus the icon button. Outlines belong to inputs only; no button draws one.
use super::focus::{focus_ring, focus_style};
use super::icons::{Icon, icon, icon_sized};
use crate::tokens::{HEIGHTS, HIT_AREA, SPACE, WEIGHT_STRONG, color};
use crate::{Mode, Tokens};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
/// Icon button hit area for the active density (28 compact, 36 comfortable and up).
pub fn hit_area() -> f32 {
    if crate::themes::metrics().density.row >= 34. {
        36.
    } else {
        HIT_AREA
    }
}

/// What the host knows about a control. `Error` keeps the control usable (retry) and
/// carries the message as the control's description and tooltip.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ControlState {
    #[default]
    Ready,
    Disabled,
    Loading,
    Error(String),
}
impl ControlState {
    pub fn interactive(&self) -> bool {
        matches!(self, Self::Ready | Self::Error(_))
    }
    /// Keeps its Tab stop: everything but `Disabled`. A loading control stays focusable but
    /// inert, so pressing Enter on it never drops keyboard focus while the action runs.
    pub fn focusable(&self) -> bool {
        !matches!(self, Self::Disabled)
    }
    /// The error message, if any.
    pub fn error(&self) -> Option<&str> {
        match self {
            Self::Error(m) => Some(m),
            _ => None,
        }
    }
}

/// A pointer/keyboard look drawn statically. Real controls leave this at `Rest` and
/// let GPUI's hover/active/focus-visible styles apply; the gallery and capture
/// fixtures pin a look so every state is visible in one screenshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Look {
    #[default]
    Rest,
    Hover,
    Focus,
    Pressed,
}

/// The three button kinds (DESIGN.md › Buttons).
/// - `Primary`: the screen's one main action. Filled `action.primary.*`, strong label.
/// - `Ghost`: every secondary action (취소, 닫기, 다시 시도 …). No fill and no outline at rest;
///   `bg.hover` / `bg.pressed` under the pointer.
/// - `Danger`: destructive actions. Ghost geometry with the seal colour (`danger.fg`) and a
///   strong label; the word says what is destroyed, so colour never carries it alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonKind {
    Primary,
    #[default]
    Ghost,
    Danger,
}
impl ButtonKind {
    pub const ALL: [Self; 3] = [Self::Primary, Self::Ghost, Self::Danger];
    /// The kind for a legacy semantic tone: danger stays danger, success and info (approve,
    /// send, add: the screen's main action) are primary, everything else is ghost. Screens
    /// use one of Success/Info per view, so "one primary per screen" holds; a view that
    /// needs both passes [`ButtonKind`] explicitly instead of tones.
    pub fn from_tone(tone: crate::Tone) -> Self {
        match tone {
            crate::Tone::Danger => Self::Danger,
            crate::Tone::Success | crate::Tone::Info => Self::Primary,
            _ => Self::Ghost,
        }
    }
    /// `(fg, rest bg, hover bg, pressed bg)`; `None` is transparent.
    pub fn colors(self, t: &Tokens) -> (u32, Option<u32>, u32, u32) {
        match self {
            Self::Primary => (
                t.action_primary_fg,
                Some(t.action_primary_bg),
                t.action_primary_hover,
                t.action_primary_pressed,
            ),
            Self::Ghost => (t.text_primary, None, t.bg_hover, t.bg_pressed),
            Self::Danger => (t.danger_fg, None, t.bg_hover, t.bg_pressed),
        }
    }
}

/// Button height: `Default` 32 (dialogs, forms), `Compact` 28 (toolbars, rows).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonSize {
    #[default]
    Default,
    Compact,
}
impl ButtonSize {
    pub fn height(self) -> f32 {
        match self {
            Self::Default => HEIGHTS[1],
            Self::Compact => HEIGHTS[2],
        }
    }
}

/// A text button of one [`ButtonKind`]. The label is the accessible name unless
/// [`ActionButton::name`] gives a longer one; loading shows [`BUSY_LABEL`] but keeps the name.
pub struct ActionButton {
    pub id: ElementId,
    pub label: SharedString,
    pub kind: ButtonKind,
    pub size: ButtonSize,
    pub state: ControlState,
    pub icon: Option<Icon>,
    pub name: Option<SharedString>,
    pub tooltip: Option<SharedString>,
    pub focus: Option<FocusHandle>,
    pub look: Look,
}
impl ActionButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, kind: ButtonKind) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind,
            size: ButtonSize::Default,
            state: ControlState::Ready,
            icon: None,
            name: None,
            tooltip: None,
            focus: None,
            look: Look::Rest,
        }
    }
    pub fn primary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, ButtonKind::Primary)
    }
    pub fn ghost(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, ButtonKind::Ghost)
    }
    pub fn danger(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, ButtonKind::Danger)
    }
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = state;
        self
    }
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }
    pub fn compact(self) -> Self {
        self.size(ButtonSize::Compact)
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// Accessible name when it must differ from the visible label (e.g. with the target).
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }
    /// Track a host focus handle (dialog tab stops, focus return).
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
    /// Pin a look for fixtures (gallery, captures). Leave unset in product code.
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }
    pub fn render(
        self,
        mode: Mode,
        activate: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let t = Tokens::for_mode(mode);
        let enabled = self.state.interactive();
        let loading = self.state == ControlState::Loading;
        let (kind_fg, rest, hover, pressed) = self.kind.colors(&t);
        let fg = if self.state == ControlState::Disabled {
            t.text_disabled
        } else {
            kind_fg
        };
        // Disabled primary keeps its shape as a quiet neutral face, never a dimmed blue.
        let rest = match (self.kind, &self.state) {
            (ButtonKind::Primary, ControlState::Disabled) => Some(t.bg_hover),
            _ => rest,
        };
        let face = match self.look {
            Look::Hover if enabled => Some(hover),
            Look::Pressed if enabled => Some(pressed),
            _ => rest,
        };
        let name = self.name.clone().unwrap_or_else(|| self.label.clone());
        let error = self
            .state
            .error()
            .map(|e| SharedString::from(e.to_string()));
        let tip = error
            .clone()
            .or_else(|| self.tooltip.clone())
            .filter(|s| !s.is_empty());
        let glyph = if loading {
            Some(Icon::LoaderCircle)
        } else if error.is_some() {
            Some(Icon::OctagonX)
        } else {
            self.icon
        };
        let focusable = self.state.focusable();
        let mut el = div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(name)
            .when(focusable, |d| d.tab_index(0))
            .h(px(self.size.height()))
            .px(px(SPACE[3]))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap(px(SPACE[2] - 2.))
            .rounded(px(crate::themes::metrics().radius.control))
            .whitespace_nowrap()
            .font_weight(FontWeight(WEIGHT_STRONG as f32))
            .text_color(color(fg))
            .when_some(face, |d, bg| d.bg(color(bg)))
            .when_some(error.clone(), |d, e| d.aria_description(e))
            .when(enabled, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.bg(color(hover)))
                    .active(move |s| s.bg(color(pressed)))
                    .focus_visible(move |s| focus_style(s, mode))
            })
            .when(loading, |d| d.focus_visible(move |s| focus_style(s, mode)))
            .when(self.look == Look::Focus && enabled, |d| {
                d.shadow(focus_ring(mode))
            })
            .when_some(glyph, |d, g| d.child(icon_sized(g, 16., fg)))
            .child(button_text(self.label, &self.state))
            .when_some(tip, |d, tip| {
                d.tooltip(move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                })
            })
            .on_click(move |_, w, cx| {
                if enabled {
                    activate(w, cx);
                }
            })
            .on_key_down(keep_activation_keys);
        // A disabled button is no Tab stop, even through a host's focus handle.
        if let Some(focus) = self.focus.as_ref().filter(|_| focusable) {
            el = el.track_focus(focus);
        }
        el
    }
}

/// Shorthand for [`ActionButton`]: `button("save", "저장", ButtonKind::Primary, mode, state, f)`.
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
    mode: Mode,
    state: ControlState,
    activate: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    ActionButton::new(id, label, kind)
        .state(state)
        .render(mode, activate)
}

/// Gives the toolkit's `Button` the same three kinds, so screens that keep
/// `gpui_kit::component::button::Button` (for its focus handle, menus or icons) stop
/// using the outlined default: `Button::new("cancel").label("취소").kind(ButtonKind::Ghost, cx)`.
pub trait ButtonKindExt: Sized {
    fn kind(self, kind: ButtonKind, cx: &App) -> Self;
}
impl ButtonKindExt for gpui_kit::component::button::Button {
    fn kind(self, kind: ButtonKind, cx: &App) -> Self {
        use gpui_kit::component::button::{ButtonCustomVariant, ButtonVariants};
        let mode = if gpui_kit::component::theme::Theme::global(cx).is_dark() {
            Mode::Dark
        } else {
            Mode::Light
        };
        let t = Tokens::for_mode(mode);
        match kind {
            ButtonKind::Primary => self.primary(),
            ButtonKind::Ghost => self.ghost(),
            ButtonKind::Danger => self.custom(
                ButtonCustomVariant::new(cx)
                    .foreground(color(t.danger_fg))
                    .hover(color(t.bg_hover))
                    .active(color(t.bg_pressed)),
            ),
        }
    }
}

/// A keyboard-operable icon control. The label is both accessible name and tooltip.
pub struct IconButton {
    pub id: ElementId,
    pub icon: Icon,
    pub label: SharedString,
    pub state: ControlState,
    /// Longer tooltip (e.g. with the shortcut); the label stays the accessible name.
    pub tooltip: Option<SharedString>,
    pub look: Look,
}
impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: Icon, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            state: ControlState::Ready,
            tooltip: None,
            look: Look::Rest,
        }
    }
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = state;
        self
    }
    /// Pin a look for fixtures (gallery, captures).
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }
    pub fn render(
        self,
        mode: Mode,
        on_activate: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let t = Tokens::for_mode(mode);
        let enabled = self.state.interactive();
        let loading = self.state == ControlState::Loading;
        let label = self
            .state
            .error()
            .map(|e| SharedString::from(format!("{} · {e}", self.label)))
            .or_else(|| self.tooltip.clone())
            .unwrap_or_else(|| self.label.clone());
        let fg = if !enabled && self.state != ControlState::Loading {
            t.text_disabled
        } else if self.state.error().is_some() {
            t.danger_fg
        } else {
            t.text_secondary
        };
        let face = match self.look {
            Look::Hover if enabled => Some(t.bg_hover),
            Look::Pressed if enabled => Some(t.bg_pressed),
            _ => None,
        };
        let glyph = match &self.state {
            ControlState::Loading => Icon::LoaderCircle,
            ControlState::Error(_) => Icon::OctagonX,
            _ => self.icon,
        };
        div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.label)
            .when_some(self.state.error().map(|e| e.to_string()), |d, e| {
                d.aria_description(e)
            })
            .when(self.state.focusable(), |d| d.tab_index(0))
            .size(px(hit_area()))
            .rounded(px(crate::themes::metrics().radius.control))
            // Transparent, never drawn: keeps the pre-W5 box so hosts' hit geometry is unchanged.
            .border_2()
            .border_color(gpui_kit::transparent_black())
            .flex()
            .items_center()
            .justify_center()
            .text_color(color(fg))
            .when_some(face, |d, bg| d.bg(color(bg)))
            .when(enabled, |d| {
                d.cursor_pointer()
                    .hover(|s| s.bg(color(t.bg_hover)))
                    .active(|s| s.bg(color(t.bg_pressed)))
                    .focus_visible(|s| focus_style(s, mode))
            })
            .when(loading, |d| d.focus_visible(|s| focus_style(s, mode)))
            .when(self.look == Look::Focus && enabled, |d| {
                d.shadow(focus_ring(mode))
            })
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(label.clone()).build(window, cx)
            })
            .child(icon(glyph, fg))
            .on_click(move |_, w, cx| {
                if enabled {
                    on_activate(w, cx);
                }
            })
            .on_key_down(keep_activation_keys)
    }
}

/// Enter/Space on a focused button: GPUI turns the key-up into the one click
/// (`ClickEvent::Keyboard`), so the button never runs its action on key-down — that ran it
/// twice per press (W5-E7R2-01). It only keeps the key from reaching ancestors' Enter
/// handlers (a dialog's confirm, a row's open), as before.
fn keep_activation_keys(e: &KeyDownEvent, _: &mut Window, cx: &mut App) {
    let k = &e.keystroke;
    if matches!(k.key.as_str(), "enter" | "space") && !k.modifiers.modified() {
        cx.stop_propagation();
    }
}

/// Visible text of a button while it runs (Korean UI; the accessible name stays the label).
pub const BUSY_LABEL: &str = "처리 중…";
pub(super) fn button_text(label: SharedString, state: &ControlState) -> SharedString {
    if *state == ControlState::Loading {
        BUSY_LABEL.into()
    } else {
        label
    }
}

/// Legacy entry point: a tone picks one of the three kinds ([`ButtonKind::from_tone`]).
/// New code calls [`button`] / [`ActionButton`] with a [`ButtonKind`].
pub fn semantic_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    tone: crate::Tone,
    mode: Mode,
    state: ControlState,
    activate: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    button(
        id,
        label,
        ButtonKind::from_tone(tone),
        mode,
        state,
        activate,
    )
}
