//! Domain-preserving status presentation. UI staleness is never an AgentState.
use crate::components::{Icon, icon, icon_sized};
use crate::tokens::{SPACE, WEIGHT_REGULAR, WEIGHT_STRONG, color};
use crate::{Mode, StatusEmphasis, Tokens};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{Animation, AnimationExt, IntoElement, Transformation, radians};
use gpui_kit::{
    Div, ElementId, FontWeight, InteractiveElement, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, div, px,
};
use pod_status::{AgentState, BlockedKind, Snapshot, Source};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Muted,
    Secondary,
    Info,
    Warning,
    Success,
    Danger,
}
impl Tone {
    pub fn colors(self, t: Tokens) -> (u32, u32) {
        match self {
            Self::Muted => (t.text_muted, t.bg_chrome),
            Self::Secondary => (t.text_secondary, t.bg_chrome),
            Self::Info => (t.info_fg, t.info_bg),
            Self::Warning => (t.warning_fg, t.warning_bg),
            Self::Success => (t.success_fg, t.success_bg),
            Self::Danger => (t.danger_fg, t.danger_bg),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusVisual {
    pub icon: Icon,
    pub label: &'static str,
    pub tone: Tone,
}
pub fn status_visual(state: AgentState) -> StatusVisual {
    let (icon, label, tone) = match state {
        AgentState::Idle => (Icon::Circle, "대기", Tone::Muted),
        AgentState::Working => (Icon::LoaderCircle, "작업 중", Tone::Info),
        AgentState::Blocked(BlockedKind::Permission) => {
            (Icon::ShieldQuestion, "승인 필요", Tone::Warning)
        }
        AgentState::Blocked(BlockedKind::Question) => {
            (Icon::MessageCircleQuestion, "답변 필요", Tone::Warning)
        }
        AgentState::Blocked(BlockedKind::Auth) => (Icon::LockKeyhole, "로그인 필요", Tone::Warning),
        AgentState::Blocked(BlockedKind::Other) => {
            (Icon::TriangleAlert, "확인 필요", Tone::Warning)
        }
        AgentState::Done => (Icon::CircleCheck, "완료", Tone::Success),
        AgentState::Error => (Icon::OctagonX, "오류", Tone::Danger),
        AgentState::Unknown => (Icon::CircleHelp, "상태 미확인", Tone::Secondary),
        AgentState::Exited => (Icon::Square, "종료", Tone::Muted),
    };
    StatusVisual { icon, label, tone }
}
/// How loudly a state speaks (DESIGN.md › 상태 강조). Everything that waits on a person
/// (approval, an answer, a login, a check) and errors are the seal; working, idle and
/// unknown stay calm ink; done and a clean exit settle to grey.
pub fn status_emphasis(state: AgentState) -> StatusEmphasis {
    match state {
        AgentState::Blocked(_) | AgentState::Error => StatusEmphasis::Attention,
        AgentState::Done | AgentState::Exited => StatusEmphasis::Settled,
        AgentState::Idle | AgentState::Working | AgentState::Unknown => StatusEmphasis::Calm,
    }
}

/// The mark alone at `size` (12 meta / 14 / 16 rows), coloured by emphasis:
/// calm = the outlined Lucide glyph in `text.secondary`, settled = `text.muted`,
/// attention = the seal, a filled `radius.control` square in `danger.fg` with the glyph
/// stamped in `bg.surface`. Approval and error differ by glyph (shield vs octagon).
pub fn status_glyph(glyph: Icon, emphasis: StatusEmphasis, size: f32, mode: Mode) -> Div {
    let t = Tokens::for_mode(mode);
    match emphasis {
        StatusEmphasis::Attention => {
            let seal = t.seal();
            div()
                .size(px(size + 2.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(crate::themes::metrics()
                    .radius
                    .control
                    .min((size + 2.) / 4.)))
                .bg(color(seal.fill))
                .child(icon_sized(glyph, size - 4., seal.glyph))
        }
        _ => div()
            .size(px(size + 2.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(icon_sized(glyph, size, t.status_fg(emphasis))),
    }
}

/// The status mark component (W5): glyph + word, driven by [`StatusEmphasis`].
/// The word is always there for attention (seal + strong word); calm and settled
/// marks may hide it in dense rows ([`StatusMark::icon_only`]), keeping it as the
/// accessible name and tooltip.
pub struct StatusMark {
    pub id: ElementId,
    pub glyph: Icon,
    pub emphasis: StatusEmphasis,
    pub label: SharedString,
    /// Accessible name/tooltip when longer than the label (provenance, counts).
    pub name: Option<SharedString>,
    pub size: f32,
    pub show_label: bool,
    /// Spin the glyph (working, not stale, motion allowed).
    pub spin: bool,
}
impl StatusMark {
    pub fn new(
        id: impl Into<ElementId>,
        glyph: Icon,
        emphasis: StatusEmphasis,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            glyph,
            emphasis,
            label: label.into(),
            name: None,
            size: 14.,
            show_label: true,
            spin: false,
        }
    }
    /// The mark of an agent state: its own glyph, word and emphasis.
    pub fn for_state(id: impl Into<ElementId>, state: AgentState) -> Self {
        let v = status_visual(state);
        Self::new(id, v.icon, status_emphasis(state), v.label)
    }
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
    /// Hide the word for calm/settled marks in dense rows (attention keeps it).
    pub fn icon_only(mut self) -> Self {
        self.show_label = false;
        self
    }
    pub fn spin(mut self, spin: bool) -> Self {
        self.spin = spin;
        self
    }
    pub fn render(self, mode: Mode) -> Stateful<Div> {
        let t = Tokens::for_mode(mode);
        let attention = self.emphasis == StatusEmphasis::Attention;
        let name = self.name.clone().unwrap_or_else(|| self.label.clone());
        let tip = name.clone();
        let mark = if self.spin && !attention {
            div()
                .size(px(self.size + 2.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    icon_sized(self.glyph, self.size, t.status_fg(self.emphasis)).with_animation(
                        "working",
                        Animation::new(std::time::Duration::from_millis(
                            crate::tokens::ACTIVITY_MS,
                        ))
                        .repeat(),
                        |svg, phase| {
                            svg.with_transformation(Transformation::rotate(radians(
                                phase * std::f32::consts::TAU,
                            )))
                        },
                    ),
                )
                .into_any_element()
        } else {
            status_glyph(self.glyph, self.emphasis, self.size, mode).into_any_element()
        };
        div()
            .id(self.id)
            .role(gpui_kit::Role::Status)
            .aria_label(name)
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(SPACE[1] + 2.))
            .whitespace_nowrap()
            .text_color(color(if attention {
                t.text_primary
            } else {
                t.status_fg(self.emphasis)
            }))
            .font_weight(FontWeight(if attention {
                WEIGHT_STRONG
            } else {
                WEIGHT_REGULAR
            } as f32))
            .child(mark)
            .when(self.show_label || attention, |d| d.child(self.label))
            .tooltip(move |w, cx| {
                gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
            })
    }
}

#[derive(Clone, Debug)]
pub struct StatusBadge {
    pub state: AgentState,
    pub root_state: AgentState,
    pub source: Option<Source>,
    pub confidence: f32,
    pub running_children: usize,
    pub exit_code: Option<i32>,
    pub final_state: Option<AgentState>,
    pub stale_since: Option<String>,
}
impl StatusBadge {
    pub fn from_snapshot(s: &Snapshot) -> Self {
        Self {
            state: s.display_state(),
            root_state: s.state,
            source: s.source,
            confidence: s.confidence,
            running_children: s.running_children,
            exit_code: None,
            final_state: s.final_state,
            stale_since: None,
        }
    }
    pub fn fixture(state: AgentState) -> Self {
        Self {
            state,
            root_state: state,
            source: Some(Source::Hook),
            confidence: 0.95,
            running_children: 0,
            exit_code: None,
            final_state: None,
            stale_since: None,
        }
    }
    pub fn label(&self) -> String {
        let mut label = if self.state == AgentState::Exited {
            match self.exit_code {
                Some(c) if c != 0 => format!("실패 종료 ({c})"),
                Some(c) => format!("종료 ({c})"),
                None => "종료 중…".into(),
            }
        } else {
            status_visual(self.state).label.into()
        };
        if self.running_children > 0
            && self.state != AgentState::Working
            && self.state != AgentState::Exited
        {
            label.push_str(&format!(" · 하위 {} 작업 중", self.running_children));
        }
        if self.confidence < 0.8 && self.state != AgentState::Exited {
            label.push_str(" · 추정");
        }
        if let Some(last) = &self.stale_since {
            label.push_str(&format!(" · 연결 끊김 · 마지막 확인 {last}"));
        }
        label
    }
    pub fn detail(&self) -> String {
        format!(
            "{} · 출처: {} · 신뢰도: {:.0}% · 상위: {} · 마지막: {}",
            self.label(),
            match self.source {
                Some(Source::Hook) => "hook",
                Some(Source::Osc) => "osc",
                Some(Source::Heuristic) => "heuristic",
                Some(Source::Mod) => "mod",
                Some(Source::Process) => "process",
                None => "unknown",
            },
            self.confidence * 100.,
            status_visual(self.root_state).label,
            self.final_state
                .map(|s| status_visual(s).label)
                .unwrap_or("—")
        )
    }
    pub fn render(&self, mode: Mode) -> Stateful<Div> {
        self.render_with_motion(mode, true)
    }
    /// Emphasis of this badge: [`status_emphasis`], except that a failed exit is attention.
    pub fn emphasis(&self) -> StatusEmphasis {
        if self.state == AgentState::Exited && self.exit_code.is_some_and(|c| c != 0) {
            StatusEmphasis::Attention
        } else {
            status_emphasis(self.state)
        }
    }
    /// Icon of this state (a failed exit draws the error octagon).
    fn icon(&self) -> Icon {
        if self.emphasis() == StatusEmphasis::Attention && self.state == AgentState::Exited {
            Icon::OctagonX
        } else {
            status_visual(self.state).icon
        }
    }
    /// Colour and icon of this state (worker rows draw the icon on the left, docs/10 §D4.6).
    /// Prefer [`Self::mark`], which draws the seal for attention.
    pub fn glyph(&self, mode: Mode) -> (Icon, u32) {
        (
            self.icon(),
            Tokens::for_mode(mode).status_fg(self.emphasis()),
        )
    }
    /// Just the mark (seal for attention) at `size`, for rows that place it themselves.
    pub fn mark(&self, size: f32, mode: Mode) -> Div {
        status_glyph(self.icon(), self.emphasis(), size, mode)
    }
    /// The [`StatusMark`] of this badge: word, emphasis, full provenance as the name.
    pub fn status_mark(&self, id: impl Into<ElementId>) -> StatusMark {
        StatusMark::new(id, self.icon(), self.emphasis(), self.label()).name(self.detail())
    }
    /// [`Self::render_compact`] without the leading icon (the row shows it on the left).
    pub fn render_compact_text(&self, mode: Mode) -> Stateful<Div> {
        self.compact(mode, false)
    }
    /// Dense rows retain the full provenance in their accessible name and tooltip.
    pub fn render_compact(&self, mode: Mode) -> Stateful<Div> {
        self.compact(mode, true)
    }
    fn compact(&self, mode: Mode, with_icon: bool) -> Stateful<Div> {
        let t = Tokens::for_mode(mode);
        let visual = status_visual(self.state);
        let emphasis = self.emphasis();
        let attention = emphasis == StatusEmphasis::Attention;
        let fg = if attention {
            t.text_primary
        } else {
            t.status_fg(emphasis)
        };
        let text = if self.state == AgentState::Unknown {
            "미확인".to_string()
        } else if self.state == AgentState::Exited {
            self.label()
        } else {
            format!(
                "{}{}",
                visual.label,
                if self.confidence < 0.8 { " ≈" } else { "" }
            )
        };
        let detail = self.detail();
        div()
            .id(SharedString::from(detail.clone()))
            .role(gpui_kit::Role::Status)
            .aria_label(detail.clone())
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(SPACE[1] + 2.))
            .whitespace_nowrap()
            .text_color(color(fg))
            .text_size(px(crate::tokens::TYPE_MIN))
            .font_weight(FontWeight(if attention {
                WEIGHT_STRONG
            } else {
                WEIGHT_REGULAR
            } as f32))
            .children(with_icon.then(|| self.mark(14., mode)))
            .child(text)
            .children(
                self.stale_since
                    .as_ref()
                    .map(|_| icon(Icon::WifiOff, t.text_secondary)),
            )
            .tooltip(move |w, cx| {
                gpui_kit::component::tooltip::Tooltip::new(detail.clone())
                    .mt(px(28.))
                    .build(w, cx)
            })
    }
    /// Animate only visible working state; stale/reduced-motion stays a static arc.
    pub fn render_with_motion(&self, mode: Mode, reduced: bool) -> Stateful<Div> {
        let t = Tokens::for_mode(mode);
        let spin = self.state == AgentState::Working && self.stale_since.is_none() && !reduced;
        let mut row = self
            .status_mark(SharedString::from(self.detail()))
            .spin(spin)
            .render(mode);
        if self.stale_since.is_some() {
            row = row.child(icon(Icon::WifiOff, t.text_secondary));
        }
        row
    }
}
/// Counts unique terminal IDs; does not also count their embedded subrecords.
#[derive(Default, Clone, Debug)]
pub struct StatusSummary {
    pub total: usize,
    pub working: usize,
    pub blocked: usize,
    pub error: usize,
    pub unknown: usize,
    pub idle: usize,
    pub done: usize,
    pub exited: usize,
    /// Common code only when all exited terminals have the same known code.
    pub exit_code: Option<i32>,
}
impl StatusSummary {
    pub fn from_terminals<'a>(rows: impl IntoIterator<Item = (&'a str, &'a StatusBadge)>) -> Self {
        let mut seen = std::collections::HashSet::new();
        let mut s = Self::default();
        for (id, b) in rows {
            if !seen.insert(id) {
                continue;
            }
            s.total += 1;
            match b.state {
                AgentState::Working => s.working += 1,
                AgentState::Blocked(_) => s.blocked += 1,
                AgentState::Error => s.error += 1,
                AgentState::Unknown => s.unknown += 1,
                AgentState::Idle => s.idle += 1,
                AgentState::Done => s.done += 1,
                AgentState::Exited => {
                    s.exit_code = if s.exited == 0 || s.exit_code == b.exit_code {
                        b.exit_code
                    } else {
                        None
                    };
                    s.exited += 1;
                }
            }
        }
        s
    }
    /// Presentation priority from design v1, intentionally not engine aggregate().
    pub fn priority(&self) -> Option<AgentState> {
        if self.total == 0 {
            return None;
        }
        for (count, state) in [
            (self.error, AgentState::Error),
            (self.blocked, AgentState::Blocked(BlockedKind::Other)),
            (self.working, AgentState::Working),
            (self.unknown, AgentState::Unknown),
            (self.idle, AgentState::Idle),
        ] {
            if count > 0 {
                return Some(state);
            }
        }
        if self.done == self.total {
            Some(AgentState::Done)
        } else if self.exited == self.total {
            Some(AgentState::Exited)
        } else {
            None
        }
    }
    pub fn label(&self) -> String {
        format!(
            "작업 중 {} · 응답 {} · 오류 {} · 미확인 {} · 대기 {} · 완료 {} · 종료 {}",
            self.working, self.blocked, self.error, self.unknown, self.idle, self.done, self.exited
        )
    }
    pub fn response_count(&self) -> String {
        if self.blocked > 99 {
            "99+".into()
        } else {
            self.blocked.to_string()
        }
    }
    pub fn render(&self, mode: Mode) -> Div {
        div()
            .text_size(px(12.))
            .text_color(color(Tokens::for_mode(mode).text_secondary))
            .child(self.label())
    }
}
