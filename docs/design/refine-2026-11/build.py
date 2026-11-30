"""W3 visual directions: writes each direction's user theme JSON and audits its contrast.

Run from the repository root: `python -I docs/design/refine-2026-11/build.py`

- Writes `<direction>/theme.json` (a user theme, `"extends": "quiet"`, docs/10 §D5.2).
- Audits every dark/light palette with the same luminance/ratio formula and pair list as
  `tools/themes/gen.py` (`pairs`, `ratio`; also `tools/visual/contrast.py` and
  `pod_ui::themes::contrast_pairs`), plus the extra pairs W3 must meet: text, status text,
  accent, focus and control borders on `bg.pressed`, and focus and control borders on
  `bg.hover` / `bg.selected`. Writes `contrast.json`; exits 1 on any failure.
- High-contrast palettes are inherited from `quiet` unchanged and are not re-audited here.
"""
from pathlib import Path
import importlib.util
import json
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
spec = importlib.util.spec_from_file_location('pod_theme_gen', ROOT / 'tools/themes/gen.py')
gen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gen)

# ---------------------------------------------------------------------------
# A · 한지 위의 인주 (Seal on Hanji): warm paper and ink, tonal layers, one vermilion signal.
INK_SEAL = {
    'id': 'ink-seal', 'name': '한지 위의 인주',
    'surface': 'layered', 'gap': 6, 'shadow': 'soft',
    'density': {'row': 30, 'titlebar': 38, 'tabbar': 32, 'panel_header': 30, 'statusbar': 26, 'sidebar': 256, 'ui_font': 14},
    'radius': {'control': 6, 'card': 10, 'overlay': 12},
    'icon_stroke': 1.75, 'focus_width': 2, 'border_width': 1,
    'colors': {
        'light': {
            'bg.canvas': '#E2DCCF', 'bg.chrome': '#FBF9F4', 'bg.surface': '#FBF9F4', 'bg.raised': '#FFFDF8',
            'bg.overlay': '#FFFDF8', 'bg.hover': '#E3DDD1', 'bg.pressed': '#D9D2C4', 'bg.selected': '#DEE2EC',
            'border.subtle': '#DCD5C8', 'border.strong': '#C4BCAD', 'border.control': '#7D7568',
            'text.primary': '#1E1A15', 'text.secondary': '#463F36', 'text.muted': '#575046', 'text.disabled': '#A1998B',
            'accent.fg': '#2B4787', 'focus.ring': '#2B4787',
            'action.primary.bg': '#2E4B8E', 'action.primary.hover': '#29437F', 'action.primary.pressed': '#243B70',
            'action.primary.fg': '#FFFFFF',
            'success.fg': '#2B6141', 'success.bg': '#E3ECDC', 'warning.fg': '#7A5000', 'warning.bg': '#F4E8D0',
            'danger.fg': '#A8241C', 'danger.bg': '#F7E1DB', 'info.fg': '#285677', 'info.bg': '#DFE8EE',
            'diff.add.bg': '#E2ECDA', 'diff.add.fg': '#285E3D', 'diff.del.bg': '#F6E0DA', 'diff.del.fg': '#9E241D',
            'terminal.bg': '#FBF9F4', 'terminal.fg': '#28231C', 'terminal.selection': '#DEE2EC', 'terminal.cursor': '#2B4787',
            'scrim': '#2A201433',
        },
        'dark': {
            'bg.canvas': '#0D0C0A', 'bg.chrome': '#1D1A16', 'bg.surface': '#1D1A16', 'bg.raised': '#24211C',
            'bg.overlay': '#2A2621', 'bg.hover': '#2B2722', 'bg.pressed': '#34302A', 'bg.selected': '#222A3B',
            'border.subtle': '#2E2A24', 'border.strong': '#423C33', 'border.control': '#857D70',
            'text.primary': '#EDE7DC', 'text.secondary': '#C2BAAD', 'text.muted': '#A9A194', 'text.disabled': '#645D53',
            'accent.fg': '#A3B8EA', 'focus.ring': '#92ABE6',
            'action.primary.bg': '#546FAF', 'action.primary.hover': '#4D66A1', 'action.primary.pressed': '#475D93',
            'action.primary.fg': '#FFFFFF',
            'success.fg': '#86C9A0', 'success.bg': '#1B2A20', 'warning.fg': '#E4BA70', 'warning.bg': '#31281A',
            'danger.fg': '#F2958A', 'danger.bg': '#3A1F1B', 'info.fg': '#86BBDC', 'info.bg': '#1A2832',
            'diff.add.bg': '#1A2A1F', 'diff.add.fg': '#8BCDA3', 'diff.del.bg': '#351C19', 'diff.del.fg': '#F4A195',
            'terminal.bg': '#1D1A16', 'terminal.fg': '#E4DED3', 'terminal.selection': '#222A3B', 'terminal.cursor': '#A3B8EA',
            'scrim': '#00000073',
        },
    },
}

