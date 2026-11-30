//! Rendering of the modal overlays: quick open, go to line, rename and its
//! preview, disk diff, the tree's new-entry and rename inputs, and the
//! confirm prompts (unsaved close, delete).

use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lsp_types as lt;
use pod_ui::{Tokens, tokens::color as tc};

use crate::lsp::store::apply_edits;
use crate::text;
use crate::ui::strings as txt;
use crate::uri::path_key;

use super::{EditorWorkspace, Overlay, rel_of};

impl EditorWorkspace {
    pub(super) fn render_overlay(
        &mut self,
        t: Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let mode = self.mode;
        let frame = |title: &str| {
            div()
                .w(px(480.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(12.))
                .bg(tc(t.bg_raised))
                .border_1()
                .border_color(tc(t.border_subtle))
                .rounded(px(12.))
                .shadow(pod_ui::tokens::elevation(2, mode))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tc(t.text_primary))
                        .child(title.to_string()),
                )
        };
        let esc = cx.listener(|this, e: &KeyDownEvent, w, cx| {
            if e.keystroke.key == "escape" {
                cx.stop_propagation();
                this.close_overlay(w, cx);
            }
        });
        let button = |id: &'static str, label: &'static str, primary: bool, danger: bool| {
            overlay_button(id, label, primary, danger, t, mode)
        };
        let err_line = |e: &Option<String>| {
            e.clone().map(|e| {
                div()
                    .text_size(px(12.))
                    .text_color(tc(t.danger_fg))
                    .child(e)
            })
        };
        let el = match &self.overlay {
            Overlay::None => return None,
            Overlay::ConfirmClose { dirty, close, .. } => {
                let many = close.len() > 1;
                let body = if many {
                    txt::unsaved_many_body(close.len(), dirty.len())
                } else {
                    txt::unsaved_body(&rel_of(&self.root, &dirty[0]))
                };
                let files: Vec<String> = if many {
                    dirty.iter().map(|p| rel_of(&self.root, p)).collect()
                } else {
                    vec![]
                };
                let keys =
                    cx.listener(
                        |this, e: &KeyDownEvent, w, cx| match e.keystroke.key.as_str() {
                            "escape" => {
                                cx.stop_propagation();
                                this.resolve_close(None, w, cx);
                            }
                            "enter" if this.prompt_focus.is_focused(w) => {
                                cx.stop_propagation();
                                this.resolve_close(Some(true), w, cx);
                            }
                            _ => {}
                        },
                    );
                frame(txt::UNSAVED_TITLE)
                    .id("confirm-close")
                    .track_focus(&self.prompt_focus)
                    .role(Role::AlertDialog)
                    .aria_label(txt::UNSAVED_TITLE)
                    .capture_key_down(keys)
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(tc(t.text_secondary))
                            .child(body),
                    )
                    .when(!files.is_empty(), |d| {
                        d.child(
                            div()
                                .id("confirm-close-files")
                                .role(Role::List)
                                .aria_label(txt::UNSAVED_TITLE)
                                .max_h(px(160.))
                                .overflow_y_scroll()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .children(files.into_iter().enumerate().map(|(i, f)| {
                                    div()
                                        .id(("confirm-close-file", i))
                                        .role(Role::ListItem)
                                        .aria_label(f.clone())
                                        .text_size(px(12.))
                                        .font_family("Cascadia Mono")
                                        .text_color(tc(t.text_primary))
                                        .child(f)
                                })),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(button("close-cancel", txt::CANCEL, false, false).on_click(
                                cx.listener(|this, _, w, cx| this.resolve_close(None, w, cx)),
                            ))
                            .child(
                                button("close-discard", txt::CLOSE_WITHOUT_SAVING, false, false)
                                    .on_click(cx.listener(|this, _, w, cx| {
                                        this.resolve_close(Some(false), w, cx)
                                    })),
                            )
                            .child(
                                button(
                                    "close-save",
                                    if many {
                                        txt::SAVE_ALL_AND_CLOSE
                                    } else {
                                        txt::SAVE_AND_CLOSE
                                    },
                                    true,
                                    false,
                                )
                                .on_click(cx.listener(
                                    |this, _, w, cx| this.resolve_close(Some(true), w, cx),
                                )),
                            ),
                    )
                    .into_any_element()
            }
            Overlay::NewEntry {
                parent,
                folder,
                input,
                error,
            } => {
                let rel = rel_of(&self.root, parent);
                let title = format!(
                    "{} · {}",
                    if *folder {
                        txt::NEW_FOLDER_TITLE
                    } else {
                        txt::NEW_FILE_TITLE
                    },
                    if rel.is_empty() {
                        "/".to_string()
                    } else {
                        format!("{rel}/")
                    }
                );
                frame(&title)
                    .capture_key_down(esc)
                    .child(Input::new(input))
                    .children(err_line(error))
                    .child(hint(t, txt::ENTER_CREATE))
                    .into_any_element()
            }
            Overlay::RenameEntry { path, input, error } => {
                let title = format!("{} · {}", txt::RENAME_TITLE, rel_of(&self.root, path));
                frame(&title)
                    .capture_key_down(esc)
                    .child(Input::new(input))
                    .children(err_line(error))
                    .child(hint(t, txt::ENTER_RENAME))
                    .into_any_element()
            }
            Overlay::ConfirmDelete(path) => {
                let rel = rel_of(&self.root, path);
                let keys =
                    cx.listener(
                        |this, e: &KeyDownEvent, w, cx| match e.keystroke.key.as_str() {
                            "escape" => {
                                cx.stop_propagation();
                                this.close_overlay(w, cx);
                            }
                            "enter" if this.prompt_focus.is_focused(w) => {
                                cx.stop_propagation();
                                this.commit_delete(w, cx);
                            }
                            _ => {}
                        },
                    );
                frame(txt::DELETE_TITLE)
                    .id("confirm-delete")
                    .track_focus(&self.prompt_focus)
                    .role(Role::AlertDialog)
                    .aria_label(txt::DELETE_TITLE)
                    .capture_key_down(keys)
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(tc(t.text_secondary))
                            .child(txt::delete_body(&rel, path.is_dir())),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                button("delete-cancel", txt::CANCEL, false, false).on_click(
                                    cx.listener(|this, _, w, cx| this.close_overlay(w, cx)),
                                ),
                            )
                            .child(
                                button("delete-ok", txt::DELETE_CONFIRM, true, true).on_click(
                                    cx.listener(|this, _, w, cx| this.commit_delete(w, cx)),
                                ),
                            ),
                    )
                    .into_any_element()
            }
            Overlay::DiskDiff { rel, lines } => {
                let keys = cx.listener(|this, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.close_overlay(w, cx);
                    }
                });
                let mut list = div()
                    .id("disk-diff")
                    .max_h(px(420.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .font_family("Cascadia Mono")
                    .text_size(px(12.));
                if lines.is_empty() {
                    list = list.child(div().text_color(tc(t.text_muted)).child("차이가 없습니다"));
                }
                for (tag, line) in lines {
                    let (bg, fg) = match tag {
                        '-' => (Some(t.danger_bg), t.danger_fg),
                        '+' => (Some(t.success_bg), t.success_fg),
                        _ => (None, t.text_muted),
                    };
                    list = list.child(
                        div()
                            .px(px(4.))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_color(tc(fg))
                            .when_some(bg, |d, bg| d.bg(tc(bg)))
                            .child(format!("{tag} {line}")),
                    );
                }
                frame(&format!("디스크(-)와 내 변경(+) 비교 · {rel}"))
                    .id("disk-diff-dialog")
                    .w(px(720.))
                    .track_focus(&self.prompt_focus)
                    .role(Role::AlertDialog)
                    .capture_key_down(keys)
                    .child(list)
                    .child(
                        div().flex().justify_end().child(
                            button("disk-diff-close", "닫기 (Esc)", false, false)
                                .on_click(cx.listener(|this, _, w, cx| this.close_overlay(w, cx))),
                        ),
                    )
                    .into_any_element()
            }
            Overlay::QuickOpen(qo) => qo.clone().into_any_element(),
            Overlay::GotoLine(inp) => frame("줄로 이동 (Ctrl+G)")
                .capture_key_down(esc)
                .child(Input::new(inp))
                .child(hint(t, "Enter: 이동 · Esc: 닫기"))
                .into_any_element(),
            Overlay::Rename { input, .. } => frame("이름 바꾸기 (F2)")
                .capture_key_down(esc)
                .child(Input::new(input))
                .child(hint(t, "Enter: 미리 보기 · Esc: 취소"))
                .into_any_element(),
            Overlay::RenamePreview { new_name, edits } => {
                let total: usize = edits.iter().map(|f| f.edits.len()).sum();
                let root = self.root.clone();
                let mut list = div()
                    .id("rename-preview")
                    .max_h(px(320.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.));
                for f in edits {
                    let text = self
                        .buffers
                        .iter()
                        .find(|b| path_key(&b.path) == path_key(&f.path))
                        .map(|b| b.state.read(cx).value().to_string())
                        .or_else(|| text::load(&f.path).ok().map(|l| l.text))
                        .unwrap_or_default();
                    list = list.child(
                        div()
                            .pt(px(4.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tc(t.text_secondary))
                            .child(format!("{} · {}곳", rel_of(&root, &f.path), f.edits.len())),
                    );
                    for e in f.edits.iter().take(20) {
                        let line = text::line_of(&text, e.range.start.line).to_string();
                        let after = if e.range.start.line == e.range.end.line {
                            apply_edits(
                                &line,
                                &[lt::TextEdit {
                                    range: lt::Range::new(
                                        lt::Position::new(0, e.range.start.character),
                                        lt::Position::new(0, e.range.end.character),
                                    ),
                                    new_text: e.new_text.clone(),
                                }],
                            )
                        } else {
                            e.new_text.clone()
                        };
                        list = list.child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .text_size(px(12.))
                                .font_family("Cascadia Mono")
                                .child(
                                    div()
                                        .w(px(40.))
                                        .flex_none()
                                        .text_color(tc(t.text_muted))
                                        .child(format!("{}", e.range.start.line + 1)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_color(tc(t.text_primary))
                                        .child(format!("{} → {}", line.trim(), after.trim())),
                                ),
                        );
                    }
                }
                let enter =
                    cx.listener(
                        |this, e: &KeyDownEvent, w, cx| match e.keystroke.key.as_str() {
                            // The preview holds focus while shown (`prompt_focus`). Enter on
                            // the preview itself applies; on a focused button (B23) Enter is
                            // that button's own keyboard click.
                            "enter" if this.prompt_focus.is_focused(w) => {
                                cx.stop_propagation();
                                this.apply_rename(w, cx);
                            }
                            "escape" => {
                                cx.stop_propagation();
                                this.close_overlay(w, cx);
                            }
                            _ => {}
                        },
                    );
                let title = format!(
                    "이름 바꾸기 미리 보기: `{new_name}` · 파일 {}개 · {total}곳",
                    edits.len()
                );
                frame(&title)
                    .id("rename-preview-dialog")
                    .role(Role::Dialog)
                    .aria_label(title.clone())
                    .w(px(640.))
                    .capture_key_down(enter)
                    .child(list)
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            // B23: the overlay's own buttons (role, name, Tab stop, focus ring).
                            .child(
                                button("rename-cancel", "취소 (Esc)", false, false).on_click(
                                    cx.listener(|this, _, w, cx| this.close_overlay(w, cx)),
                                ),
                            )
                            .child(
                                button("rename-apply", "적용 (Enter)", true, false).on_click(
                                    cx.listener(|this, _, w, cx| this.apply_rename(w, cx)),
                                ),
                            ),
                    )
                    // Tab cycles 취소 / 적용 inside the preview and never reaches the code
                    // editor behind it (which keeps Tab for indenting).
                    .focus_trap("rename-preview-trap", &self.prompt_focus)
                    .into_any_element()
            }
        };
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .justify_center()
                .pt(px(48.))
                .when(matches!(self.overlay, Overlay::QuickOpen(_)), |d| {
                    d.px(px(8.)).pb(px(8.))
                })
                .child(
                    div()
                        .when(matches!(self.overlay, Overlay::QuickOpen(_)), |d| {
                            d.w_full()
                                .max_w(px(640.))
                                .min_w_0()
                                .h_full()
                                .max_h(px(480.))
                        })
                        .child(el),
                )
                .into_any_element(),
        )
    }
}

