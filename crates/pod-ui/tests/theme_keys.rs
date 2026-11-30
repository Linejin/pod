//! `pod_ui::apply_theme` binds pod-ui's three modal keys (Tab, Shift+Tab,
//! Escape in `PodModal`) once, however often the theme is applied. Regression
//! (fx-app): every settings apply bound them again, so the keymap grew by
//! three bindings each time.

use ::gpui::TestAppContext;
use gpui_kit::*;
use pod_ui::Mode;
// GPUI's glob exports its own `test` attribute; this is a plain Rust test.
use core::prelude::v1::test;

fn modal_keys(cx: &App) -> Vec<String> {
    cx.key_bindings()
        .borrow()
        .bindings()
        .filter(|b| b.action().name().starts_with("pod_modal::"))
        .map(|b| b.action().name().to_string())
        .collect()
}

fn keymap_len(cx: &App) -> usize {
    cx.key_bindings().borrow().bindings().count()
}

#[test]
fn applying_the_theme_again_keeps_the_keymap() {
    let app = TestAppContext::single();
    app.update(|cx| {
        gpui_kit::init(cx);
        pod_ui::apply_theme(Mode::Dark, true, cx);
    });
    let (first, len) = app.update(|cx| (modal_keys(cx), keymap_len(cx)));
    assert_eq!(
        first,
        [
            "pod_modal::ModalNext",
            "pod_modal::ModalPrevious",
            "pod_modal::ModalClose"
        ]
    );
    for (mode, reduced) in [
        (Mode::Light, false),
        (Mode::Dark, true),
        (Mode::Dark, false),
    ] {
        app.update(|cx| pod_ui::apply_theme(mode, reduced, cx));
    }
    app.update(pod_ui::install_key_bindings);
    assert_eq!(app.update(|cx| modal_keys(cx)), first, "bound once");
    assert_eq!(
        app.update(|cx| keymap_len(cx)),
        len,
        "the keymap does not grow"
    );
}

/// B24 contrast gate (docs/10 §D5.2): every built-in style × dark, light,
/// hc-dark, hc-light × every accent the style allows. Failures are fixed in the
/// theme (tools/themes/gen.py `FIXES` and its logged corrections), never waived here.
///
/// - Text, accent and status foregrounds: 4.5:1 on canvas, chrome, surface,
///   raised, overlay, hover, selected and pressed. The button label
///   (`action.primary.fg`): 4.5:1 on the rest, hover and pressed fills.
/// - `border.control` and `focus.ring`: 3:1 on the same eight backgrounds.
/// - ANSI 1–6 and 9–14 of the VT palette: 4.5:1 on `terminal.bg`.
/// - `action.primary.bg`: 3:1 on canvas, chrome, surface, raised and overlay.
///   The hover, selected and pressed row fills are not gated for the primary
///   fill: no primary button is painted on a row state, and the label stays
///   gated at 4.5:1 on all three button fills. The button's own hover/pressed
///   fills are transient states of a control whose rest fill passes.
#[test]
fn b24_contrast_gate_every_builtin_style_mode_and_accent() {
    use pod_ui::themes::{
        ACCENTS, BUTTON_GROUNDS, GATE_BACKGROUNDS, ThemeRegistry, contrast_failures, contrast_pairs,
    };
    let reg = ThemeRegistry::builtin();
    let (mut failures, mut palettes, mut pairs) = (Vec::new(), 0, 0);
    for s in &reg.styles {
        for p in ["dark", "light", "hc-dark", "hc-light"] {
            assert!(s.has_palette(p), "{}: generated {p} palette", s.id);
            let mut accents = vec![None];
            if s.accent_override && !p.starts_with("hc") {
                accents.extend(ACCENTS.iter().map(|(a, _)| Some(*a)));
            }
            for a in accents {
                let t = s.tokens(p, a).unwrap();
                let label = format!(
                    "{}/{p}{}",
                    s.id,
                    a.map(|a| format!("+{a}")).unwrap_or_default()
                );
                pairs += contrast_pairs(&t).len();
                failures.extend(contrast_failures(&label, &t));
                // ANSI 1–6 and 9–14 on terminal.bg at 4.5:1 (G2 condition: program output on hanji).
                let mode = if p.ends_with("dark") {
                    Mode::Dark
                } else {
                    Mode::Light
                };
                let vt = pod_ui::terminal::TerminalPalette::from_tokens(&t, mode);
                pairs += pod_ui::terminal::ANSI_CHROMATIC.len();
                failures.extend(vt.ansi_contrast_failures(&label));
                palettes += 1;
            }
        }
    }
    println!("{palettes} palettes, {pairs} pairs checked");
    assert!(
        failures.is_empty(),
        "B24 contrast failures:\n{}",
        failures.join("\n")
    );

    // The gate covers what B24 names, not less.
    let t = reg.get("ink-seal").unwrap().tokens("dark", None).unwrap();
    let gated = contrast_pairs(&t);
    let has = |f: &str, b: &str, min: f64| gated.iter().any(|p| p.0 == f && p.2 == b && p.4 == min);
    for b in GATE_BACKGROUNDS {
        for f in [
            "text.primary",
            "text.secondary",
            "text.muted",
            "accent.fg",
            "success.fg",
            "warning.fg",
            "danger.fg",
            "info.fg",
        ] {
            assert!(has(f, b, 4.5), "{f} on {b} gated at 4.5");
        }
        assert!(has("border.control", b, 3.), "border.control on {b}");
        assert!(has("focus.ring", b, 3.), "focus.ring on {b}");
    }
    for (i, b) in GATE_BACKGROUNDS.iter().enumerate() {
        assert_eq!(
            has("action.primary.bg", b, 3.),
            i < BUTTON_GROUNDS,
            "primary fill on {b}"
        );
    }
    for b in [
        "action.primary.bg",
        "action.primary.hover",
        "action.primary.pressed",
    ] {
        assert!(has("action.primary.fg", b, 4.5), "button label on {b}");
    }
}