# B · 맑은 섬 (Clear Islands): cool frame, white islands with a hairline and soft lift, confident blue.
CLEAR_ISLANDS = {
    'id': 'clear-islands', 'name': '맑은 섬',
    'surface': 'islands', 'gap': 8, 'shadow': 'soft',
    'density': {'row': 32, 'titlebar': 40, 'tabbar': 34, 'panel_header': 32, 'statusbar': 26, 'sidebar': 260, 'ui_font': 14},
    'radius': {'control': 8, 'card': 12, 'overlay': 14},
    'icon_stroke': 1.5, 'focus_width': 2, 'border_width': 1,
    'colors': {
        'light': {
            'bg.canvas': '#E6E9EF', 'bg.chrome': '#FFFFFF', 'bg.surface': '#FFFFFF', 'bg.raised': '#FFFFFF',
            'bg.overlay': '#FFFFFF', 'bg.hover': '#DCE1E9', 'bg.pressed': '#D5DBE4', 'bg.selected': '#D9E5FD',
            'border.subtle': '#D9DEE6', 'border.strong': '#C2C9D5', 'border.control': '#6B7588',
            'text.primary': '#111723', 'text.secondary': '#3B4556', 'text.muted': '#4F5A6C', 'text.disabled': '#A3ABB9',
            'accent.fg': '#1957CC', 'focus.ring': '#1F5FDB',
            'action.primary.bg': '#1D5FD9', 'action.primary.hover': '#1952BD', 'action.primary.pressed': '#1546A3',
            'action.primary.fg': '#FFFFFF',
            'success.fg': '#0F6640', 'success.bg': '#DFF2E7', 'warning.fg': '#7D5000', 'warning.bg': '#FAEDD4',
            'danger.fg': '#AD2222', 'danger.bg': '#FCE6E6', 'info.fg': '#0D5F8A', 'info.bg': '#DDEFF8',
            'diff.add.bg': '#E1F3E8', 'diff.add.fg': '#156139', 'diff.del.bg': '#FCE7E7', 'diff.del.fg': '#A92222',
            'terminal.bg': '#FFFFFF', 'terminal.fg': '#1B2130', 'terminal.selection': '#D9E5FD', 'terminal.cursor': '#1D5FD9',
            'scrim': '#0F172A33',
        },
        'dark': {
            'bg.canvas': '#0E1014', 'bg.chrome': '#191C22', 'bg.surface': '#191C22', 'bg.raised': '#20242B',
            'bg.overlay': '#252A32', 'bg.hover': '#272C35', 'bg.pressed': '#303641', 'bg.selected': '#1B2C4B',
            'border.subtle': '#2A2F38', 'border.strong': '#3A414D', 'border.control': '#7A8495',
            'text.primary': '#EEF1F5', 'text.secondary': '#B9C1CC', 'text.muted': '#9EA7B5', 'text.disabled': '#5A6270',
            'accent.fg': '#86AEFF', 'focus.ring': '#6B98FF',
            'action.primary.bg': '#3A6EDD', 'action.primary.hover': '#3565CB', 'action.primary.pressed': '#315CBA',
            'action.primary.fg': '#FFFFFF',
            'success.fg': '#66CB96', 'success.bg': '#14291F', 'warning.fg': '#EDBB62', 'warning.bg': '#30261A',
            'danger.fg': '#FF8F86', 'danger.bg': '#3A1D1F', 'info.fg': '#66BDEF', 'info.bg': '#13273A',
            'diff.add.bg': '#14281D', 'diff.add.fg': '#80D5A3', 'diff.del.bg': '#36181B', 'diff.del.fg': '#FFA099',
            'terminal.bg': '#191C22', 'terminal.fg': '#DFE4EC', 'terminal.selection': '#1B2C4B', 'terminal.cursor': '#86AEFF',
            'scrim': '#00000080',
        },
    },
}

