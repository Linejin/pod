//! Form fields (W5): one label / control / message layout for every input.
//!
//! The input box itself is the toolkit `Input` themed by `apply_theme`: `border.control`
//! outline (inputs are the only outlined controls), `radius.control`, `focus.ring` on focus.
//! [`Field`] adds the label above, the hint or message below, and the shared states:
//! disabled (muted label), loading (spinner + 불러오는 중…), error (octagon + message,
//! seal-coloured input outline via [`input_error`]).
//!
//! The input's accessible name must be the field label, never its placeholder: use
//! [`Field::render_input`] for a toolkit `Input`, or give a custom control the label with
//! `aria_label` before passing it to [`Field::render`].
use super::buttons::ControlState;
use super::icons::{Icon, icon_sized};
use crate::tokens::{SPACE, WEIGHT_STRONG, color};
use crate::{Mode, Tokens};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// Visible loading text under a field.
pub const LOADING_LABEL: &str = "불러오는 중…";

/// Outline an input in the seal colour while its field has an error.
pub fn input_error<E: Styled>(el: E, mode: Mode) -> E {
    el.border_color(color(Tokens::for_mode(mode).danger_fg))
}

/// Label, control and message as one group (UIA `Group` named by the label).
pub struct Field {
    pub id: ElementId,
    pub label: SharedString,
    pub hint: Option<SharedString>,
    pub state: ControlState,
    pub required: bool,
}
impl Field {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            hint: None,
            state: ControlState::Ready,
            required: false,
        }
    }
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = state;
        self
    }
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }
    /// The accessible name a field gives its input: the label (without the visible `*`).
    pub fn input_name(&self) -> SharedString {
        self.label.clone()
    }
    /// Render a toolkit `Input` inside the field: the input is named by the label (Narrator
    /// reads `브랜치`, not the placeholder), disabled with the field, and outlined in the
    /// seal colour on error.
    pub fn render_input(
        self,
        mode: Mode,
        input: gpui_kit::component::input::Input,
    ) -> Stateful<Div> {
        let input = input
            .aria_label(self.input_name())
            .disabled(self.state == ControlState::Disabled);
        if self.state.error().is_some() {
            let input = input_error(input, mode);
            self.render(mode, input)
        } else {
            self.render(mode, input)
        }
    }
    /// Label, `control` and message. The host names `control` with the label; prefer
    /// [`Self::render_input`] for a toolkit `Input`.
    pub fn render(self, mode: Mode, control: impl IntoElement) -> Stateful<Div> {
        let t = Tokens::for_mode(mode);
        let disabled = self.state == ControlState::Disabled;
        let label_fg = if disabled {
            t.text_disabled
        } else {
            t.text_primary
        };
        let message: Option<(Option<Icon>, u32, SharedString)> = match &self.state {
            ControlState::Error(e) => Some((Some(Icon::OctagonX), t.danger_fg, e.clone().into())),
            ControlState::Loading => Some((
                Some(Icon::LoaderCircle),
                t.text_secondary,
                LOADING_LABEL.into(),
            )),
            _ => self.hint.clone().map(|h| (None, t.text_muted, h)),
        };
        let label = if self.required {
            format!("{} *", self.label)
        } else {
            self.label.to_string()
        };
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label.clone())
            .when_some(self.state.error().map(|e| e.to_string()), |d, e| {
                d.aria_description(e)
            })
            .flex()
            .flex_col()
            .gap(px(SPACE[1] + 2.))
            .min_w_0()
            .child(
                div()
                    .font_weight(FontWeight(WEIGHT_STRONG as f32))
                    .text_color(color(label_fg))
                    .child(label),
            )
            .child(control)
            .when_some(message, |d, (glyph, fg, text)| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE[1]))
                        .text_size(px(crate::tokens::TYPE_MIN))
                        .text_color(color(fg))
                        .when_some(glyph, |d, g| d.child(icon_sized(g, 14., fg)))
                        .child(text),
                )
            })
    }
}
