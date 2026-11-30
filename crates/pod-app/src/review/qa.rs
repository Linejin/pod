//! The workbench Review panel on GPUI's headless platform (native QA,
//! docs/10 §12): one task's Review, keyboard only, against a scripted podd
//! double that keeps the task's comments and deliveries. These scenarios pin
//! what the A-P3 split moves: the exact request params (J), request and toast
//! counts, what a failure keeps, the comment column's width, focus and word
//! wrapping (B). No mouse event is simulated; a checkbox click is the same
//! state change the click handler makes. Run with `--nocapture` for the
//! `[native-qa]` step log.

use core::prelude::v1::test;
use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::*;
use podd::protocol::{
    CommentState, DeliveryInfo, DeliveryState, NewComment, ReviewComment, Side, SubmitCheck,
    SubmitState, orch_codes,
};
use serde_json::{Value, json};

use super::{ReviewPanel, SendOutcome};
use crate::native_qa::{Harness, seed_two_tasks};
use crate::source::{SourceError, SourceEvent, TestBackend};
use crate::workspace::ToastKind;

const TASK: &str = "sample/로그인-수정";

/// The review half of podd for [`TASK`].
#[derive(Default)]
struct Reviews {
    comments: Vec<ReviewComment>,
    deliveries: Vec<DeliveryInfo>,
    /// Answers of the next `review.send` calls, in order.
    sends: Vec<Result<DeliveryInfo, SourceError>>,
    /// `review.comments.add` fails with this message.
    add_error: Option<String>,
}

fn comment(id: &str, line: u32, body: &str, state: CommentState) -> ReviewComment {
    ReviewComment {
        id: id.into(),
        task: TASK.into(),
        file: "src/main.rs".into(),
        side: Side::New,
        line,
        end_line: None,
        body: body.into(),
        code: None,
        state,
        created_ms: 1,
        delivery: None,
        resolved_ms: None,
        note: None,
    }
}

fn delivery(id: &str, state: DeliveryState, ids: &[&str]) -> DeliveryInfo {
    DeliveryInfo {
        id: id.into(),
        task: TASK.into(),
        terminal: "w1".into(),
        comment_ids: ids.iter().map(|s| s.to_string()).collect(),
        state,
        prompt: "p".into(),
        created_ms: 1,
        delivered_ms: None,
        agent_state: "working".into(),
        delivered_state: None,
        app_bracketed_paste: None,
        error: None,
    }
}

fn serve(
    state: Rc<RefCell<Reviews>>,
) -> impl FnMut(&str, &Value) -> Option<Result<Value, SourceError>> {
    move |method, params| {
        let mut s = state.borrow_mut();
        Some(match method {
            "review.comments.list" => Ok(json!({ "comments": s.comments })),
            "review.deliveries" => Ok(json!({ "deliveries": s.deliveries })),
            "review.comments.add" => match s.add_error.clone() {
                Some(message) => Err(SourceError {
                    code: None,
                    message,
                }),
                None => {
                    let new: Vec<NewComment> =
                        serde_json::from_value(params["comments"].clone()).ok()?;
                    let mut added = Vec::new();
                    for c in new {
                        let mut x = comment(
                            &format!("c{}", s.comments.len() + 1),
                            c.line,
                            &c.body,
                            CommentState::Open,
                        );
                        (x.file, x.side, x.end_line, x.code) = (c.file, c.side, c.end_line, c.code);
                        s.comments.push(x.clone());
                        added.push(x);
                    }
                    Ok(json!({ "comments": added }))
                }
            },
            "review.send" => {
                let answer = if s.sends.is_empty() {
                    Err(SourceError {
                        code: None,
                        message: "no scripted answer".into(),
                    })
                } else {
                    s.sends.remove(0)
                };
                if let Ok(d) = &answer {
                    s.deliveries.push(d.clone());
                }
                answer.map(|d| json!(d))
            }
            _ => return None,
        })
    }
}

