//! Dialogs: new terminal, new task, task details and removal, rename,
//! kill and quit confirmations.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Disableable, WindowExt};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use podd::protocol::{AgentKind, codes};

use crate::qa_marks::QaId;
use crate::source::{Program, RunSpec, TaskSpec};

use super::Workspace;
use super::notifications::ToastKind;

/// The dialog form grid (W7): one column of W5 [`pod_ui::Field`]s (a named group: label over
/// its control, hint under it), `SPACE[4]` apart. Titles take `Headline`. The footer holds
/// ghost secondary actions and, last, the one primary action. Sizes come from `TypeRole`
/// and the space scale only.
pub(crate) mod form {
    use gpui_kit::*;
    use pod_ui::TypeRole;
    use pod_ui::tokens::SPACE;

    /// Dialog title text (`TypeRole::Headline`).
    pub(crate) fn title(text: impl Into<SharedString>, cx: &App) -> Div {
        TypeRole::Headline.step(cx).apply(div()).child(text.into())
    }
    /// The dialog sheet: the surface step (DESIGN.md 면 단계). The toolkit dialog would
    /// paint `bg.canvas`, on which the shared segmented track (`bg.canvas`) disappears; on
    /// the surface the track sinks and the selected segment (`bg.raised`) rises.
    pub(crate) fn sheet() -> Rgba {
        rgb(crate::theme::tokens().bg_surface)
    }
    /// The column of fields.
    pub(crate) fn grid() -> Div {
        div().flex().flex_col().gap(px(SPACE[4]))
    }
    /// One field (W5 `Field`): its label, then the control.
    pub(crate) fn field(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        control: impl IntoElement,
    ) -> Stateful<Div> {
        pod_ui::Field::new(id, label).render(crate::theme::mode(), control)
    }
    /// A field label on its own (for a control built elsewhere).
    pub(crate) fn label_text(label: impl Into<SharedString>, cx: &App) -> Div {
        TypeRole::Label
            .step(cx)
            .apply(div())
            .text_color(rgb(crate::theme::tokens().text_primary))
            .child(label.into())
    }
    /// Help under a field or a choice (`TypeRole::Meta`, muted ink), wrapping between
    /// words (Keep-All) within the dialog width.
    pub(crate) fn help(text: &str, cx: &App) -> Div {
        TypeRole::Meta
            .step(cx)
            .apply(pod_ui::keep_all_start(text))
            .w_full()
            .text_color(rgb(crate::theme::tokens().text_muted))
    }
    /// Body prose of a confirmation (`TypeRole::Body`).
    pub(crate) fn body(text: impl Into<SharedString>, cx: &App) -> Div {
        TypeRole::Body.step(cx).apply(div()).child(text.into())
    }
    /// The one footer row: secondary actions first, the primary action last (right).
    pub(crate) fn footer() -> Div {
        div().flex().items_center().justify_end().gap(px(SPACE[2]))
    }
}

/// "찾아보기…": the system folder picker fills `input` (a typed path works
/// as well). A picker error is shown in `error`; cancelling changes nothing.
pub(crate) fn browse_button(
    id: &'static str,
    prompt: &'static str,
    disabled: bool,
    input: Entity<InputState>,
    error: Rc<RefCell<String>>,
) -> Button {
    Button::new(id)
        .ghost()
        .label(crate::strings::BROWSE)
        .disabled(disabled)
        .on_click(move |_, window, cx| {
            let paths = cx.prompt_for_paths(PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(prompt.into()),
            });
            let input = input.clone();
            let error = error.clone();
            window
                .spawn(cx, async move |cx| match paths.await {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.first() {
                            let value = path.display().to_string();
                            let _ = cx.update(|window, cx| {
                                input.update(cx, |i, cx| i.set_value(value, window, cx));
                                input.focus_handle(cx).focus(window, cx);
                            });
                        }
                    }
                    Ok(Err(e)) => {
                        let _ = cx.update(|window, _| {
                            *error.borrow_mut() = e.to_string();
                            window.refresh();
                        });
                    }
                    _ => {}
                })
                .detach();
        })
}

