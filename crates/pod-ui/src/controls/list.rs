//! List roles (B25): a named list and its items with selection and position, so UIA shows
//! the list structure and the current item (review file list, quick open results).
//! The helpers only add accessibility; the host keeps its own layout and keyboard model.
use gpui_kit::*;

/// What one list item exposes: name, position of `count`, selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItemA11y {
    pub name: SharedString,
    /// 0-based index in the full list (not the visible window).
    pub index: usize,
    /// Total items in the full list.
    pub count: usize,
    pub selected: bool,
}
impl ListItemA11y {
    pub fn new(name: impl Into<SharedString>, index: usize, count: usize) -> Self {
        Self {
            name: name.into(),
            index,
            count,
            selected: false,
        }
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    /// The 1-based position a person reads ("3 / 12"), clamped into the set. Display only:
    /// AccessKit takes the 0-based [`Self::a11y_position`] and adds 1 itself.
    pub fn position(&self) -> usize {
        self.a11y_position() + 1
    }
    /// The value given to `aria_position_in_set`: the 0-based index, clamped into the set.
    /// accesskit_windows reports it to UIA as `PositionInSet = value + 1`.
    pub fn a11y_position(&self) -> usize {
        self.index.min(self.count.saturating_sub(1))
    }
    /// Role `ListItem`, the name, `aria_selected` and the position in set. UIA reads
    /// `SizeOfSet` from the list node only, so give the list [`list_role_sized`].
    pub fn apply<E: StatefulInteractiveElement>(self, el: E) -> E {
        let position = self.a11y_position();
        el.role(Role::ListItem)
            .aria_label(self.name)
            .aria_selected(self.selected)
            .aria_position_in_set(position)
            .aria_size_of_set(self.count)
    }
}

/// Role `List` with an accessible name (`변경된 파일`, `빠른 열기 결과`). Prefer
/// [`list_role_sized`] so each item reads "n of N".
pub fn list_role<E: StatefulInteractiveElement>(el: E, name: impl Into<SharedString>) -> E {
    el.role(Role::List).aria_label(name.into())
}

/// [`list_role`] plus the set size (the full list's length, not the visible window).
/// accesskit_windows reads an item's `SizeOfSet` from its container, so it goes here.
pub fn list_role_sized<E: StatefulInteractiveElement>(
    el: E,
    name: impl Into<SharedString>,
    count: usize,
) -> E {
    list_role(el, name).aria_size_of_set(count)
}

/// Role `ListItem` with name, selection and position (`index` is 0-based).
pub fn list_item_role<E: StatefulInteractiveElement>(
    el: E,
    name: impl Into<SharedString>,
    index: usize,
    count: usize,
    selected: bool,
) -> E {
    ListItemA11y::new(name, index, count)
        .selected(selected)
        .apply(el)
}