/// 1440×960, the task's worktree is the editor fixture repo (three changed
/// files), its Review is open in the workbench dock.
fn harness(name: &'static str, state: Rc<RefCell<Reviews>>) -> Harness {
    let wt = std::env::temp_dir().join(format!("pod-native-qa-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&wt);
    let wt = pod_editor::fixture::create(&wt, true).expect("fixture repo");
    let mut h = Harness::new(name, move |b: &mut TestBackend| {
        seed_two_tasks(b);
        b.tasks[0].worktree = Some(wt.to_string_lossy().into_owned());
        b.worktrees.insert(TASK.into(), wt);
        b.rpc = Some(Box::new(serve(state)));
    });
    let ws = h.ws.clone();
    h.cx.update(|window, cx| ws.update(cx, |w, cx| w.open_review(TASK, window, cx)));
    h.settle();
    h
}

fn review(h: &mut Harness) -> Entity<ReviewPanel> {
    let ws = h.ws.clone();
    h.cx.update(|_, cx| {
        ws.read(cx)
            .live_reviews()
            .into_iter()
            .find(|r| r.read(cx).task_id == TASK)
    })
    .expect("the task's Review")
}

fn focus_review(h: &mut Harness, r: &Entity<ReviewPanel>) {
    let f = h.cx.update(|_, cx| r.read(cx).focus_handle());
    h.cx.update(|window, cx| window.focus(&f, cx));
    h.settle();
}

/// Review requests (and the diff it reads) since `from`, as podd received them.
fn requests(h: &Harness, from: usize) -> Vec<String> {
    h.backend.calls[from..]
        .iter()
        .filter(|c| c.starts_with("review.") || c.starts_with("task.diff"))
        .cloned()
        .collect()
}

fn toasts(h: &mut Harness) -> Vec<(ToastKind, String, String)> {
    let ws = h.ws.clone();
    h.cx.update(|_, cx| {
        ws.read(cx)
            .toasts
            .iter()
            .map(|t| (t.kind, t.title.to_string(), t.body.to_string()))
            .collect()
    })
}

fn deliver(h: &mut Harness, d: DeliveryInfo, submit: Option<SubmitCheck>) {
    let _ = h
        .backend
        .events
        .unbounded_send(SourceEvent::Delivery(Box::new(d), submit));
    h.settle();
}

fn instructions(h: &mut Harness, r: &Entity<ReviewPanel>) -> String {
    h.cx.update(|_, cx| r.read(cx).instructions.read(cx).value().to_string())
}

const OPEN_READS: [&str; 3] = [
    "task.diff {\"task\":\"sample/로그인-수정\"}",
    "review.comments.list {\"task\":\"sample/로그인-수정\"}",
    "review.deliveries {\"task\":\"sample/로그인-수정\"}",
];

fn open_draft_at(h: &mut Harness, r: &Entity<ReviewPanel>, path: &str, line: usize) {
    h.cx.update(|w, cx| {
        r.update(cx, |r, cx| {
            r.open_draft(
                path.into(),
                gpui_kit::component::diff::DiffSide::Modified,
                line,
                line,
                w,
                cx,
            );
        })
    });
}

fn draft_text(h: &mut Harness, r: &Entity<ReviewPanel>) -> Option<String> {
    h.cx.update(|_, cx| {
        r.read(cx)
            .draft
            .as_ref()
            .map(|d| d.input.read(cx).value().to_string())
    })
}

fn set_draft_text(h: &mut Harness, r: &Entity<ReviewPanel>, text: &str) {
    h.cx.update(|w, cx| {
        r.update(cx, |r, cx| {
            r.draft
                .as_ref()
                .unwrap()
                .input
                .update(cx, |i, cx| i.set_value(text.to_owned(), w, cx));
        })
    });
}

#[test]
fn b06_draft_survives_navigation_between_lines_and_files() {
    let mut h = harness("b06-drafts", Rc::new(RefCell::new(Reviews::default())));
    let r = review(&mut h);
    for (path, line, text) in [
        ("a.rs", 1, "first"),
        ("a.rs", 2, "second"),
        ("b.rs", 1, "third"),
    ] {
        open_draft_at(&mut h, &r, path, line);
        set_draft_text(&mut h, &r, text);
    }
    for (path, line, text) in [
        ("a.rs", 1, "first"),
        ("a.rs", 2, "second"),
        ("b.rs", 1, "third"),
    ] {
        open_draft_at(&mut h, &r, path, line);
        assert_eq!(draft_text(&mut h, &r).as_deref(), Some(text));
        open_draft_at(&mut h, &r, path, line);
        assert_eq!(
            draft_text(&mut h, &r).as_deref(),
            Some(text),
            "same location must preserve input too"
        );
    }
}

#[test]
fn b07_delayed_save_preserves_new_input_and_allows_retry() {
    let state = Rc::new(RefCell::new(Reviews::default()));
    let mut h = harness("b07-save", state.clone());
    let r = review(&mut h);
    open_draft_at(&mut h, &r, "a.rs", 1);
    set_draft_text(&mut h, &r, "submitted");
    // Do not serve the backend until after the edit: the RPC is in flight.
    h.cx.update(|w, cx| {
        r.update(cx, |r, cx| {
            r.save_draft(w, cx);
            r.save_draft(w, cx); // repeated Enter must not duplicate the request
            r.draft
                .as_ref()
                .unwrap()
                .input
                .update(cx, |i, cx| i.set_value("submitted + newer", w, cx));
        })
    });
    h.settle();
    assert_eq!(state.borrow().comments.len(), 1);
    assert_eq!(state.borrow().comments[0].body, "submitted");
    assert_eq!(draft_text(&mut h, &r).as_deref(), Some("submitted + newer"));
    state.borrow_mut().add_error = Some("fixture persistence failure".into());
    h.cx.update(|w, cx| r.update(cx, |r, cx| r.save_draft(w, cx)));
    h.settle();
    assert_eq!(draft_text(&mut h, &r).as_deref(), Some("submitted + newer"));
    assert!(h.cx.update(|_, cx| r.read(cx).draft.as_ref().unwrap().error.is_some()));
    state.borrow_mut().add_error = None;
    h.cx.update(|w, cx| r.update(cx, |r, cx| r.save_draft(w, cx)));
    h.settle();
    assert_eq!(state.borrow().comments.len(), 2);
    assert_eq!(draft_text(&mut h, &r), None);
}

#[test]
fn b07_save_completion_after_navigation_keeps_the_other_draft() {
    let state = Rc::new(RefCell::new(Reviews::default()));
    let mut h = harness("b07-navigation", state.clone());
    let r = review(&mut h);
    open_draft_at(&mut h, &r, "a.rs", 1);
    set_draft_text(&mut h, &r, "save A");
    h.cx.update(|w, cx| r.update(cx, |r, cx| r.save_draft(w, cx)));
    open_draft_at(&mut h, &r, "b.rs", 2);
    set_draft_text(&mut h, &r, "keep B");
    h.settle();
    assert_eq!(draft_text(&mut h, &r).as_deref(), Some("keep B"));
    open_draft_at(&mut h, &r, "a.rs", 1);
    assert_eq!(
        draft_text(&mut h, &r).as_deref(),
        Some(""),
        "saved A must not reappear as unsaved"
    );
    assert_eq!(state.borrow().comments.len(), 1);
}

/// J: opening, F5, Ctrl+Shift+C → Enter and Ctrl+Shift+Enter send what they
/// sent before, once each and in this order; the keys move files and toggle
/// the comment column.
#[test]
fn keyboard_review_sends_the_same_requests() {
    let s = Rc::new(RefCell::new(Reviews::default()));
    s.borrow_mut()
        .sends
        .push(Ok(delivery("d1", DeliveryState::Queued, &["c1"])));
    let mut h = harness("review-qa-wire", s.clone());
    assert_eq!(
        requests(&h, 0),
        OPEN_READS,
        "open reads diff, comments, deliveries"
    );
    let r = review(&mut h);
    assert_eq!(h.cx.update(|_, cx| r.read(cx).files.len()), 3);

    focus_review(&mut h, &r);
    let mark = h.backend.calls.len();
    h.keys("f5");
    assert_eq!(requests(&h, mark), OPEN_READS, "F5 re-reads all three");

    // Files by keyboard: Alt+PageDown / Alt+PageUp wrap around.
    let file = |h: &mut Harness| h.cx.update(|_, cx| r.read(cx).current_file);
    h.keys("alt-pagedown");
    assert_eq!(file(&mut h), 1);
    h.keys("alt-pageup alt-pageup");
    assert_eq!(file(&mut h), 2, "wraps to the last file");
    h.keys("alt-pagedown");
    assert_eq!(file(&mut h), 0);

    // No pointer: Ctrl+Shift+C opens a draft at the current file's first change.
    h.keys("ctrl-shift-c");
    assert!(
        h.focus_name().starts_with("review panel text input"),
        "draft focused: {}",
        h.focus_name()
    );
    let draft = h.cx.update(|_, cx| {
        r.read(cx)
            .draft
            .as_ref()
            .map(|d| (d.path.clone(), d.side, d.line, d.end_line))
    });
    assert_eq!(draft, Some(("README.md".to_string(), Side::New, 9, 9)));
    let mark = h.backend.calls.len();
    h.type_text("check this");
    h.keys("enter");
    assert_eq!(
        requests(&h, mark),
        [
            "review.comments.add {\"task\":\"sample/로그인-수정\",\"comments\":[{\"file\":\"README.md\",\"side\":\"new\",\"line\":9,\"body\":\"check this\",\"code\":\"- `docs/` — 한글 문서\\n\"}]}"
        ],
        "saved once with the quoted line"
    );
    assert!(h.cx.update(|_, cx| r.read(cx).draft.is_none()));
    assert_eq!(h.cx.update(|_, cx| r.read(cx).comments.len()), 1);

    // Nothing checked: Ctrl+Shift+Enter sends every open comment.
    focus_review(&mut h, &r);
    let mark = h.backend.calls.len();
    h.keys("ctrl-shift-enter");
    assert_eq!(
        requests(&h, mark),
        [
            "review.send {\"task\":\"sample/로그인-수정\",\"all_open\":true,\"dry_run\":false}",
            "review.comments.list {\"task\":\"sample/로그인-수정\"}",
        ],
        "one send, then the comments again"
    );
    assert_eq!(
        h.cx.update(|_, cx| r.read(cx).outcome.clone()),
        Some(SendOutcome::Delivery("d1".into()))
    );

    // Alt+C hides and shows the comment column (wide canvas: no drawer).
    assert!(h.bounds("review-comments").is_some());
    h.keys("alt-c");
    assert!(
        h.bounds("review-comments").is_none(),
        "Alt+C hides the column"
    );
    h.keys("alt-c");
    assert!(
        h.bounds("review-comments").is_some(),
        "Alt+C shows it again"
    );
}

/// B23 (W7): a comment's check box is a keyboard control. Once it has focus,
/// Space and Enter each toggle it exactly once (GPUI's native keyboard click, no
/// second key handler), and the card keeps its other buttons.
#[test]
fn b23_comment_check_box_toggles_once_per_key() {
    let s = Rc::new(RefCell::new(Reviews::default()));
    s.borrow_mut().comments = vec![comment("c1", 2, "first", CommentState::Open)];
    let mut h = harness("review-qa-check-box", s);
    let r = review(&mut h);
    let checked = |h: &mut Harness| h.cx.update(|_, cx| r.read(cx).checked.contains("c1"));
    let b = h.bounds("rv-chk:c1").expect("the check box is on screen");
    // The pointer focuses and toggles it (the click handler's own change).
    h.cx.simulate_click(
        point(
            b.origin.x + b.size.width / 2.,
            b.origin.y + b.size.height / 2.,
        ),
        Modifiers::none(),
    );
    h.settle();
    assert!(checked(&mut h), "click checks it");
    h.press("space");
    assert!(!checked(&mut h), "Space unchecks it (one toggle)");
    h.press("enter");
    assert!(checked(&mut h), "Enter checks it again (one toggle)");
    assert!(
        h.bounds("rv-chk:c1").is_some(),
        "the check box stays on screen"
    );
}

/// The accessibility node an element writes (what AccessKit hands to UIA).
fn node_of(element: impl IntoElement) -> gpui_kit::accesskit::Node {
    let element = element.into_element();
    let mut node = gpui_kit::accesskit::Node::new(element.a11y_role().unwrap_or(Role::Unknown));
    element.write_a11y_info(&mut node);
    node
}

/// The focus handle an element takes from a pointer press released elsewhere (focus,
/// no click).
fn press_focus(h: &mut Harness, mark: &str, at_corner: bool) -> FocusHandle {
    let b = h
        .bounds(mark)
        .unwrap_or_else(|| panic!("{mark} is on screen"));
    let at = if at_corner {
        point(b.origin.x + px(3.), b.origin.y + px(3.))
    } else {
        point(
            b.origin.x + b.size.width / 2.,
            b.origin.y + b.size.height / 2.,
        )
    };
    h.cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    h.cx.simulate_mouse_up(point(px(1.), px(1.)), MouseButton::Left, Modifiers::none());
    h.settle();
    h.focused().unwrap_or_else(|| panic!("{mark} takes focus"))
}

/// B23 (W7 round 2): with a seeded comment, Tab from the panel reaches the comment card
/// and then its check box. Enter on the card shows its line (the file switches once);
/// Space and Enter on the check box toggle it once each. The nodes UIA reads: the card
/// is a ListItem (name, 1 of 1), the box a CheckBox whose toggled state follows.
#[test]
fn b23_comment_card_and_check_box_by_tab() {
    let s = Rc::new(RefCell::new(Reviews::default()));
    let c1 = comment("c1", 2, "first", CommentState::Open);
    s.borrow_mut().comments = vec![c1.clone()];
    let mut h = harness("review-qa-card-tab", s);
    let r = review(&mut h);
    let card = press_focus(&mut h, "rv-card:c1", true);
    let chk = press_focus(&mut h, "rv-chk:c1", false);
    assert_ne!(
        card, chk,
        "the card and its check box are separate Tab stops"
    );
    assert!(
        !h.cx.update(|_, cx| r.read(cx).checked.contains("c1")),
        "focusing by a press does not toggle"
    );

    // Tab from the panel: the card comes first, its check box next.
    focus_review(&mut h, &r);
    let mut reached = None;
    for n in 1..=80 {
        h.press("tab");
        if h.focused().as_ref() == Some(&card) {
            reached = Some(n);
            break;
        }
    }
    assert!(reached.is_some(), "Tab reaches the comment card");

    // Enter on the card shows its line: the file list moves to the comment's file.
    let target = h.cx.update(|_, cx| {
        r.read(cx)
            .files
            .iter()
            .position(|f| f.path.as_ref() == c1.file)
            .expect("the comment's file is in the diff")
    });
    let other = h.cx.update(|_, cx| (target + 1) % r.read(cx).files.len());
    h.cx.update(|_, cx| r.update(cx, |p, _| p.current_file = other));
    h.press("enter");
    assert_eq!(h.cx.update(|_, cx| r.read(cx).current_file), target);
    assert_eq!(
        h.focused().as_ref(),
        Some(&card),
        "Enter keeps focus on the card"
    );

    h.press("tab");
    assert_eq!(
        h.focused().as_ref(),
        Some(&chk),
        "Tab moves on to the check box"
    );
    let checked = |h: &mut Harness| h.cx.update(|_, cx| r.read(cx).checked.contains("c1"));
    h.press("space");
    assert!(checked(&mut h), "Space checks it once");
    h.press("enter");
    assert!(!checked(&mut h), "Enter unchecks it once");
    assert_eq!(h.focused().as_ref(), Some(&chk), "the box keeps focus");

    // What UIA reads from the same elements the panel renders.
    let item = node_of(super::view::comment_item(&c1, 0, 1));
    assert_eq!(item.role(), Role::ListItem);
    assert!(
        item.label().is_some_and(|l| l.contains("c1")),
        "{:?}",
        item.label()
    );
    assert_eq!(item.position_in_set(), Some(0), "UIA reads 1 of 1");
    let name: SharedString = "보내기에 포함 · c1".into();
    for (on, toggled) in [
        (true, gpui_kit::accesskit::Toggled::True),
        (false, gpui_kit::accesskit::Toggled::False),
    ] {
        let node = node_of(super::view::check_box(
            "chk".into(),
            on,
            name.clone(),
            |_| {},
        ));
        assert_eq!(node.role(), Role::CheckBox);
        assert_eq!(node.toggled(), Some(toggled));
        assert_eq!(node.label(), Some("보내기에 포함 · c1"));
    }
}

/// B: a queued delivery that goes out is reported once (event, repeated
/// event, then a re-read), a failed one once as a warning, and an
/// unconfirmed submit once; every event re-reads the comments.
#[test]
fn queued_delivery_is_reported_once() {
    let s = Rc::new(RefCell::new(Reviews::default()));
    s.borrow_mut().comments = vec![
        comment("c1", 2, "first", CommentState::Queued),
        comment("c2", 3, "second", CommentState::Queued),
    ];
    s.borrow_mut().deliveries = vec![
        delivery("d1", DeliveryState::Queued, &["c1"]),
        delivery("d2", DeliveryState::Queued, &["c2"]),
    ];
    let mut h = harness("review-qa-delivery", s.clone());
    let r = review(&mut h);
    assert!(
        toasts(&mut h).is_empty(),
        "loading queued deliveries says nothing"
    );

    let mark = h.backend.calls.len();
    s.borrow_mut().deliveries[0].state = DeliveryState::Delivered;
    deliver(
        &mut h,
        delivery("d1", DeliveryState::Delivered, &["c1"]),
        None,
    );
    let delivered = (
        ToastKind::Success,
        "전달됨 리뷰 · sample/로그인-수정".to_string(),
        "d1 · 의견 1개 · w1에 전달 (작업 중)".to_string(),
    );
    assert_eq!(toasts(&mut h), std::slice::from_ref(&delivered));
    assert_eq!(
        requests(&h, mark),
        ["review.comments.list {\"task\":\"sample/로그인-수정\"}"]
    );

    // The same event again, then a re-read that agrees: no second toast.
    let mark = h.backend.calls.len();
    deliver(
        &mut h,
        delivery("d1", DeliveryState::Delivered, &["c1"]),
        None,
    );
    focus_review(&mut h, &r);
    h.keys("f5");
    assert_eq!(
        toasts(&mut h),
        std::slice::from_ref(&delivered),
        "reported once"
    );
    assert_eq!(
        requests(&h, mark),
        [
            "review.comments.list {\"task\":\"sample/로그인-수정\"}",
            "task.diff {\"task\":\"sample/로그인-수정\"}",
            "review.comments.list {\"task\":\"sample/로그인-수정\"}",
            "review.deliveries {\"task\":\"sample/로그인-수정\"}",
        ]
    );

    // A queued delivery that fails: one warning.
    let mut failed = delivery("d2", DeliveryState::Failed, &["c2"]);
    failed.error = Some("terminal exited".into());
    s.borrow_mut().deliveries[1] = failed.clone();
    deliver(&mut h, failed.clone(), None);
    deliver(&mut h, failed, None);
    let t = toasts(&mut h);
    assert_eq!(
        t[1..],
        [(
            ToastKind::Warning,
            "전달 안 됨 리뷰 · sample/로그인-수정".to_string(),
            "d2 · 실패: terminal exited".to_string(),
        )]
    );

    // v8 submit check: an unconfirmed Enter warns once and offers Enter.
    let check = |state| SubmitCheck {
        state,
        enters: 2,
        signal: None,
        entered_ms: None,
        settled_ms: None,
    };
    deliver(
        &mut h,
        delivery("d1", DeliveryState::Delivered, &["c1"]),
        Some(check(SubmitState::Unconfirmed)),
    );
    deliver(
        &mut h,
        delivery("d1", DeliveryState::Delivered, &["c1"]),
        Some(check(SubmitState::Unconfirmed)),
    );
    let t = toasts(&mut h);
    assert_eq!(
        t[2..],
        [(
            ToastKind::Warning,
            "리뷰 제출 확인 안 됨".to_string(),
            "sample/로그인-수정 · d1: 에이전트 입력칸을 확인하고 Enter를 누르세요".to_string(),
        )],
        "unconfirmed is said once"
    );
    assert!(
        h.bounds("rv-submit-w0").is_some(),
        "the submit line is shown"
    );
    h.cx.update(|_, cx| r.update(cx, |p, cx| p.press_enter("w1", cx)));
    h.settle();
    assert_eq!(h.backend.typed_text("w1"), "\r", "one Enter to the agent");
}

/// B: a refused send keeps the instructions and the checked comments and
/// says why under the send box; the next send that goes through clears both.
/// A failed comment save keeps the draft's text, says why under it and in a
/// toast, and Enter retries it.
#[test]
fn refused_send_keeps_the_instructions_and_checks() {
    let s = Rc::new(RefCell::new(Reviews::default()));
    s.borrow_mut().comments = vec![
        comment("c1", 2, "first", CommentState::Open),
        comment("c2", 3, "second", CommentState::Open),
    ];
    s.borrow_mut().sends = vec![
        Err(SourceError {
            code: Some(orch_codes::AGENT_BLOCKED),
            message: "agent is blocked:question".into(),
        }),
        Ok(delivery("d1", DeliveryState::Queued, &["c1"])),
    ];
    let mut h = harness("review-qa-refused", s.clone());
    let r = review(&mut h);
    focus_review(&mut h, &r);
    h.cx.update(|window, cx| r.update(cx, |p, cx| p.instructions_focus(window, cx)));
    h.settle();
    h.type_text("run tests first");
    h.cx.update(|_, cx| {
        r.update(cx, |p, cx| {
            p.checked.insert("c1".into());
            cx.notify();
        })
    });
    h.settle();

    let mark = h.backend.calls.len();
    h.keys("ctrl-shift-enter");
    assert_eq!(
        requests(&h, mark),
        [
            "review.send {\"task\":\"sample/로그인-수정\",\"comment_ids\":[\"c1\"],\"all_open\":false,\"instructions\":\"run tests first\",\"dry_run\":false}",
            "review.comments.list {\"task\":\"sample/로그인-수정\"}",
        ]
    );
    let refused = "보낼 수 없습니다. 에이전트 응답 대기: agent is blocked:question".to_string();
    assert_eq!(
        toasts(&mut h),
        [(
            ToastKind::Warning,
            "sample/로그인-수정에 리뷰를 보내지 못했습니다".to_string(),
            refused.clone()
        )]
    );
    assert_eq!(
        instructions(&mut h, &r),
        "run tests first",
        "instructions kept"
    );
    let checked: Vec<String> =
        h.cx.update(|_, cx| r.read(cx).checked.iter().cloned().collect());
    assert_eq!(checked, ["c1"], "the check stays");
    assert_eq!(
        h.cx.update(|_, cx| r.read(cx).outcome.clone()),
        Some(SendOutcome::Refused(refused))
    );
    assert!(h.bounds("rv-outcome-w0").is_some(), "the refusal is shown");

    h.keys("ctrl-shift-enter");
    assert_eq!(
        instructions(&mut h, &r),
        "",
        "a delivery clears the instructions"
    );
    assert!(h.cx.update(|_, cx| r.read(cx).checked.is_empty()));
    assert!(h.bounds("rv-outcome-w0").is_none());
    assert!(
        h.bounds("rv-delivery-w0").is_some(),
        "the delivery line is shown"
    );
    assert_eq!(
        toasts(&mut h)[1],
        (
            ToastKind::Info,
            "sample/로그인-수정에 리뷰 전송을 예약했습니다".to_string(),
            "d1 · 의견 1개 · 에이전트 대기 중 전송 예약 (이전 작업 중)".to_string(),
        )
    );

    // A comment podd does not store: one request, an error toast, and the
    // draft stays with its text and the reason under it (fx-app: it used to
    // close and lose the text).
    s.borrow_mut().add_error = Some("disk full".into());
    focus_review(&mut h, &r);
    h.keys("ctrl-shift-c");
    h.type_text("kept");
    let mark = h.backend.calls.len();
    h.keys("enter");
    assert_eq!(requests(&h, mark).len(), 1);
    assert_eq!(
        toasts(&mut h)[2],
        (
            ToastKind::Error,
            "의견을 저장하지 못했습니다".to_string(),
            "disk full".to_string()
        )
    );
    // Trimmed: the headless platform types Enter's "\n" after the submit
    // propagates (Windows drops control characters); the save trims too.
    let draft = |h: &mut Harness| {
        h.cx.update(|_, cx| {
            r.read(cx).draft.as_ref().map(|d| {
                (
                    d.input.read(cx).value().trim().to_string(),
                    d.saving,
                    d.error.clone(),
                )
            })
        })
    };
    assert_eq!(
        draft(&mut h),
        Some(("kept".to_string(), false, Some("disk full".to_string()))),
        "the draft keeps the text and the reason"
    );
    assert!(
        h.bounds("rv-draft-error-w0").is_some(),
        "the reason is shown under the draft"
    );

    // Enter again retries the same comment; once podd stores it the draft closes.
    s.borrow_mut().add_error = None;
    let mark = h.backend.calls.len();
    let before = h.cx.update(|_, cx| r.read(cx).comments.len());
    h.keys("enter");
    assert_eq!(
        requests(&h, mark),
        [
            "review.comments.add {\"task\":\"sample/로그인-수정\",\"comments\":[{\"file\":\"README.md\",\"side\":\"new\",\"line\":9,\"body\":\"kept\",\"code\":\"- `docs/` — 한글 문서\\n\"}]}"
        ]
    );
    assert_eq!(draft(&mut h), None, "a stored comment closes the draft");
    assert!(h.bounds("rv-draft-error-w0").is_none());
    assert_eq!(h.cx.update(|_, cx| r.read(cx).comments.len()), before + 1);
    assert_eq!(toasts(&mut h).len(), 3, "no new toast");
}

/// B: the comment column keeps its width with side-by-side on and off, the
/// Review keeps focus, and a long Korean comment wraps between words inside
/// the column.
#[test]
fn split_keeps_the_column_width_focus_and_word_wrap() {
    let s = Rc::new(RefCell::new(Reviews::default()));
    s.borrow_mut().comments = vec![comment(
        "c1",
        2,
        "이 함수는 입력 문자열을 두 번 읽으므로 큰 파일에서 느려질 수 있습니다 한 번만 읽도록 바꿔 주세요",
        CommentState::Open,
    )];
    let mut h = harness("review-qa-split", s);
    let r = review(&mut h);
    focus_review(&mut h, &r);
    let focus = h.cx.update(|_, cx| r.read(cx).focus_handle());
    let column = h.bounds("review-comments").expect("comment column");
    let columns = h.bounds("review-columns").expect("Review columns");
    assert_eq!(f32::from(column.size.width), super::COMMENTS_W);

    let words = |h: &mut Harness| {
        let col = h.bounds("review-comments").expect("comment column");
        let mut rows = Vec::new();
        for i in 0.. {
            let Some(b) = h.bounds(&format!("rv-body-w{i}")) else {
                break;
            };
            assert!(f32::from(b.size.height) < 24., "word {i} on one line {b:?}");
            assert!(
                b.left() >= col.left() - px(0.5) && b.right() <= col.right() + px(0.5),
                "word {i} inside the column"
            );
            if !rows.contains(&b.top()) {
                rows.push(b.top());
            }
        }
        rows.len()
    };
    assert!(words(&mut h) >= 2, "the comment wraps between words");

    for split in [true, false] {
        h.cx.update(|_, cx| r.update(cx, |p, cx| p.set_split(split, cx)));
        h.settle();
        let (on, wrap) = h.cx.update(|_, cx| (r.read(cx).split, r.read(cx).wrap));
        assert_eq!((on, wrap), (split, split), "side by side wraps lines");
        assert_eq!(h.bounds("review-comments"), Some(column), "split {split}");
        assert_eq!(h.bounds("review-columns"), Some(columns), "split {split}");
        assert!(
            h.is_focused(&focus),
            "split {split}: focus stays in the Review"
        );
        assert!(words(&mut h) >= 2, "split {split}: still wraps");
    }
}