impl Workspace {
    pub(super) fn confirm_kill(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.terminal(&id).cloned() else {
            return;
        };
        let ws = cx.entity().downgrade();
        let label = self.label_of(&t);
        let body = crate::tr!(KILL_THE_WHOLE_PROCESS_TREE_ENDS_PANELS_STAY_OPEN_SHOWING_THE_FIN; ; label, t.id, t.program);
        window.open_dialog(cx, move |dialog: Dialog, _, cx| {
            let (ws_ok, id_ok) = (ws.clone(), id.clone());
            dialog
                .bg(form::sheet())
                .title(form::title(crate::strings::KILL_TERMINAL, cx))
                .w(px(460.))
                .child(form::body(body.clone(), cx))
                .footer(
                    form::footer()
                        .child(
                            Button::new("kill-cancel")
                                .label(crate::strings::CANCEL)
                                .ghost()
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("kill-ok")
                                .label(crate::strings::KILL)
                                .danger()
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = ws_ok.update(cx, |w, cx| w.kill(id_ok.clone(), cx));
                                }),
                        ),
                )
        });
    }

    pub(super) fn open_rename_dialog(
        &mut self,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(t) = self.terminal(&id).cloned() else {
            return;
        };
        let current = self.label_of(&t);
        let input = cx.new(|cx| InputState::new(window, cx).default_value(current));
        let ws = cx.entity().downgrade();
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog: Dialog, window, cx| {
            if first.replace(false) {
                input.focus_handle(cx).focus(window, cx);
            }
            let (ws_ok, id_ok, input_ok) = (ws.clone(), id.clone(), input.clone());
            dialog
                .bg(form::sheet())
                .title(form::title(crate::tr!(RENAME_ID; id;), cx))
                .w(px(420.))
                .child(Input::new(&input))
                .footer(
                    form::footer()
                        .child(
                            Button::new("rn-cancel")
                                .label(crate::strings::CANCEL)
                                .ghost()
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("rn-ok")
                                .label(crate::strings::RENAME)
                                .primary()
                                .on_click(move |_, window, cx| {
                                    let name = input_ok.read(cx).value().trim().to_string();
                                    window.close_dialog(cx);
                                    let _ =
                                        ws_ok.update(cx, |w, cx| w.rename(id_ok.clone(), name, cx));
                                }),
                        ),
                )
        });
    }

    pub fn open_new_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        let program = Rc::new(Cell::new(Program::Shell));
        let cwd = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(home)
                .placeholder(crate::strings::WORKING_DIRECTORY)
        });
        let name = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::strings::OPTIONAL_E_G_REVIEW_BOT)
        });
        let custom =
            cx.new(|cx| InputState::new(window, cx).placeholder(crate::strings::COMMAND_EXAMPLE));
        let ws = cx.entity().downgrade();
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog: Dialog, window, cx| {
            if first.replace(false) {
                name.focus_handle(cx).focus(window, cx);
            }
            let selected = program.get();
            // One choice: a radio segment group, not filled buttons (docs/10 §D4.6).
            let mut programs =
                pod_ui::radio_group("prog-group", crate::strings::PROGRAM, crate::theme::mode())
                    .self_start();
            for (i, p) in Program::ALL.into_iter().enumerate() {
                let cell = program.clone();
                programs = programs.child(pod_ui::segment(
                    ("prog", i),
                    p.label(),
                    None,
                    p == selected,
                    crate::theme::mode(),
                    move |window, _| {
                        cell.set(p);
                        window.refresh();
                    },
                ));
            }
            let field = |label: &'static str, input: &Entity<InputState>| {
                form::field(
                    SharedString::from(format!("field-{label}")),
                    label,
                    Input::new(input),
                )
            };
            let (ws_ok, prog_ok, cwd_ok, name_ok, custom_ok) = (
                ws.clone(),
                program.clone(),
                cwd.clone(),
                name.clone(),
                custom.clone(),
            );
            dialog
                .bg(form::sheet())
                .title(form::title(crate::strings::NEW_TERMINAL, cx))
                .w(px(520.))
                .child(
                    form::grid()
                        .child(form::field(
                            "field-program",
                            crate::strings::PROGRAM,
                            programs,
                        ))
                        .when(selected == Program::Custom, |d| {
                            d.child(field(crate::strings::COMMAND, &custom))
                        })
                        .child(field(crate::strings::WORKING_DIRECTORY, &cwd))
                        .child(field(crate::strings::NAME, &name)),
                )
                .footer(
                    form::footer()
                        .child(
                            Button::new("new-cancel")
                                .label(crate::strings::CANCEL)
                                .ghost()
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("new-run")
                                .label(crate::strings::RUN)
                                .primary()
                                .on_click(move |_, window, cx| {
                                    let argv =
                                        prog_ok.get().argv(custom_ok.read(cx).value().as_ref());
                                    let text = |e: &Entity<InputState>, cx: &App| {
                                        let v = e.read(cx).value().trim().to_string();
                                        (!v.is_empty()).then_some(v)
                                    };
                                    let spec = RunSpec {
                                        argv,
                                        cwd: text(&cwd_ok, cx),
                                        name: text(&name_ok, cx),
                                        ..Default::default()
                                    };
                                    if spec.argv.is_empty() {
                                        return;
                                    }
                                    window.close_dialog(cx);
                                    let _ = ws_ok.update(cx, |w, cx| w.run(spec, window, cx));
                                }),
                        ),
                )
        });
    }

    /// New Task (Ctrl+N, sidebar `+ 작업`): an existing folder used as is
    /// (`task.createLocal`) or a Git task in its own worktree (`task.create`),
    /// then the task's first terminal opens. With no repository registered it
    /// starts on the folder tab (docs/08 §9).
    pub fn open_new_task_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_task_form(None, None, window, cx);
    }

    /// "기존 폴더 열기": the New Task dialog on its folder tab, `folder`
    /// filled in (e.g. after a failed Git registration of that path).
    pub(crate) fn open_folder_dialog(
        &mut self,
        folder: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_task_form(Some(true), folder, window, cx);
    }

    pub(super) fn open_task_form(
        &mut self,
        start_local: Option<bool>,
        start_folder: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use super::task_entry::{TaskForm, create_label, starts_local, task_request};
        let busy = Rc::new(Cell::new(false));
        let error = Rc::new(RefCell::new(String::new()));
        // A Git registration that failed: offer that path as a folder task.
        let recover = Rc::new(RefCell::new(None::<String>));
        let local = Rc::new(Cell::new(
            start_local.unwrap_or_else(|| starts_local(self.repos.len(), self.caps)),
        ));
        let folder = cx.new(|cx| {
            let i = InputState::new(window, cx).placeholder(crate::strings::EXISTING_FOLDER_PATH);
            match start_folder {
                Some(f) => i.default_value(f),
                None => i,
            }
        });
        let repos = self.repos.clone();
        let repo = Rc::new(RefCell::new(repos.first().map(|r| r.name.clone())));
        let agent = Rc::new(Cell::new(AgentKind::Shell));
        let repo_path =
            cx.new(|cx| InputState::new(window, cx).placeholder(crate::strings::REPO_PATH));
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(crate::strings::TASK_NAME_E_G_FIX_LOGIN_BRANCH_POD_NAME)
        });
        let base = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(crate::strings::BASE_REF_DEFAULT_THE_REPO_S_DEFAULT_BRANCH)
        });
        let prompt = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(crate::strings::OPTIONAL_FIRST_PROMPT_CLAUDE_CODEX)
        });
        let ws = cx.entity().downgrade();
        let submit: crate::chrome::Submit = {
            let (local, folder, recover) = (local.clone(), folder.clone(), recover.clone());
            let (busy, error, repo, agent) =
                (busy.clone(), error.clone(), repo.clone(), agent.clone());
            let (repo_path, name, base, prompt) = (
                repo_path.clone(),
                name.clone(),
                base.clone(),
                prompt.clone(),
            );
            let ws = ws.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                if busy.get() {
                    return;
                }
                let text = |e: &Entity<InputState>, cx: &App| {
                    let v = e.read(cx).value().trim().to_string();
                    (!v.is_empty()).then_some(v)
                };
                let Some(caps) = ws.upgrade().map(|w| w.read(cx).caps) else {
                    return;
                };
                let form = TaskForm {
                    local: local.get(),
                    folder: text(&folder, cx),
                    repo: repo.borrow().clone(),
                    repo_path: text(&repo_path, cx),
                    name: text(&name, cx),
                    base: text(&base, cx),
                    agent: Some(agent.get()),
                    prompt: text(&prompt, cx),
                };
                match task_request(form, caps) {
                    Err(e) => {
                        *error.borrow_mut() = e.into();
                        window.refresh();
                    }
                    Ok((add, spec)) => {
                        busy.set(true);
                        error.borrow_mut().clear();
                        recover.borrow_mut().take();
                        window.refresh();
                        let (busy, error, recover) = (busy.clone(), error.clone(), recover.clone());
                        let _ = ws.update(cx, |w, cx| {
                            w.create_task(add, spec, busy, error, recover, window, cx)
                        });
                    }
                }
            })
        };
        // Enter in any text field creates, like the button (keyboard-only flow).
        for input in [&folder, &repo_path, &name, &base, &prompt] {
            crate::chrome::submit_on_enter(input, submit.clone(), window, cx);
        }
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog: Dialog, window, cx| {
            let is_local = local.get();
            if first.replace(false) {
                if is_local {
                    folder.focus_handle(cx).focus(window, cx);
                } else {
                    name.focus_handle(cx).focus(window, cx);
                }
            }
            let local_ok = ws.upgrade().is_some_and(|w| w.read(cx).caps.local_tasks);
            let tk = crate::theme::tokens();
            let selected_repo = repo.borrow().clone();
            let mode = crate::theme::mode();
            let mut kinds =
                pod_ui::radio_group("task-kind", crate::strings::TASK_KIND, mode).self_start();
            for (key, text, value) in [
                ("task-git", crate::strings::TASK_KIND_GIT, false),
                ("task-local", crate::strings::TASK_KIND_LOCAL, true),
            ] {
                let (local, error, folder, name, busy) = (
                    local.clone(),
                    error.clone(),
                    folder.clone(),
                    name.clone(),
                    busy.clone(),
                );
                kinds = kinds.child(pod_ui::segment(
                    key,
                    text,
                    None,
                    is_local == value,
                    mode,
                    move |window, cx| {
                        if busy.get() {
                            return;
                        }
                        local.set(value);
                        error.borrow_mut().clear();
                        if value {
                            folder.focus_handle(cx).focus(window, cx);
                        } else {
                            name.focus_handle(cx).focus(window, cx);
                        }
                        window.refresh();
                    },
                ));
            }
            let folder_pick = folder.clone();
            let folder_error = error.clone();
            // Choices are radio segments (docs/10 §D4.6); the one filled button creates.
            let mut repo_row =
                pod_ui::radio_group("repo-group", crate::strings::REPOSITORY, mode).self_start();
            for (i, r) in repos.iter().enumerate() {
                let (cell, rname) = (repo.clone(), r.name.clone());
                let path: SharedString = r.path.clone().into();
                repo_row = repo_row.child(
                    pod_ui::choice(
                        ("repo", i),
                        r.name.clone(),
                        format!("{}: {} ({})", crate::strings::REPOSITORY, r.name, r.path),
                        None,
                        selected_repo.as_deref() == Some(r.name.as_str()),
                        true,
                        mode,
                        move |window, _| {
                            *cell.borrow_mut() = Some(rname.clone());
                            window.refresh();
                        },
                    )
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(path.clone()).build(window, cx)
                    }),
                );
            }
            {
                let cell = repo.clone();
                repo_row = repo_row.child(pod_ui::segment(
                    "repo-new",
                    crate::strings::ADD_REPOSITORY,
                    Some(pod_ui::Icon::Plus),
                    selected_repo.is_none(),
                    mode,
                    move |window, _| {
                        *cell.borrow_mut() = None;
                        window.refresh();
                    },
                ));
            }
            let selected_agent = agent.get();
            let mut agent_row =
                pod_ui::radio_group("agent-group", crate::strings::AGENT, mode).self_start();
            for (i, (k, l)) in [
                (AgentKind::Shell, crate::strings::SHELL),
                (AgentKind::Claude, "Claude"),
                (AgentKind::Codex, "Codex"),
            ]
            .into_iter()
            .enumerate()
            {
                let cell = agent.clone();
                agent_row = agent_row.child(pod_ui::segment(
                    ("agent", i),
                    l,
                    None,
                    k == selected_agent,
                    mode,
                    move |window, _| {
                        cell.set(k);
                        window.refresh();
                    },
                ));
            }
            // After a failed Git registration: use that path as a folder task.
            let recover_path = recover.borrow().clone().filter(|_| !is_local && local_ok);
            let blocked = is_local && !local_ok;
            dialog
                .bg(form::sheet())
                .title(form::title(crate::strings::NEW_TASK, cx))
                .w(px(560.))
                .child(
                    // W7 form grid: Label over control, Meta help under it, one rhythm.
                    form::grid()
                        .when(!error.borrow().is_empty(), |d| {
                            d.child(
                                div()
                                    .qa_id(|| "task-error".into())
                                    .text_color(rgb(tk.danger_fg))
                                    .child(error.borrow().clone()),
                            )
                        })
                        .when_some(recover_path, |d, path| {
                            let (local, folder, error, recover) = (
                                local.clone(),
                                folder.clone(),
                                error.clone(),
                                recover.clone(),
                            );
                            d.child(
                                div().qa_id(|| "task-switch-local".into()).child(
                                    Button::new("task-switch-local")
                                        .ghost()
                                        .label(crate::strings::SWITCH_TO_LOCAL_FOLDER)
                                        .on_click(move |_, window, cx| {
                                            local.set(true);
                                            error.borrow_mut().clear();
                                            recover.borrow_mut().take();
                                            folder.update(cx, |i, cx| {
                                                i.set_value(path.clone(), window, cx)
                                            });
                                            folder.focus_handle(cx).focus(window, cx);
                                            window.refresh();
                                        }),
                                ),
                            )
                        })
                        .child(
                            // The help is a full sentence: it wraps between words under the
                            // choice (Field hints are one line).
                            form::field(
                                "field-task-kind",
                                crate::strings::TASK_KIND,
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(pod_ui::tokens::SPACE[1]))
                                    .child(kinds)
                                    .child(form::help(
                                        if is_local {
                                            crate::strings::LOCAL_TASK_HELP
                                        } else {
                                            crate::strings::GIT_TASK_HELP
                                        },
                                        cx,
                                    )),
                            ),
                        )
                        .when(blocked, |d| {
                            d.child(
                                div()
                                    .qa_id(|| "task-local-unsupported".into())
                                    .flex()
                                    .flex_col()
                                    .gap(px(pod_ui::tokens::SPACE[1]))
                                    .child(
                                        form::label_text(
                                            crate::strings::LOCAL_TASKS_UNAVAILABLE,
                                            cx,
                                        )
                                        .text_color(rgb(tk.warning_fg)),
                                    )
                                    .child(form::body(
                                        crate::strings::LOCAL_TASKS_NEED_A_NEWER_PODD,
                                        cx,
                                    )),
                            )
                        })
                        .when(is_local, |d| {
                            d.child(form::field(
                                "field-existing-folder",
                                crate::strings::EXISTING_FOLDER,
                                div()
                                    .flex()
                                    .gap(px(pod_ui::tokens::SPACE[2]))
                                    .child(div().flex_1().child(Input::new(&folder)))
                                    .child(browse_button(
                                        "task-folder-browse",
                                        crate::strings::EXISTING_FOLDER,
                                        busy.get(),
                                        folder_pick,
                                        folder_error,
                                    )),
                            ))
                        })
                        .when(!is_local, |d| {
                            d.child(form::field(
                                "field-repository",
                                crate::strings::REPOSITORY,
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(pod_ui::tokens::SPACE[2]))
                                    .child(repo_row)
                                    .when(selected_repo.is_none(), |f| {
                                        f.child(Input::new(&repo_path))
                                    }),
                            ))
                        })
                        .child(form::field(
                            "field-name",
                            if is_local {
                                crate::strings::LOCAL_TASK_NAME
                            } else {
                                crate::strings::NAME
                            },
                            Input::new(&name),
                        ))
                        .when(!is_local, |d| {
                            d.child(form::field(
                                "field-base",
                                crate::strings::BASE,
                                Input::new(&base),
                            ))
                        })
                        .child(form::field("field-agent", crate::strings::AGENT, agent_row))
                        .when(selected_agent != AgentKind::Shell, |d| {
                            d.child(form::field(
                                "field-prompt",
                                crate::strings::PROMPT,
                                Input::new(&prompt),
                            ))
                        }),
                )
                .footer(
                    form::footer()
                        .child(
                            Button::new("task-cancel")
                                .label(crate::strings::CANCEL)
                                .ghost()
                                .disabled(busy.get())
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            div().qa_id(|| "task-create".into()).child(
                                Button::new("task-create")
                                    .label(if busy.get() {
                                        crate::strings::CREATING
                                    } else {
                                        create_label(selected_agent)
                                    })
                                    .disabled(busy.get() || blocked)
                                    .primary()
                                    .on_click({
                                        let submit = submit.clone();
                                        move |_, window, cx| submit(window, cx)
                                    }),
                            ),
                        ),
                )
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn create_task(
        &mut self,
        add_repo: Option<String>,
        mut spec: TaskSpec,
        busy: Rc<Cell<bool>>,
        error: Rc<RefCell<String>>,
        recover: Rc<RefCell<Option<String>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = self.source.clone();
        cx.spawn_in(window, async move |this, cx| {
            let fail = |e: crate::source::SourceError| e.message;
            if let Some(path) = add_repo {
                match source.add_repo(&path, None).await {
                    Ok(Ok(r)) => spec.repo = r.name,
                    Ok(Err(e)) => {
                        busy.set(false);
                        // A plain folder is not a Git repository: say so and
                        // offer the folder tab with this path (no Git fallback).
                        *error.borrow_mut() =
                            format!("{} {}", crate::strings::REPO_ADD_FAILED_TRY_LOCAL, fail(e));
                        *recover.borrow_mut() = Some(path);
                        let _ = this.update_in(cx, |_, window, _| window.refresh());
                        return;
                    }
                    Err(_) => {
                        busy.set(false);
                        *error.borrow_mut() = crate::strings::CONNECTION_CLOSED_WHILE_ADDING_REPOSITORY.into();
                        let _ = this.update_in(cx, |_, window, _| window.refresh());
                        return;
                    }
                }
            }
            let local = spec.local_path.is_some();
            let title = if local { format!("로컬 폴더 · {}", spec.name) }
                else { format!("{}/{}", spec.repo, spec.name) };
            let result = source.create_task(spec).await;
            busy.set(false);
            let _ = this.update_in(cx, |w, window, cx| {
                window.refresh();
                match result {
                    Ok(Ok(task)) => {
                        window.close_dialog(cx);
                        w.raise_toast(ToastKind::Success, crate::tr!(TASK_CREATED; ; task.id), task.worktree.clone().unwrap_or_default(), cx);
                        if let Some(t) = task.terminals.first().cloned() {
                            w.tasks.retain(|x| x.id != task.id);
                            w.tasks.push(task);
                            w.open_terminal(&t, false, window, cx);
                        }
                    }
                    Ok(Err(e)) if local => {
                        // An older podd without task.createLocal: explain and
                        // turn the folder tab off; never retry as a Git task.
                        if e.code == Some(codes::METHOD_NOT_FOUND) {
                            w.caps.local_tasks = false;
                        }
                        *error.borrow_mut() = crate::tr!(COULD_NOT_CREATE_TASK_TITLE; title; super::task_entry::local_create_error(&e));
                    }
                    Ok(Err(e)) => {
                        *error.borrow_mut() = crate::tr!(COULD_NOT_CREATE_TASK_TITLE; title; fail(e));
                    }
                    Err(_) => {
                        *error.borrow_mut() = crate::strings::CONNECTION_CLOSED_WHILE_CREATING_TASK_CHECK_THE_TASK_LIST_BEFORE_.into();
                    }
                }
            });
        })
        .detach();
    }

    /// Task details (branch, base, ahead/behind, dirty, last commit) and removal.
    pub(crate) fn open_task_dialog(
        &mut self,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ws = cx.entity().downgrade();
        let delete_branch = Rc::new(Cell::new(false));
        window.open_dialog(cx, move |dialog: Dialog, _, cx| {
            let review = ws.upgrade().is_some_and(|w| w.read(cx).caps.review);
            let Some(task) = ws.upgrade().and_then(|w| w.read(cx).task(&id).cloned()) else {
                return dialog.bg(form::sheet()).title(form::title(crate::tr!(TASK_ID; id;), cx)).child(crate::strings::THIS_TASK_NO_LONGER_EXISTS);
            };
            let row = |k: &'static str, v: String| {
                div()
                    .flex()
                    .gap_3()
                    .child(div().w(px(90.)).text_color(rgb(crate::theme::tokens().text_muted)).child(crate::strings::field_label(k)))
                    .child(div().flex_1().min_w_0().overflow_hidden().child(v))
            };
            let git = task.git.clone().unwrap_or_default();
            let del = delete_branch.get();
            let (ws_rm, id_rm, del_cell) = (ws.clone(), id.clone(), delete_branch.clone());
            let cell = delete_branch.clone();
            dialog
                .bg(form::sheet()).title(form::title(crate::tr!(TASK; ; task.id), cx))
                .w(px(600.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .text_sm()
                        .child(row("종류", if task.local { "로컬 폴더".into() } else { "Git worktree".into() }))
                        .when(!task.local, |d| d
                            .child(row("branch", task.branch.clone().unwrap_or_default()))
                            .child(row("base", task.base.clone().unwrap_or_default())))
                        .child(row("agent", task.agent.clone().unwrap_or_default()))
                        .child(row(
                            "worktree",
                            format!("{}{}", task.worktree.clone().unwrap_or_default(), if task.worktree_exists { "" } else { crate::strings::MISSING }),
                        ))
                        .child(row("terminals", task.terminals.join(", ")))
                        .child(row(
                            "git",
                            match &task.git_error {
                                Some(e) => crate::tr!(UNAVAILABLE_E; e;),
                                None if task.local => "로컬 작업에서는 diff·PR·브랜치 기능을 사용하지 않습니다.".into(),
                                None => crate::tr!(AHEAD_BEHIND_DIRTY_UNPUSHED; ; git.ahead, git.behind, git.dirty, git.unpushed),
                            },
                        ))
                        .when(!task.local, |d| d.child(row(crate::strings::LAST_COMMIT, git.last_commit.clone().unwrap_or_else(|| "—".into()))))
                        .when(task.local, |d| d.child("작업 제거 시 터미널과 등록만 제거합니다. 원본 폴더와 파일은 보존됩니다.")),
                )
                .footer(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(!task.local, |d| d.child(
                            Button::new("task-delbranch")
                                .label(if del { crate::strings::DELETE_BRANCH } else { crate::strings::DELETE_BRANCH_94 })
                                .ghost()
                                .on_click(move |_, window, _| {
                                    cell.set(!cell.get());
                                    window.refresh();
                                }),
                        ))
                        .child(div().flex_1())
                        .when(review && !task.local, |d| {
                            let (ws_rv, id_rv) = (ws_rm.clone(), id_rm.clone());
                            d.child(Button::new("task-review").label(crate::strings::REVIEW_CHANGES).primary().on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                let _ = ws_rv.update(cx, |w, cx| w.open_review(&id_rv, window, cx));
                            }))
                        })
                        .child(Button::new("task-close").label(crate::strings::CLOSE).ghost().on_click(|_, window, cx| window.close_dialog(cx)))
                        // The ellipsis is honest: this opens a confirmation, it does not remove.
                        .child(div().qa_id(|| "task-remove".into()).child(Button::new("task-remove").label(crate::strings::REMOVE_TASK).danger().on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            let _ = ws_rm.update(cx, |w, cx| w.request_remove_task(id_rm.clone(), del_cell.get(), window, cx));
                        }))),
                )
        });
    }

    /// One `task.remove` attempt; a `TASK_DIRTY` refusal is shown with a
    /// "Remove anyway" choice.
    ///
    /// `discard`: the user chose "저장하지 않고 삭제" for this attempt. The
    /// permission (`removal_confirmed`, read by `task.removing`) is granted
    /// when this request is issued and revoked when its answer, an error or a
    /// lost connection comes back, so a refused or failed attempt never leaves
    /// it for a later, unrelated `task.removing` (e.g. `pod task remove`),
    /// which then saves the edits as usual. "그래도 삭제" issues a new attempt
    /// with the same choice; cancelling it grants nothing.
    fn remove_task(
        &mut self,
        id: String,
        force: bool,
        delete_branch: bool,
        discard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if discard {
            self.removal_confirmed.insert(id.clone());
        } else {
            self.removal_confirmed.remove(&id);
        }
        let rx = self.source.remove_task(&id, force, delete_branch);
        cx.spawn_in(window, async move |this, cx| {
            let answer = rx.await;
            let _ = this.update_in(cx, |w, window, cx| {
                // The attempt is over, whatever came back.
                w.removal_confirmed.remove(&id);
                let Ok(result) = answer else {
                    // The client stopped before answering.
                    w.raise_toast(
                        ToastKind::Error,
                        crate::tr!(COULD_NOT_REMOVE_ID; id;),
                        crate::strings::PODD_CLIENT_STOPPED,
                        cx,
                    );
                    return;
                };
                match result {
                    Ok(terminals) => {
                        for t in &terminals {
                            w.close_panels_of(t, window, cx);
                        }
                        w.close_editor_of(&id, window, cx);
                        w.tasks.retain(|t| t.id != id);
                        w.raise_toast(
                            ToastKind::Success,
                            crate::tr!(TASK_ID_REMOVED; id;),
                            crate::tr!(TERMINALS_100; ; terminals.join(", ")),
                            cx,
                        );
                    }
                    Err(e) if e.code == Some(codes::TASK_DIRTY) => w.confirm_force_remove(
                        id.clone(),
                        delete_branch,
                        discard,
                        e.message,
                        window,
                        cx,
                    ),
                    Err(e) => w.raise_toast(
                        ToastKind::Error,
                        crate::tr!(COULD_NOT_REMOVE_ID; id;),
                        e.message,
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    fn confirm_force_remove(
        &mut self,
        id: String,
        delete_branch: bool,
        discard: bool,
        reason: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ws = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog: Dialog, _, cx| {
            let (ws_ok, id_ok) = (ws.clone(), id.clone());
            dialog
                .bg(form::sheet()).title(form::title(crate::strings::PODD_REFUSED_TO_REMOVE_THE_TASK, cx))
                .w(px(520.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .text_sm()
                        .child(div().text_color(rgb(crate::theme::tokens().warning_fg)).child(reason.clone()))
                        .child(crate::strings::REMOVING_ANYWAY_DELETES_THE_WORKTREE_WITH_ITS_UNCOMMITTED_CHANGES),
                )
                .footer(
                    form::footer()
                        .child(div().qa_id(|| "force-remove-cancel".into()).child(Button::new("force-cancel").label(crate::strings::KEEP_TASK).ghost().on_click(|_, window, cx| window.close_dialog(cx))))
                        .child(div().qa_id(|| "force-remove-ok".into()).child(Button::new("force-ok").label(crate::strings::REMOVE_ANYWAY).danger().on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            let _ = ws_ok.update(cx, |w, cx| w.remove_task(id_ok.clone(), true, delete_branch, discard, window, cx));
                        }))),
                )
        });
    }

    /// "작업 삭제…" (details dialog, task context menu): always asks first.
    /// The confirmation names the terminals it stops, what happens to the
    /// folder (a local folder is kept; a Git worktree is deleted, its branch
    /// kept unless chosen) and any unsaved editor files. Cancelling sends
    /// nothing: task, terminals, files and edits stay as they are. Confirming
    /// with unsaved files discards those edits (as "저장하지 않고 삭제" did).
    pub(crate) fn request_remove_task(
        &mut self,
        id: String,
        delete_branch: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = self.task(&id).cloned() else {
            return;
        };
        let dirty: Vec<String> = self
            .editor_of(&id, cx)
            .map(|e| {
                let e = e.read(cx);
                e.editor
                    .read(cx)
                    .dirty_paths()
                    .iter()
                    .map(|p| crate::editor_panel::rel(&e.root, p))
                    .collect()
            })
            .unwrap_or_default();
        let running: Vec<String> = task
            .terminals
            .iter()
            .filter(|t| self.terminal(t).is_some_and(|t| t.is_running()))
            .cloned()
            .collect();
        let lines = super::task_entry::removal_lines(&task, &running, &dirty, delete_branch);
        let unsaved = !dirty.is_empty();
        let ws = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog: Dialog, _, cx| {
            let (ws_ok, id_ok) = (ws.clone(), id.clone());
            dialog
                .bg(form::sheet())
                .title(form::title(crate::strings::REMOVE_TASK_CONFIRM_TITLE, cx))
                .w(px(560.))
                .child(
                    div()
                        .qa_id(|| "remove-task-summary".into())
                        .flex()
                        .flex_col()
                        .gap_2()
                        .text_sm()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(task.title.clone()),
                        )
                        .children(lines.iter().map(|l| div().child(l.clone()))),
                )
                .footer(
                    form::footer()
                        .child(
                            div().qa_id(|| "remove-task-cancel".into()).child(
                                Button::new("remove-task-cancel")
                                    .label(crate::strings::KEEP_TASK)
                                    .ghost()
                                    .on_click(|_, window, cx| window.close_dialog(cx)),
                            ),
                        )
                        .child(
                            div().qa_id(|| "remove-task-ok".into()).child(
                                Button::new("remove-task-ok")
                                    .label(if unsaved {
                                        crate::strings::REMOVE_WITHOUT_SAVING
                                    } else {
                                        crate::strings::REMOVE_TASK_CONFIRM
                                    })
                                    .danger()
                                    .on_click(move |_, window, cx| {
                                        window.close_dialog(cx);
                                        // With unsaved files, task.removing of this
                                        // attempt closes the editor without saving.
                                        let _ = ws_ok.update(cx, |w, cx| {
                                            w.remove_task(
                                                id_ok.clone(),
                                                false,
                                                delete_branch,
                                                unsaved,
                                                window,
                                                cx,
                                            )
                                        });
                                    }),
                            ),
                        ),
                )
        });
    }

    /// Window close with unsaved editor files: ask (save all / discard / cancel).
    /// Returns whether the window may close now.
    pub(crate) fn confirm_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let unsaved = self.unsaved_files(cx);
        if self.quit_confirmed || unsaved.is_empty() {
            return true;
        }
        let ws = cx.entity().downgrade();
        let body = crate::tr!(UNSAVED_FILES_BODY; ; unsaved.len(), unsaved.join(", "));
        window.open_dialog(cx, move |dialog: Dialog, _, cx| {
            let (ws_save, ws_quit) = (ws.clone(), ws.clone());
            dialog
                .bg(form::sheet())
                .title(form::title(crate::strings::UNSAVED_FILES_TITLE, cx))
                .w(px(560.))
                .child(form::body(body.clone(), cx))
                .footer(
                    form::footer()
                        .child(
                            Button::new("quit-cancel")
                                .label(crate::strings::CANCEL)
                                .ghost()
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("quit-discard")
                                .label(crate::strings::QUIT_WITHOUT_SAVING)
                                .ghost()
                                .danger()
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = ws_quit.update(cx, |w, _| w.quit_confirmed = true);
                                    cx.quit();
                                }),
                        )
                        .child(
                            Button::new("quit-save")
                                .label(crate::strings::SAVE_ALL_AND_QUIT)
                                .primary()
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let ok = ws_save
                                        .update(cx, |w, cx| {
                                            w.save_all_editors(window, cx);
                                            let left = w.unsaved_files(cx).is_empty();
                                            w.quit_confirmed = left;
                                            left
                                        })
                                        .unwrap_or(true);
                                    if ok {
                                        cx.quit();
                                    }
                                }),
                        ),
                )
        });
        false
    }
}