# C · 명찰 진열장 (Name-Plate Shelf): a tinted lavender shell rail, flat white work areas with keylines, airy rows.
NAME_PLATE = {
    'id': 'name-plate', 'name': '명찰 진열장',
    'surface': 'flat', 'gap': 0, 'shadow': 'soft',
    'density': {'row': 34, 'titlebar': 40, 'tabbar': 34, 'panel_header': 32, 'statusbar': 28, 'sidebar': 264, 'ui_font': 14},
    'radius': {'control': 6, 'card': 12, 'overlay': 16},
    'icon_stroke': 2.0, 'focus_width': 2, 'border_width': 1,
    'colors': {
        'light': {
            'bg.canvas': '#F7F5FC', 'bg.chrome': '#ECE8F8', 'bg.surface': '#FFFFFF', 'bg.raised': '#FFFFFF',
            'bg.overlay': '#FFFFFF', 'bg.hover': '#E1DCF3', 'bg.pressed': '#DAD4F0', 'bg.selected': '#DEDCFA',
            'border.subtle': '#E2DEF0', 'border.strong': '#CAC3E2', 'border.control': '#787192',
            'text.primary': '#1C192A', 'text.secondary': '#45405E', 'text.muted': '#575270', 'text.disabled': '#A8A3BD',
            'accent.fg': '#4136C2', 'focus.ring': '#4C43DB',
            'action.primary.bg': '#4C43D6', 'action.primary.hover': '#4238C0', 'action.primary.pressed': '#3930A8',
            'action.primary.fg': '#FFFFFF',
            'success.fg': '#18643E', 'success.bg': '#E0F2E8', 'warning.fg': '#7E4F00', 'warning.bg': '#FAEDD6',
            'danger.fg': '#A9253C', 'danger.bg': '#FCE6EB', 'info.fg': '#1C5C99', 'info.bg': '#E2EDF9',
            'diff.add.bg': '#E0F2E8', 'diff.add.fg': '#18633D', 'diff.del.bg': '#FCE6E9', 'diff.del.fg': '#A6253B',
            'terminal.bg': '#FFFFFF', 'terminal.fg': '#24212F', 'terminal.selection': '#DEDCFA', 'terminal.cursor': '#4136C2',
            'agent.claude': '#B4532A', 'agent.codex': '#1E4635', 'agent.gemini': '#4A45B5', 'agent.aider': '#745F0C',
            'scrim': '#1D1A2B33',
        },
        'dark': {
            'bg.canvas': '#16141D', 'bg.chrome': '#211D30', 'bg.surface': '#1C1A25', 'bg.raised': '#272435',
            'bg.overlay': '#2C2939', 'bg.hover': '#2E2A42', 'bg.pressed': '#37324F', 'bg.selected': '#2B2856',
            'border.subtle': '#302C40', 'border.strong': '#443E5A', 'border.control': '#8A83A4',
            'text.primary': '#EFECF8', 'text.secondary': '#C4BED7', 'text.muted': '#A9A3BE', 'text.disabled': '#625C78',
            'accent.fg': '#B0ABFF', 'focus.ring': '#A19AFF',
            'action.primary.bg': '#6C64E2', 'action.primary.hover': '#635CD0', 'action.primary.pressed': '#5B54BE',
            'action.primary.fg': '#FFFFFF',
            'success.fg': '#78D29F', 'success.bg': '#192B22', 'warning.fg': '#EBBB6C', 'warning.bg': '#30281B',
            'danger.fg': '#FF94A7', 'danger.bg': '#3A1C26', 'info.fg': '#82BCF2', 'info.bg': '#1A2838',
            'diff.add.bg': '#192B22', 'diff.add.fg': '#82D6A6', 'diff.del.bg': '#391B24', 'diff.del.fg': '#FFA0B2',
            'terminal.bg': '#1C1A25', 'terminal.fg': '#E4E0EF', 'terminal.selection': '#2B2856', 'terminal.cursor': '#B0ABFF',
            'agent.claude': '#E3916A', 'agent.codex': '#9DC9B0', 'agent.gemini': '#A8A4F2', 'agent.aider': '#D8C26B',
            'scrim': '#00000080',
        },
    },
}

DIRECTIONS = [INK_SEAL, CLEAR_ISLANDS, NAME_PLATE]