/// W4: `ink-seal` (19) is the built-in default; `quiet` (04) and every earlier preset stay selectable.
#[test]
fn ink_seal_is_the_default_and_quiet_is_kept() {
    use pod_ui::themes::{Active, DEFAULT_STYLE, PRESETS, ThemeChoice, ThemeRegistry};
    assert_eq!(DEFAULT_STYLE, "ink-seal");
    let reg = ThemeRegistry::builtin();
    let never_chosen = Active::new(&reg, &ThemeChoice::default());
    assert_eq!(
        never_chosen.spec.id, "ink-seal",
        "an empty choice resolves to the default"
    );
    assert_eq!(
        never_chosen.light.bg_chrome, never_chosen.light.bg_surface,
        "hanji chrome = surface (W3 round 2)"
    );
    assert_eq!(never_chosen.metrics.density.ui_font, 14.);
    let quiet = Active::new(
        &reg,
        &ThemeChoice {
            style: "quiet".into(),
            ..Default::default()
        },
    );
    assert_eq!(quiet.spec.id, "quiet", "an explicit choice is kept");
    assert_eq!(quiet.dark.bg_canvas, 0x16181C);
    assert_eq!(PRESETS[3].style, "quiet");
    assert_eq!((PRESETS[18].number, PRESETS[18].style), ("19", "ink-seal"));
}

/// The seal (attention role) reads in every built-in style and mode: the glyph on the fill
/// at 4.5:1, the fill on every background at 3:1 (a non-text mark).
#[test]
fn seal_role_reads_everywhere() {
    use pod_ui::themes::ThemeRegistry;
    use pod_ui::tokens::contrast;
    for s in &ThemeRegistry::builtin().styles {
        for p in ["dark", "light", "hc-dark", "hc-light"] {
            let t = s.tokens(p, None).unwrap();
            let seal = t.seal();
            assert!(
                contrast(seal.glyph, seal.fill) >= 4.5,
                "{}/{p} seal glyph",
                s.id
            );
            for bg in [
                t.bg_canvas,
                t.bg_chrome,
                t.bg_surface,
                t.bg_raised,
                t.bg_overlay,
                t.bg_hover,
                t.bg_selected,
                t.bg_pressed,
            ] {
                assert!(
                    contrast(seal.fill, bg) >= 3.,
                    "{}/{p} seal fill on #{bg:06X}",
                    s.id
                );
            }
            assert_eq!(t.status_fg(pod_ui::StatusEmphasis::Attention), seal.fill);
        }
    }
}
