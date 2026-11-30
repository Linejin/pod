//! `ActionButton` / `IconButton` in a real GPUI test window (headless), W5-E7R2-01/02:
//! one Enter, one Space or one click runs the action exactly once (UIA Invoke is GPUI's
//! synthetic click at the node's centre, the click path), Enter/Space never reach an
//! ancestor's key handler, and a disabled button is skipped by Tab, even when the host
//! tracks a focus handle on it.
#![recursion_limit = "512"]

use ::gpui::{TestAppContext, VisualTestContext};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pod_ui::{ActionButton, ControlState, Icon, IconButton, Mode};
use std::cell::Cell;
use std::rc::Rc;
// GPUI's glob exports its own `test` attribute; these are plain Rust tests.
use core::prelude::v1::test;

/// Tab order: action, icon(disabled), icon, action(disabled, host handle), last.
const BUTTONS: usize = 5;
const ICON: usize = 2;
const LAST: usize = 4;

struct Host {
    hits: Rc<[Cell<u32>; BUTTONS]>,
    parent_keys: Rc<Cell<u32>>,
    disabled_focus: FocusHandle,
    /// Render b1 and b3 (the disabled ones); without them Tab order is b0, b2, b4.
    with_disabled: bool,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let hit = |i: usize| {
            let hits = self.hits.clone();
            move |_: &mut Window, _: &mut App| hits[i].set(hits[i].get() + 1)
        };
        let parent = self.parent_keys.clone();
        let with_disabled = self.with_disabled;
        div()
            .id("host")
            .size_full()
            .p(px(8.))
            .flex()
            .gap(px(8.))
            .on_key_down(move |e, _, _| {
                if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                    parent.set(parent.get() + 1);
                }
            })
            .child(
                ActionButton::primary("b0", "저장")
                    .render(Mode::Dark, hit(0))
                    .debug_selector(|| "b0".into()),
            )
            .when(with_disabled, |d| {
                d.child(
                    IconButton::new("b1", Icon::Minus, "줄이기")
                        .state(ControlState::Disabled)
                        .render(Mode::Dark, hit(1)),
                )
            })
            .child(
                IconButton::new("b2", Icon::Plus, "늘리기")
                    .render(Mode::Dark, hit(ICON))
                    .debug_selector(|| "b2".into()),
            )
            .when(with_disabled, |d| {
                d.child(
                    ActionButton::danger("b3", "삭제")
                        .state(ControlState::Disabled)
                        .track_focus(&self.disabled_focus)
                        .render(Mode::Dark, hit(3)),
                )
            })
            .child(ActionButton::ghost("b4", "닫기").render(Mode::Dark, hit(LAST)))
    }
}

struct T {
    _app: TestAppContext,
    cx: VisualTestContext,
    hits: Rc<[Cell<u32>; BUTTONS]>,
    parent_keys: Rc<Cell<u32>>,
}

impl T {
    fn new(with_disabled: bool) -> Self {
        let mut app = TestAppContext::single();
        app.update(|cx| {
            gpui_kit::init(cx);
            pod_ui::apply_theme(Mode::Dark, true, cx);
        });
        let hits: Rc<[Cell<u32>; BUTTONS]> = Rc::new(Default::default());
        let parent_keys = Rc::new(Cell::new(0));
        let handle = app.add_window({
            let (hits, parent_keys) = (hits.clone(), parent_keys.clone());
            move |_, cx| Host {
                hits,
                parent_keys,
                // A host handle that is a Tab stop by itself.
                disabled_focus: cx.focus_handle().tab_stop(true),
                with_disabled,
            }
        });
        let mut cx = VisualTestContext::from_window(handle.into(), &app);
        cx.simulate_resize(size(px(800.), px(200.)));
        cx.update(|window, _| window.activate_window());
        let mut t = T {
            _app: app,
            cx,
            hits,
            parent_keys,
        };
        t.settle();
        t
    }

    fn settle(&mut self) {
        for _ in 0..2 {
            self.cx.run_until_parked();
            self.cx.update(|window, cx| {
                window.refresh();
                let _ = window.draw(cx);
            });
        }
    }

    fn hits(&self) -> [u32; BUTTONS] {
        std::array::from_fn(|i| self.hits[i].get())
    }

    fn tab(&mut self) {
        self.cx.update(|window, cx| window.focus_next(cx));
        self.settle();
    }

    /// One physical press: key-down then key-up, as the platform delivers it.
    fn press(&mut self, key: &'static str) {
        let keystroke = Keystroke::parse(key).unwrap();
        self.cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        self.cx.simulate_event(KeyUpEvent { keystroke });
        self.settle();
    }

    /// Which button Enter reaches now (the one whose count moves), if any.
    fn focused_button(&mut self) -> Option<usize> {
        let before = self.hits();
        self.press("enter");
        let after = self.hits();
        (0..BUTTONS).find(|&i| after[i] != before[i])
    }
}

#[test]
fn enter_space_and_click_each_activate_exactly_once() {
    let mut t = T::new(false);
    t.tab();
    t.press("enter");
    assert_eq!(t.hits(), [1, 0, 0, 0, 0], "one Enter, one activation");
    t.press("space");
    assert_eq!(t.hits(), [2, 0, 0, 0, 0], "one Space, one activation");

    t.tab();
    t.press("enter");
    assert_eq!(
        t.hits(),
        [2, 0, 1, 0, 0],
        "IconButton: one Enter, one activation"
    );
    t.press("space");
    assert_eq!(
        t.hits(),
        [2, 0, 2, 0, 0],
        "IconButton: one Space, one activation"
    );
    assert_eq!(t.parent_keys.get(), 0, "Enter/Space stay on the button");

    // Modified Enter is no activation (GPUI's keyboard click ignores it).
    t.press("ctrl-enter");
    assert_eq!(t.hits(), [2, 0, 2, 0, 0]);

    // A click (and UIA Invoke, which GPUI turns into a click at the node's centre).
    for selector in ["b0", "b2"] {
        let at =
            t.cx.debug_bounds(selector)
                .expect("button is painted")
                .center();
        t.cx.simulate_click(at, Modifiers::default());
        t.settle();
    }
    assert_eq!(t.hits(), [3, 0, 3, 0, 0], "one click, one activation");
}

#[test]
fn tab_skips_disabled_buttons() {
    let mut t = T::new(true);
    let mut order = Vec::new();
    for _ in 0..4 {
        t.tab();
        order.push(t.focused_button());
    }
    assert_eq!(
        order,
        [Some(0), Some(ICON), Some(LAST), Some(0)],
        "Tab visits only the enabled buttons and wraps"
    );
    assert_eq!(t.hits()[1] + t.hits()[3], 0, "disabled buttons never run");
}
