//! Shared GPUI components. Each topic lives in its own module; this file keeps the
//! `pod_ui::components::*` paths (and the crate root's) as explicit re-exports.
mod badges;
mod buttons;
mod disabled;
mod field;
mod focus;
mod frames;
mod icons;
mod rows;
mod segmented;
#[cfg(test)]
mod tests;
mod text;

pub use badges::{Badge, badge_colors, count_badge, count_pill, count_text};
pub use buttons::{
    ActionButton, BUSY_LABEL, ButtonKind, ButtonKindExt, ButtonSize, ControlState, IconButton,
    Look, button, hit_area, semantic_button,
};
pub use disabled::{A11yDisabled, A11yDisabledExt};
pub use field::{Field, LOADING_LABEL, input_error};
pub use focus::{
    FocusReturn, FocusStack, ListSelection, ModalClose, ModalNext, ModalPrevious, focus_ring,
    focus_style, install_key_bindings, modal_keyboard, next_focus,
};
pub use frames::{Frame, FrameKind, banner, toast_timeout};
pub use icons::{Icon, icon, icon_sized, icon_text, kit_icon};
pub use rows::{TrailingStatus, TreeRow, status_dot, tree_row_name};
pub use segmented::{
    Segment, SegmentRole, SegmentedControl, choice, radio_group, segment, segment_step, segmented,
};
pub use text::{KEEP_ALL_MAX, keep_all, keep_all_start, keep_all_unbreakable, keep_all_words};
