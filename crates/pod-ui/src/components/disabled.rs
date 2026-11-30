//! Disabled semantics on a pod-ui control's accessibility node (UIA `IsEnabled = False`).
//!
//! GPUI's `Div` has no `aria_disabled` setter, so a disabled `ActionButton`, `IconButton`,
//! badge button or segment would reach Narrator as one that accepts input. [`A11yDisabled`]
//! wraps the control's root element without adding a layout node, a focus stop or an
//! accessibility node; it only marks the node the control writes as disabled. It is the
//! pod-ui twin of the toolkit's private `gpui_base::a11y_disabled`.
//!
//! [`SegmentedControl`](super::SegmentedControl) applies it to its own segments. Controls
//! that return their root (`ActionButton::render`, `IconButton::render`,
//! `Badge::render_button`, [`button`](super::button)) keep returning `Stateful<Div>`, so the
//! host ends the chain with `.a11y_disabled(state == ControlState::Disabled)`.
use gpui_kit::*;

/// A control's root element whose accessibility node may be marked disabled.
pub struct A11yDisabled<E> {
    inner: E,
    disabled: bool,
}

/// Marks a control's accessibility node disabled while `disabled` is true.
/// Call it last in the builder chain.
pub trait A11yDisabledExt: Sized {
    fn a11y_disabled(self, disabled: bool) -> A11yDisabled<Self>;
}
impl<E: Element + InteractiveElement> A11yDisabledExt for E {
    fn a11y_disabled(self, disabled: bool) -> A11yDisabled<Self> {
        A11yDisabled {
            inner: self,
            disabled,
        }
    }
}

impl<E> A11yDisabled<E> {
    /// Whether the node is written as disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }
}

impl<E: Element> IntoElement for A11yDisabled<E> {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl<E: InteractiveElement> InteractiveElement for A11yDisabled<E> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.inner.interactivity()
    }
}

impl<E: Element> Element for A11yDisabled<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.inner.id()
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.inner.source_location()
    }
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.inner.request_layout(id, inspector, window, cx)
    }
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.inner
            .prepaint(id, inspector, bounds, layout, window, cx)
    }
    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner
            .paint(id, inspector, bounds, layout, prepaint, window, cx)
    }
    fn a11y_role(&self) -> Option<Role> {
        self.inner.a11y_role()
    }
    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.inner.write_a11y_info(node);
        if self.disabled {
            node.set_disabled();
        }
    }
    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        self.inner.a11y_synthetic_children(prepaint, builder);
    }
}
