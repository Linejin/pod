//! List roles (B25): a named list and its items with selection and position, so UIA shows
//! the list structure and the current item (review file list, quick open results).
//! The helpers only add accessibility; the host keeps its own layout and keyboard model.
use gpui_kit::*;

/// What one list item exposes: name, 1-based position of `count`, selection.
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
    /// UIA `PositionInSet` (1-based, clamped into the set).
    pub fn position(&self) -> usize {
        (self.index + 1).min(self.count.max(1))
    }
    /// Role `ListItem`, the name, `aria_selected` and position/size of set.
    pub fn apply<E: StatefulInteractiveElement>(self, el: E) -> E {
        let position = self.position();
        el.role(Role::ListItem)
            .aria_label(self.name)
            .aria_selected(self.selected)
            .aria_position_in_set(position)
            .aria_size_of_set(self.count)
    }
}

/// Role `List` with an accessible name (`변경된 파일`, `빠른 열기 결과`).
pub fn list_role<E: StatefulInteractiveElement>(el: E, name: impl Into<SharedString>) -> E {
    el.role(Role::List).aria_label(name.into())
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
