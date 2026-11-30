use super::buttons::button_text;
use super::*;
use crate::Tone;
use gpui_kit::{
    Element as _, InteractiveElement as _, IntoElement, Role, StatefulInteractiveElement as _, div,
};
// GPUI's glob exports its own `test` attribute; these are plain Rust tests.
use core::prelude::v1::test;
#[test]
fn keep_all_breaks_only_between_words() {
    assert_eq!(
        keep_all_words("대기열에서 카드를 고르면  그 터미널이 여기에 열립니다"),
        [
            "대기열에서",
            "카드를",
            "고르면",
            "그",
            "터미널이",
            "여기에",
            "열립니다"
        ]
    );
    assert!(keep_all_words("   ").is_empty());
}
#[test]
fn banner_wraps_between_words_only() {
    assert_eq!(
        keep_all_words("작업 폴더가 없습니다"),
        ["작업", "폴더가", "없습니다"]
    );
    assert!(
        keep_all_words("작업 폴더가 없습니다")
            .into_iter()
            .all(keep_all_unbreakable)
    );
    assert!(
        keep_all_words("Review failed: worktree missing")
            .into_iter()
            .all(keep_all_unbreakable)
    );
    // A long path may break so the banner never overflows.
    assert!(!keep_all_unbreakable(
        "C:/Users/me/AppData/Roaming/Pod/themes/broken.json"
    ));
}
#[test]
fn busy_button_shows_korean_not_english() {
    assert_eq!(
        button_text("승인".into(), &ControlState::Loading).as_ref(),
        "처리 중…"
    );
    assert_eq!(
        button_text("승인".into(), &ControlState::Ready).as_ref(),
        "승인"
    );
}
#[test]
fn icons_parse_and_follow_the_style_stroke() {
    for i in Icon::ALL {
        let svg = std::str::from_utf8(i.source()).unwrap();
        assert!(
            svg.contains("<svg") && svg.contains("stroke-width=\"2\""),
            "{}",
            i.name()
        );
        assert!(
            !svg.contains("<script") && !svg.contains("href"),
            "{}",
            i.name()
        );
    }
    let thin = std::str::from_utf8(icons::stroked_for_test(Icon::X, 1.5)).unwrap();
    assert!(thin.contains("stroke-width=\"1.5\""));
    assert!(
        std::ptr::eq(
            icons::stroked_for_test(Icon::X, 1.5),
            icons::stroked_for_test(Icon::X, 1.5)
        ),
        "cached"
    );
    assert!(
        std::ptr::eq(icons::stroked_for_test(Icon::X, 2.), Icon::X.source()),
        "2px is the source"
    );
}
#[test]
fn nested_focus_round_trip_and_keyboard_wrap() {
    let mut stack = FocusStack::default();
    stack.enter("terminal");
    stack.enter("palette-query");
    assert_eq!(stack.leave(), Some("palette-query"));
    assert_eq!(stack.leave(), Some("terminal"));
    assert_eq!(stack.leave(), None);
    assert_eq!(next_focus(Some(2), 3, false), 0);
    assert_eq!(next_focus(Some(0), 3, true), 2);
    assert_eq!(next_focus(None, 3, false), 0);
    assert_eq!(next_focus(None, 3, true), 2);
}
#[test]
fn toast_pause_and_persistent_attention() {
    assert!(toast_timeout(Tone::Warning, false, false).is_none());
    assert!(toast_timeout(Tone::Danger, false, false).is_none());
    assert!(toast_timeout(Tone::Success, true, false).is_none());
    assert!(toast_timeout(Tone::Info, false, true).is_none());
    assert_eq!(
        toast_timeout(Tone::Success, false, false)
            .unwrap()
            .as_secs(),
        5
    );
}
#[test]
fn three_button_kinds_and_tones_map_onto_them() {
    assert_eq!(ButtonKind::ALL.len(), 3);
    assert_eq!(ButtonKind::from_tone(Tone::Danger), ButtonKind::Danger);
    assert_eq!(ButtonKind::from_tone(Tone::Success), ButtonKind::Primary);
    assert_eq!(ButtonKind::from_tone(Tone::Info), ButtonKind::Primary);
    for tone in [Tone::Warning, Tone::Secondary, Tone::Muted] {
        assert_eq!(ButtonKind::from_tone(tone), ButtonKind::Ghost);
    }
    for mode in [crate::Mode::Dark, crate::Mode::Light] {
        let t = crate::Tokens::for_mode(mode);
        // Only primary has a resting face; ghost and danger are text until hovered.
        assert!(ButtonKind::Primary.colors(&t).1.is_some());
        assert!(ButtonKind::Ghost.colors(&t).1.is_none());
        assert!(ButtonKind::Danger.colors(&t).1.is_none());
        assert_eq!(ButtonKind::Danger.colors(&t).0, t.seal().fill);
    }
    assert!(ButtonSize::Compact.height() < ButtonSize::Default.height());
    assert!(ControlState::Error("x".into()).interactive());
    assert_eq!(ControlState::Error("x".into()).error(), Some("x"));
    assert!(!ControlState::Loading.interactive());
}
#[test]
fn segment_keys_skip_disabled_and_stop_at_the_ends() {
    let on = [true, false, true, true];
    assert_eq!(segment_step(0, &on, "right"), Some(2));
    assert_eq!(segment_step(2, &on, "left"), Some(0));
    assert_eq!(segment_step(3, &on, "right"), None);
    assert_eq!(segment_step(0, &on, "left"), None);
    assert_eq!(segment_step(2, &on, "home"), Some(0));
    assert_eq!(segment_step(0, &on, "end"), Some(3));
    assert_eq!(segment_step(0, &on, "a"), None);
    assert_eq!(segment_step(0, &[], "right"), None);
}
#[test]
fn counts_cap_visually_only() {
    assert_eq!(count_text(7), "7");
    assert_eq!(count_text(100), "99+");
    let b = Badge::new("gate", "Gate").count(120);
    assert_eq!(b.label.as_ref(), "Gate");
    for mode in [crate::Mode::Dark, crate::Mode::Light] {
        let t = crate::Tokens::for_mode(mode);
        let (fg, bg) = badge_colors(crate::StatusEmphasis::Attention, &t);
        assert_eq!((fg, bg), (t.seal().glyph, Some(t.seal().fill)));
        assert_eq!(badge_colors(crate::StatusEmphasis::Settled, &t).1, None);
    }
}
#[test]
fn icon_only_rows_move_the_word_into_the_name_except_attention() {
    use pod_status::AgentState as S;
    let working = crate::StatusBadge::fixture(S::Working);
    let error = crate::StatusBadge::fixture(S::Error);
    assert_eq!(
        tree_row_name("Worker 0", Some(&working), TrailingStatus::IconOnly),
        "Worker 0, 작업 중"
    );
    assert_eq!(
        tree_row_name("Worker 0", Some(&working), TrailingStatus::Word),
        "Worker 0"
    );
    assert_eq!(
        tree_row_name("Worker 3", Some(&error), TrailingStatus::IconOnly),
        "Worker 3",
        "the seal keeps its visible word"
    );
    assert_eq!(tree_row_name("x", None, TrailingStatus::IconOnly), "x");
}
#[test]
fn list_items_expose_position_and_selection() {
    let item = crate::ListItemA11y::new("src/main.rs", 0, 3).selected(true);
    assert_eq!(item.position(), 1);
    assert!(item.selected);
    assert_eq!(crate::ListItemA11y::new("x", 5, 3).position(), 3, "clamped");
    assert_eq!(crate::ListItemA11y::new("x", 0, 0).position(), 1);
}
/// The accessibility node an element writes (what AccessKit hands to UIA).
fn node_of(element: impl IntoElement) -> gpui_kit::accesskit::Node {
    let element = element.into_element();
    let mut node = gpui_kit::accesskit::Node::new(element.a11y_role().unwrap_or(Role::Unknown));
    element.write_a11y_info(&mut node);
    node
}
#[test]
fn list_nodes_carry_a_zero_based_position_and_the_size_on_the_list() {
    // accesskit_windows reports PositionInSet = value + 1 and reads SizeOfSet from the
    // container, so the first item must write 0 and the list must carry the size.
    let first = node_of(crate::list_item_role(div().id("a"), "a", 0, 3, true));
    assert_eq!(first.position_in_set(), Some(0), "UIA reads 1 of 3");
    let last = node_of(crate::list_item_role(div().id("c"), "c", 2, 3, false));
    assert_eq!(last.position_in_set(), Some(2), "UIA reads 3 of 3");
    let list = node_of(crate::list_role_sized(div().id("l"), "변경된 파일", 3));
    assert_eq!(list.role(), Role::List);
    assert_eq!(list.size_of_set(), Some(3));
    assert_eq!(
        crate::ListItemA11y::new("x", 7, 3).a11y_position(),
        2,
        "clamped"
    );
}
#[test]
fn legacy_tones_keep_their_button_kind() {
    // Pinned: pod-app's main actions (머신 추가, a2a 검토/보내기/작업 계속) pass Tone::Info
    // and must keep the primary face; Success is the other primary tone.
    let expected = [
        (Tone::Danger, ButtonKind::Danger),
        (Tone::Success, ButtonKind::Primary),
        (Tone::Info, ButtonKind::Primary),
        (Tone::Warning, ButtonKind::Ghost),
        (Tone::Secondary, ButtonKind::Ghost),
        (Tone::Muted, ButtonKind::Ghost),
    ];
    for (tone, kind) in expected {
        assert_eq!(ButtonKind::from_tone(tone), kind, "{tone:?}");
    }
}
#[test]
fn a11y_disabled_marks_only_the_flagged_node() {
    use crate::A11yDisabledExt as _;
    let on = node_of(div().id("b").role(Role::Button).a11y_disabled(true));
    assert_eq!(on.role(), Role::Button);
    assert!(on.is_disabled());
    let off = node_of(div().id("b").role(Role::Button).a11y_disabled(false));
    assert!(!off.is_disabled());
}
#[test]
fn a_hovered_segment_never_looks_more_selected_than_the_selection() {
    use crate::tokens::contrast;
    let reg = crate::themes::ThemeRegistry::builtin();
    for style in &reg.styles {
        for palette in style.colors.keys() {
            let t = style.tokens(palette, None).unwrap();
            if let Some(face) = super::segmented::pointer_face(&t) {
                let span = contrast(face, t.bg_raised);
                assert!(
                    span > contrast(t.bg_canvas, t.bg_raised) && span > contrast(face, t.bg_canvas),
                    "{}/{palette}: the pointer face sinks below the track",
                    style.id
                );
            }
        }
    }
    // ink-seal: light sinks into bg.pressed; in dark bg.pressed would outshine the
    // selected face, so the pointer shows as the text change only.
    let ink = reg.get("ink-seal").unwrap();
    assert!(super::segmented::pointer_face(&ink.tokens("light", None).unwrap()).is_some());
    assert!(super::segmented::pointer_face(&ink.tokens("dark", None).unwrap()).is_none());
}
#[test]
fn a_disabled_button_is_no_focus_target_and_reads_disabled() {
    // W5-E7R2-02: GPUI's tab_index(-1) still made a Tab stop; a disabled button now has no
    // focus at all (no UIA Focus action) and, with the host's a11y_disabled, IsEnabled=False.
    use crate::A11yDisabledExt as _;
    use gpui_kit::accesskit::Action;
    let noop = |_: &mut gpui_kit::Window, _: &mut gpui_kit::App| {};
    for state in [ControlState::Ready, ControlState::Disabled] {
        let off = state == ControlState::Disabled;
        let nodes = [
            node_of(
                ActionButton::primary("a", "저장")
                    .state(state.clone())
                    .render(crate::Mode::Dark, noop)
                    .a11y_disabled(off),
            ),
            node_of(
                IconButton::new("i", Icon::Plus, "늘리기")
                    .state(state.clone())
                    .render(crate::Mode::Dark, noop)
                    .a11y_disabled(off),
            ),
        ];
        for node in nodes {
            assert_eq!(node.role(), Role::Button);
            assert_eq!(node.supports_action(Action::Focus), !off, "{state:?}");
            assert_eq!(node.is_disabled(), off, "{state:?}");
        }
    }
}
#[test]
fn loading_keeps_the_tab_stop_disabled_drops_it() {
    assert!(ControlState::Loading.focusable());
    assert!(!ControlState::Loading.interactive());
    assert!(ControlState::Error("x".into()).focusable());
    assert!(!ControlState::Disabled.focusable());
}
#[test]
fn list_selection_survives_refresh_and_ime_never_executes() {
    let mut list = ListSelection::default();
    list.replace(vec!["a".into(), "b".into()]);
    list.navigate(false);
    assert_eq!(list.selected.as_deref(), Some("b"));
    list.replace(vec!["b".into(), "c".into()]);
    assert_eq!(list.selected.as_deref(), Some("b"));
    assert_eq!(list.activation(true, &ControlState::Ready), None);
    assert_eq!(list.activation(false, &ControlState::Loading), None);
    assert_eq!(list.activation(false, &ControlState::Ready), Some("b"));
}