fn hint(t: Tokens, s: &'static str) -> impl IntoElement {
    div()
        .text_size(px(12.))
        .text_color(tc(t.text_muted))
        .child(s)
}

/// An overlay button (B23): role Button named by its label, a Tab stop with the focus
/// ring; Enter/Space arrive as GPUI's native keyboard click on the host's `on_click`.
fn overlay_button(
    id: &'static str,
    label: &'static str,
    primary: bool,
    danger: bool,
    t: Tokens,
    mode: pod_ui::Mode,
) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .role(Role::Button)
        .aria_label(label)
        .tab_index(0)
        .focus_visible(move |st| pod_ui::focus_style(st, mode))
        .px(px(12.))
        .h(px(28.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .cursor_pointer()
        .when(primary, |d| {
            d.bg(tc(if danger {
                t.danger_fg
            } else {
                t.action_primary_bg
            }))
            .text_color(tc(t.action_primary_fg))
        })
        .when(!primary, |d| {
            d.border_1()
                .border_color(tc(t.border_control))
                .text_color(tc(t.text_primary))
                .hover(|d| d.bg(tc(t.bg_hover)))
        })
        .child(label)
}

#[cfg(test)]
mod b23_tests {
    //! B23 (W7): the rename preview's 취소 (Esc) / 적용 (Enter) are keyboard buttons, and
    //! Enter applies only while focus is on the editor itself.
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use ::gpui::{TestAppContext, TestDispatcher, VisualTestContext};
    use gpui_kit::*;
    use lsp_types as lt;

    use super::super::{EditorWorkspace, Overlay};
    use crate::lsp::store::FileEdit;

    thread_local! {
        static TEXT_SYSTEM: Arc<dyn PlatformTextSystem> =
            gpui_kit::platform::current_platform(false).text_system();
    }

    struct Harness {
        app: TestAppContext,
        cx: VisualTestContext,
        ed: Entity<EditorWorkspace>,
    }

    impl Harness {
        fn new(root: &Path) -> Self {
            let app = TestAppContext::build_with_text_system(
                TestDispatcher::new(0),
                Some("rename_overlay"),
                TEXT_SYSTEM.with(Arc::clone),
            );
            app.update(|cx| {
                gpui_kit::init(cx);
                pod_ui::apply_theme(pod_ui::Mode::Dark, true, cx);
                crate::init(cx);
            });
            let slot = RefCell::new(None);
            let mut app = app;
            let root = root.to_path_buf();
            let handle = app.add_window(|window, cx| {
                let ed = cx.new(|cx| EditorWorkspace::new(root, pod_ui::Mode::Dark, window, cx));
                ed.update(cx, |e, cx| {
                    e.lsp().clone().update(cx, |s, cx| s.set_enabled(false, cx))
                });
                *slot.borrow_mut() = Some(ed.clone());
                gpui_kit::base::Root::new(ed, window, cx)
            });
            let ed = slot.into_inner().expect("editor built");
            let mut cx = VisualTestContext::from_window(handle.into(), &app);
            cx.update(|window, _| window.activate_window());
            Harness { app, cx, ed }
        }

        fn with<R>(
            &mut self,
            f: impl FnOnce(&mut EditorWorkspace, &mut Window, &mut Context<EditorWorkspace>) -> R,
        ) -> R {
            let ed = self.ed.clone();
            let r = self
                .cx
                .update(|window, cx| ed.update(cx, |e, cx| f(e, window, cx)));
            self.settle();
            r
        }

        fn settle(&mut self) {
            for _ in 0..2 {
                self.cx.run_until_parked();
                self.cx.update(|window, cx| {
                    window.refresh();
                    let _ = window.draw(cx);
                });
            }
            self.cx.run_until_parked();
        }

        /// A full key press (down, then up): GPUI clicks a focused button on the key-up
        /// of Enter/Space.
        fn press(&mut self, key: &'static str) {
            let keystroke = Keystroke::parse(key).expect("key");
            self.cx.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            self.cx.simulate_event(KeyUpEvent { keystroke });
            self.settle();
        }

        fn text(&mut self) -> String {
            let ed = self.ed.clone();
            self.cx.update(|_, cx| {
                ed.read(cx)
                    .active_editor()
                    .map(|s| s.read(cx).value().to_string())
                    .unwrap_or_default()
            })
        }

        fn reset_text(&mut self) {
            self.with(|e, w, cx| {
                let st = e.active_editor().expect("editor");
                st.update(cx, |s, cx| s.set_value("foo bar\n", w, cx));
            });
        }

        fn open_preview(&mut self, path: &Path) {
            let path = path.to_path_buf();
            // The same entry the LSP rename takes once the server answers.
            self.with(move |e, w, cx| {
                let edits = vec![FileEdit {
                    path,
                    edits: vec![lt::TextEdit {
                        range: lt::Range::new(lt::Position::new(0, 0), lt::Position::new(0, 3)),
                        new_text: "baz".into(),
                    }],
                }];
                e.show_rename_preview("baz".into(), edits, w, cx);
            });
        }

        fn previewing(&mut self) -> bool {
            let ed = self.ed.clone();
            self.cx
                .update(|_, cx| matches!(ed.read(cx).overlay, Overlay::RenamePreview { .. }))
        }

        /// Focus a button with a press released elsewhere (focus, no click).
        fn press_focus(&mut self, selector: &'static str) -> FocusHandle {
            let b = self.cx.debug_bounds(selector).expect("painted button");
            self.cx
                .simulate_mouse_down(b.center(), MouseButton::Left, Modifiers::none());
            self.cx
                .simulate_mouse_up(point(px(1.), px(1.)), MouseButton::Left, Modifiers::none());
            self.settle();
            self.focused().expect("the button takes focus")
        }

        /// Focus is on the active code editor.
        fn editor_focused(&mut self) -> bool {
            let ed = self.ed.clone();
            self.cx.update(|window, cx| {
                ed.read(cx)
                    .active_editor()
                    .is_some_and(|s| s.read(cx).focus_handle(cx).contains_focused(window, cx))
            })
        }

        fn focused(&mut self) -> Option<FocusHandle> {
            self.cx.update(|window, cx| window.focused(cx))
        }
    }

    impl Drop for Harness {
        fn drop(&mut self) {
            let ed = self.ed.clone();
            self.cx
                .update(|_, cx| ed.update(cx, |e, cx| e.shutdown(cx)))
                .detach();
            self.cx.run_until_parked();
            self.app.update(|cx| cx.quit());
            self.app.run_until_parked();
        }
    }

    fn worktree() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().expect("temp");
        let root = dir.path().join("wt");
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("a.txt");
        std::fs::write(&file, "foo bar\n").unwrap();
        (dir, root, file)
    }

    /// The node UIA reads for an overlay button: role Button, named by its label.
    #[core::prelude::v1::test]
    fn overlay_button_is_a_named_button() {
        let t = pod_ui::Tokens::for_mode(pod_ui::Mode::Dark);
        let el = super::overlay_button(
            "rename-cancel",
            "취소 (Esc)",
            false,
            false,
            t,
            pod_ui::Mode::Dark,
        )
        .into_element();
        let mut node = gpui_kit::accesskit::Node::new(el.a11y_role().unwrap_or(Role::Unknown));
        el.write_a11y_info(&mut node);
        assert_eq!(node.role(), Role::Button);
        assert_eq!(node.label(), Some("취소 (Esc)"));
    }

    #[cfg(debug_assertions)]
    #[core::prelude::v1::test]
    fn rename_preview_buttons_take_the_keyboard() {
        let (_dir, root, file) = worktree();
        let mut h = Harness::new(&root);
        h.with(|e, w, cx| e.open_file(&file, w, cx)).unwrap();
        assert_eq!(h.text(), "foo bar\n");

        // Opened, the preview holds focus: Enter applies once and focus returns to the
        // editor. (Before W7 the preview focused the editor root, off the preview's key
        // path, so Enter did nothing and Tab went into the code.)
        h.open_preview(&file);
        assert!(!h.editor_focused(), "the preview takes focus");
        h.press("enter");
        assert!(!h.previewing(), "Enter applies the preview");
        assert_eq!(
            h.text(),
            "baz bar
",
            "once"
        );
        assert!(h.editor_focused(), "focus returns to the editor after 적용");

        // Tab cycles 취소 / 적용 inside the preview and never reaches the code editor.
        h.reset_text();
        h.open_preview(&file);
        let mut seen = Vec::new();
        for _ in 0..6 {
            h.press("tab");
            assert!(!h.editor_focused(), "Tab stays in the preview");
            assert!(h.previewing(), "Tab activates nothing");
            seen.push(h.focused().expect("a focused stop"));
        }
        let apply = h.press_focus("rename-apply");
        let cancel = h.press_focus("rename-cancel");
        assert_ne!(apply, cancel, "취소 and 적용 are separate stops");
        assert!(
            seen.iter().all(|f| *f == apply || *f == cancel),
            "only 취소 and 적용 take Tab: {seen:?}"
        );
        assert!(seen.contains(&apply) && seen.contains(&cancel), "{seen:?}");

        // Enter on a focused 취소 cancels (the preview's Enter is that button's click).
        h.press("enter");
        assert!(!h.previewing(), "Enter on 취소 closes the preview");
        assert_eq!(
            h.text(),
            "foo bar
",
            "and applies nothing"
        );
        assert!(h.editor_focused(), "focus returns to the editor after 취소");

        // Space on a focused 취소 cancels too.
        h.open_preview(&file);
        h.press_focus("rename-cancel");
        h.press("space");
        assert!(!h.previewing(), "Space on 취소 closes the preview");
        assert_eq!(
            h.text(),
            "foo bar
"
        );

        // Enter on a focused 적용 applies once.
        h.open_preview(&file);
        h.press_focus("rename-apply");
        h.press("enter");
        assert!(!h.previewing());
        assert_eq!(
            h.text(),
            "baz bar
",
            "적용 applies the edit once"
        );

        // Esc closes without applying, and focus returns to the editor.
        h.reset_text();
        h.open_preview(&file);
        h.press("escape");
        assert!(!h.previewing(), "Esc closes the preview");
        assert_eq!(
            h.text(),
            "foo bar
"
        );
        assert!(h.editor_focused(), "focus returns to the editor after Esc");
    }
}
