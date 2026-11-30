//! A default VT palette, never derived from ThemeColor or applied to truecolor output.
use crate::{Mode, Tokens};
#[derive(Clone, Copy, Debug)]
pub struct TerminalPalette {
    pub background: u32,
    pub foreground: u32,
    pub selection: u32,
    pub cursor: u32,
    pub ansi: [u32; 16],
}
/// ANSI 0–15 on dark terminal backgrounds (every dark and hc-dark palette).
pub const ANSI_DARK: [u32; 16] = [
    0x1e2127, 0xe06c75, 0x98c379, 0xd19a66, 0x61afef, 0xc678dd, 0x56b6c2, 0xabb2bf, 0x5c6370,
    0xff8c95, 0xb8e399, 0xf1ba86, 0x81cfff, 0xe698fd, 0x76d6e2, 0xffffff,
];
/// ANSI 0–15 on light terminal backgrounds. Bright cyan (14) was `0x25818e`, 4.30:1 on warm/light
/// `#FBF8F3` and 4.33:1 on ink-seal's hanji `#FBF9F4`; W4 (B24) darkened it to clear 4.5:1 everywhere.
pub const ANSI_LIGHT: [u32; 16] = [
    0x243246, 0xa52239, 0x286b36, 0x805200, 0x205ca5, 0x85409a, 0x176877, 0xc8d0dc, 0x596a80,
    0xc6344d, 0x367f44, 0x976600, 0x3274bf, 0x9a53ae, 0x257d8a, 0xffffff,
];
/// The chromatic ANSI entries (red … cyan, normal and bright) that carry text in program output.
/// Black/white/greys (0, 7, 8, 15) are background-like and not gated.
pub const ANSI_CHROMATIC: [usize; 12] = [1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14];

impl TerminalPalette {
    pub fn for_mode(mode: Mode) -> Self {
        Self::from_tokens(&Tokens::for_mode(mode), mode)
    }
    /// The VT palette of a resolved token set; `mode` picks the ANSI table (high contrast
    /// uses the table of its own lightness).
    pub fn from_tokens(t: &Tokens, mode: Mode) -> Self {
        Self {
            background: t.terminal_bg,
            foreground: t.terminal_fg,
            selection: t.terminal_selection,
            cursor: t.terminal_cursor,
            ansi: match mode {
                Mode::Dark => ANSI_DARK,
                Mode::Light => ANSI_LIGHT,
            },
        }
    }
    /// B24: chromatic ANSI colours below 4.5:1 on `terminal.bg` (empty = passes).
    pub fn ansi_contrast_failures(&self, label: &str) -> Vec<String> {
        ANSI_CHROMATIC
            .iter()
            .filter_map(|&i| {
                let r = crate::tokens::contrast(self.ansi[i], self.background);
                (r < 4.5).then(|| {
                    format!(
                        "{label}: ansi {i} #{:06X} on terminal.bg #{:06X} = {r:.2} < 4.5",
                        self.ansi[i], self.background
                    )
                })
            })
            .collect()
    }
    pub fn indexed(&self, i: u8) -> u32 {
        match i {
            0..=15 => self.ansi[i as usize],
            16..=231 => {
                let i = i - 16;
                let c = |v: u8| if v == 0 { 0 } else { 55 + v as u32 * 40 };
                (c(i / 36) << 16) | (c(i / 6 % 6) << 8) | c(i % 6)
            }
            _ => {
                let v = 8 + (i as u32 - 232) * 10;
                (v << 16) | (v << 8) | v
            }
        }
    }
}