def extra_pairs():
    """Pairs beyond gen.pairs: pressed for everything, hover/selected for focus and control borders."""
    out = [(fg, 'bg.pressed', 4.5) for fg in ('text.primary', 'text.secondary', 'text.muted',
                                               'success.fg', 'warning.fg', 'danger.fg', 'info.fg')]
    out += [(fg, 'bg.pressed', 3) for fg in ('accent.fg', 'focus.ring', 'border.control')]
    out += [(fg, bg, 3) for fg in ('focus.ring', 'border.control') for bg in ('bg.hover', 'bg.selected')]
    out += [('text.primary', 'bg.overlay', 4.5), ('text.muted', 'bg.overlay', 4.5)]
    # E3 round 1 (W3-R1-03): the primary button fill must stand out from every surface it sits on.
    out += [('action.primary.bg', bg, 3) for bg in ('bg.canvas', 'bg.chrome', 'bg.surface', 'bg.raised', 'bg.overlay')]
    return out


AGENTS = ('agent.claude', 'agent.codex', 'agent.gemini', 'agent.aider')
MARK_SURFACES = ('bg.canvas', 'bg.chrome', 'bg.surface', 'bg.raised', 'bg.overlay', 'bg.hover', 'bg.pressed', 'bg.selected')


def plate_letter(c, palette):
    """Letter colour on a lit name plate (C): white on dark plates (light mode), the canvas on light plates (dark mode)."""
    return c['bg.canvas'] if palette == 'dark' else c['action.primary.fg']


def agent_pairs(c, palette):
    """Explicit agent.* tokens (docs/10 §D5.11, pod_ui::agent::MARK_SEEDS): mark >= 3 on every mark surface,
    and the plate letter >= 4.5 on the mark colour."""
    out = []
    for a in AGENTS:
        if a in c:
            out += [(a, bg, 3) for bg in MARK_SURFACES]
            out += [('plate.letter', a, 4.5)]
    return out


def theme_file(d):
    return {
        'extends': 'quiet', 'id': d['id'], 'name': d['name'], 'sample': 'W3', 'source': 'W3 direction (docs/design/refine-2026-11)',
        'surface': d['surface'], 'density': d['density'], 'radius': d['radius'], 'gap': d['gap'], 'shadow': d['shadow'],
        'icon_stroke': d['icon_stroke'], 'focus_width': d['focus_width'], 'border_width': d['border_width'],
        # quiet's accent presets were tuned for quiet's surfaces; W4 regenerates them through gen.py.
        'accent_override': False,
        'colors': d['colors'],
    }


def main():
    rows, failed = [], 0
    for d in DIRECTIONS:
        folder = HERE / d['id']
        folder.mkdir(exist_ok=True)
        (folder / 'theme.json').write_text(json.dumps(theme_file(d), ensure_ascii=False, indent=1) + '\n', encoding='utf-8')
        for palette, c in d['colors'].items():
            missing = [t for t in gen.TOKENS if t not in c] if hasattr(gen, 'TOKENS') else []
            assert not missing, (d['id'], palette, missing)
            checks = ([(f, b, m, 'gen.pairs') for f, b, m in gen.pairs(c)]
                      + [(f, b, m, 'w3-extra') for f, b, m in extra_pairs()]
                      + [(f, b, m, 'w3-agent') for f, b, m in agent_pairs(c, palette)])
            look = dict(c, **{'plate.letter': plate_letter(c, palette)})
            for fg, bg, minimum, source in checks:
                r = gen.ratio(look[fg], look[bg])
                ok = r >= minimum
                failed += not ok
                rows.append(dict(style=d['id'], palette=palette, foreground=fg, fg=look[fg], background=bg, bg=look[bg],
                                 ratio=round(r, 3), minimum=minimum, passed=ok, source=source))
    (HERE / 'contrast.json').write_text(json.dumps(rows, ensure_ascii=False, indent=1) + '\n', encoding='utf-8')
    for d in DIRECTIONS:
        for p in ('dark', 'light'):
            mine = [r for r in rows if r['style'] == d['id'] and r['palette'] == p]
            text = [r['ratio'] for r in mine if r['minimum'] == 4.5]
            non = [r['ratio'] for r in mine if r['minimum'] == 3]
            print(f"{d['id']:14} {p:5} {sum(r['passed'] for r in mine)}/{len(mine)} pass; "
                  f"min text {min(text):.2f}, min non-text {min(non):.2f}")
    for r in rows:
        if not r['passed']:
            print('FAIL', r)
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main())
