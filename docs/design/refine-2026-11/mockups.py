"""W3 static mockups: what a theme file cannot express (status marks, control family, type steps).

Run from the repository root: `python -I docs/design/refine-2026-11/mockups.py`

Writes `<direction>/mockup-<mode>.html` and renders each to `mockup-<mode>.png` (1024x700) with the
local Edge in headless mode and a throwaway profile under target/. No network, no fonts downloaded.
Every page carries a "MOCKUP" label: these are drawings, not app output. Palettes come from build.py.
"""
from pathlib import Path
import html
import importlib.util
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
spec = importlib.util.spec_from_file_location('w3_build', HERE / 'build.py')
build = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build)
EDGE = Path(r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe')
PROFILE = ROOT / 'target/qa/ui-refine/w3/edge-profile'

# Lucide-shaped strokes drawn by hand for documentation (24 viewBox).
ICON = {
    'idle': '<circle cx="12" cy="12" r="7"/>',
    'work': '<path d="M12 5a7 7 0 1 1-7 7"/>',
    'done': '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
    'unknown': '<circle cx="12" cy="12" r="7"/><path d="M10 10a2 2 0 1 1 2.6 1.9c-.4.2-.6.5-.6 1V14M12 16.6v.4"/>',
    'approve': '<path d="M12 3l7 3v5c0 4.5-3 8-7 10-4-2-7-5.5-7-10V6z"/><path d="M10 10a2 2 0 1 1 2.6 1.9c-.4.2-.6.5-.6 1V14M12 16.6v.4"/>',
    'error': '<path d="M8 3h8l5 5v8l-5 5H8l-5-5V8z"/><path d="M9 9l6 6M15 9l-6 6"/>',
    'chev': '<path d="M8 10l4 4 4-4"/>',
    'folder': '<path d="M3 7h6l2 2h10v9a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z"/>',
    'search': '<circle cx="11" cy="11" r="6"/><path d="M20 20l-4.5-4.5"/>',
    'plus': '<path d="M12 5v14M5 12h14"/>',
}


def svg(name, color, size=16, stroke=1.75, fill='none'):
    return (f'<svg width="{size}" height="{size}" viewBox="0 0 24 24" fill="{fill}" stroke="{color}" '
            f'stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{ICON[name]}</svg>')


# Per-direction language. `attn(kind)` draws the mark for a state that needs a person;
# `rest(kind)` the mark for every other state. Text labels stay for every state (no colour-only meaning).
DIRS = {
    'ink-seal': dict(
        north='한지 위의 인주', en='Seal on Hanji',
        thesis='평상 상태는 먹색 획 하나. 사람이 필요한 곳에만 인주(朱) 도장이 찍힌다.',
        font_head="'Segoe UI Variable Display','Segoe UI','Malgun Gothic'",
        steps=[('Headline', 22, 600), ('Title', 16, 600), ('Label', 14, 600), ('Body', 14, 400), ('Meta', 12, 400)],
        mark='seal', row=30, ctl=6, card=10, gap=6, side=256, surface='layered'),
    'clear-islands': dict(
        north='맑은 섬', en='Clear Islands',
        thesis='손이 필요한 작업은 맨 위 「확인할 것」 섬으로 떠오르고, 나머지는 회색 목록으로 가라앉는다.',
        font_head="'Segoe UI Variable Display','Segoe UI','Malgun Gothic'",
        steps=[('Headline', 24, 700), ('Title', 16, 600), ('Label', 14, 600), ('Body', 14, 400), ('Meta', 12, 400)],
        mark='chip', row=32, ctl=8, card=12, gap=8, side=260, surface='islands'),
    'name-plate': dict(
        name='', north='명찰 진열장', en='Name-Plate Shelf',
        thesis='에이전트마다 명찰이 있다. 쉬는 명찰은 회색으로 찍히고, 부르는 명찰만 제 색을 띤다.',
        font_head="'Segoe UI Variable Display','Segoe UI','Malgun Gothic'",
        steps=[('Headline', 22, 600), ('Title', 16, 600), ('Label', 14, 600), ('Body', 14, 400), ('Meta', 12, 400)],
        mark='plate', row=34, ctl=6, card=12, gap=0, side=264, surface='flat'),
}

WORKERS = [  # (task, [(worker, agent, state)])
    ('Task 000 · 로그인 흐름 정리', [('Worker 0', 'C', 'work'), ('Worker 1', 'X', 'approve'), ('Worker 2', 'T', 'done')]),
    ('Task 001 · 설정 저장 오류', [('Worker 3', 'C', 'error'), ('Worker 4', 'X', 'done')]),
    ('Task 002 · 리뷰 의견 반영', [('Worker 6', 'C', 'done'), ('Worker 7', 'X', 'idle'), ('Worker 8', 'T', 'unknown')]),
]
LABEL = {'work': '작업 중', 'approve': '승인 필요', 'done': '완료', 'error': '오류', 'idle': '대기', 'unknown': '미확인'}
ATTN = {'approve', 'error'}
SAMPLE = {'Headline': '확인할 것 2건', 'Title': '작업 공간', 'Label': 'Task 000 · 로그인', 'Body': '작업을 선택해 계속하세요', 'Meta': '3분 전 · podd 연결됨'}
# Name plates (C) draw from the theme's own agent.* tokens; the plain shell (T) uses text.secondary.
AGENT_TOKEN = {'C': 'agent.claude', 'X': 'agent.codex', 'T': 'text.secondary'}


def status(d, c, state, dark):
    """Right-hand state cell of a worker row."""
    if state not in ATTN:
        return (f'<span class="st">{svg(state, c["text.muted"], 14, d["stroke"])}'
                f'<span style="color:{c["text.muted"]}">{LABEL[state]}</span></span>')
    tone = c['warning.fg'] if state == 'approve' else c['danger.fg']
    tbg = c['warning.bg'] if state == 'approve' else c['danger.bg']
    if d['mark'] == 'seal':
        # A filled vermilion seal square; the label is ink, bold.
        seal = c['danger.fg']
        on = c['bg.surface']
        glyph = svg(state, on, 12, 2.2)
        return (f'<span class="st"><span style="display:inline-flex;width:16px;height:16px;border-radius:3px;'
                f'background:{seal};align-items:center;justify-content:center">{glyph}</span>'
                f'<b style="color:{c["text.primary"]}">{LABEL[state]}</b></span>')
    if d['mark'] == 'chip':
        return (f'<span class="st" style="background:{tbg};color:{tone};border-radius:999px;padding:1px 8px 1px 6px">'
                f'{svg(state, tone, 13, 2)}<b>{LABEL[state]}</b></span>')
    return (f'<span class="st">{svg(state, tone, 14, 2)}<b style="color:{tone}">{LABEL[state]}</b></span>')


def agent_mark(d, c, agent, state, dark):
    hue = c.get(AGENT_TOKEN[agent], c['text.secondary'])
    if d['mark'] == 'plate':
        lit = state in ATTN
        bg = hue if lit else c['bg.pressed']
        fg = build.plate_letter(c, 'dark' if dark else 'light') if lit else c['text.secondary']
        ring = f'box-shadow:0 0 0 2px {c["bg.surface"]},0 0 0 3px {hue};' if lit else ''
        return (f'<span style="display:inline-flex;width:18px;height:18px;border-radius:6px;background:{bg};color:{fg};'
                f'font:700 11px/18px Segoe UI;justify-content:center;{ring}">{agent}</span>')
    # Other directions: monochrome silhouette (W5 plan: 단색 실루엣).
    return (f'<span style="display:inline-flex;width:16px;height:16px;border-radius:4px;border:1.5px solid {c["text.secondary"]};'
            f'color:{c["text.secondary"]};font:700 9px/13px Segoe UI;justify-content:center">{agent}</span>')


def sidebar(d, c, dark):
    rows = []
    if d['mark'] == 'chip':
        need = [(t, w, a, s) for t, ws in WORKERS for w, a, s in ws if s in ATTN]
        items = ''.join(
            f'<div class="row" style="padding-left:10px">{agent_mark(d, c, a, s, dark)}<span class="nm">{html.escape(t.split(" · ")[0])} · {w}</span>{status(d, c, s, dark)}</div>'
            for t, w, a, s in need)
        rows.append(f'<div style="margin:0 8px 8px;background:{c["bg.surface"]};border:1px solid {c["border.subtle"]};'
                    f'border-radius:{d["card"]}px;box-shadow:0 4px 12px {"#00000040" if dark else "#1620301F"};padding:6px 0">'
                    f'<div class="sec" style="padding:2px 12px 4px">확인할 것 · {len(need)}</div>{items}</div>')
    rows.append(f'<div class="row repo">{svg("chev", c["text.secondary"], 14)}{svg("folder", c["text.secondary"], 16)}'
                f'<b style="color:{c["text.primary"]}">sample</b><span class="meta" style="margin-left:auto">작업 100개</span></div>')
    for task, ws in WORKERS:
        n = sum(s in ATTN for _, _, s in ws)
        if n and d['mark'] == 'seal':
            badge = f'<span style="margin-left:auto;font:700 11px/16px Segoe UI;color:{c["danger.fg"]}">●{n}</span>'
        elif n and d['mark'] == 'plate':
            badge = f'<span style="margin-left:auto;font:600 12px/16px Segoe UI;color:{c["warning.fg"]}">{n}</span>'
        elif n:
            badge = f'<span style="margin-left:auto;font:600 12px/16px Segoe UI;color:{c["text.secondary"]}">{n}</span>'
        else:
            badge = ''
        rows.append(f'<div class="row task">{svg("chev", c["text.secondary"], 14)}<span class="nm" style="font-weight:600;color:{c["text.primary"]}">{html.escape(task)}</span>{badge}</div>')
        for w, a, s in ws:
            sel = ' sel' if w == 'Worker 1' else ''
            rows.append(f'<div class="row wk{sel}">{agent_mark(d, c, a, s, dark)}<span class="nm">{w}</span>{status(d, c, s, dark)}</div>')
    return ''.join(rows)


def page(did, mode):
    d = dict(DIRS[did])
    src = next(x for x in build.DIRECTIONS if x['id'] == did)
    c = src['colors'][mode]
    dark = mode == 'dark'
    d['stroke'] = src['icon_stroke']
    steps = ''.join(f'<div style="display:flex;align-items:baseline;gap:12px;margin:2px 0"><span class="meta" style="width:74px">{n} {s}/{w}</span>'
                    f'<span style="font-size:{s}px;font-weight:{w};color:{c["text.primary"]};white-space:nowrap">{SAMPLE[n]}</span></div>' for n, s, w in d['steps'])
    r = d['ctl']
    controls = f'''
      <div style="display:flex;gap:8px;align-items:center;flex-wrap:wrap">
        <button style="background:{c['action.primary.bg']};color:{c['action.primary.fg']};border:0;border-radius:{r}px">새 작업</button>
        <button style="background:transparent;color:{c['text.primary']};border:0;border-radius:{r}px;box-shadow:inset 0 0 0 0 transparent">취소</button>
        <button style="background:{c['bg.hover']};color:{c['text.primary']};border:0;border-radius:{r}px">보조 (hover)</button>
        <button style="background:transparent;color:{c['danger.fg']};border:0;border-radius:{r}px">작업 삭제</button>
        <button style="background:{c['action.primary.bg']};color:{c['action.primary.fg']};border:0;border-radius:{r}px;outline:2px solid {c['focus.ring']};outline-offset:2px">focus</button>
      </div>
      <div style="display:flex;gap:12px;align-items:center;margin-top:12px">
        <div style="display:inline-flex;background:{c['bg.canvas'] if d['surface'] != 'flat' else c['bg.chrome']};border-radius:{r + 2}px;padding:2px">
          <span class="seg" style="background:{c['bg.raised']};font-weight:600;color:{c['text.primary']};border-radius:{r}px;box-shadow:0 1px 2px {'#0000004D' if dark else '#1620301F'}">나란히</span>
          <span class="seg" style="color:{c['text.secondary']}">한 줄로</span>
        </div>
        <div style="flex:1;display:flex;align-items:center;gap:6px;height:32px;padding:0 10px;border:1px solid {c['border.control']};border-radius:{r}px;background:{c['bg.surface']}">
          {svg('search', c['text.muted'], 14)}<span style="color:{c['text.muted']}">저장소, 작업, 터미널 검색</span></div>
      </div>'''
    legend_states = ''.join(f'<div style="display:flex;align-items:center;gap:8px;height:26px">{status(d, c, s, dark)}</div>'
                            for s in ('work', 'done', 'idle', 'unknown', 'approve', 'error'))
    empty = (f'<div style="display:flex;gap:16px;align-items:stretch">'
             f'<div style="flex:1;display:flex;gap:8px;align-items:flex-start;background:{c['warning.bg']};border-radius:{d['ctl']}px;padding:8px 12px">'
             f'{svg('approve', c['warning.fg'], 16, 2)}<div style="flex:1"><b>Worker 1이 승인을 기다립니다</b>'
             f'<div class="meta" style="color:{c['text.secondary']}">git push origin task-000 · 2분 전</div></div>'
             f'<button style="height:28px;font-size:13px;background:{c['action.primary.bg']};color:{c['action.primary.fg']};border:0;border-radius:{d['ctl']}px">검토</button></div>'
             f'<div style="flex:1;text-align:center;padding:4px 0">{svg('folder', c['text.muted'], 28, 1.5)}'
             f'<div style="font-size:16px;font-weight:600;margin-top:2px">변경 사항이 없습니다</div>'
             f'<div class="meta">빈 상태는 테두리 없이, CTA 하나</div></div></div>')
    surface_frame = c['bg.canvas']
    panel_style = (f'background:{c["bg.surface"]};border-radius:{d["card"]}px;'
                   + (f'border:1px solid {c["border.subtle"]};box-shadow:0 4px 12px {"#00000040" if dark else "#1620301F"};' if d['surface'] == 'islands' else '')
                   + (f'border-left:1px solid {c["border.subtle"]};border-radius:0;' if d['surface'] == 'flat' else ''))
    pad = d['gap']
    return f'''<!doctype html><html lang="ko"><head><meta charset="utf-8"><style>
*{{box-sizing:border-box;margin:0}}
body{{width:1024px;height:700px;overflow:hidden;background:{surface_frame};color:{c['text.primary']};
 font:400 14px/20px 'Segoe UI Variable Text','Segoe UI','Malgun Gothic';word-break:keep-all;display:flex;flex-direction:column}}
.title{{height:40px;display:flex;align-items:center;gap:10px;padding:0 14px;background:{c['bg.chrome']};flex:none}}
.tag{{margin-left:auto;font:700 11px/18px Segoe UI;letter-spacing:.08em;color:{c['danger.fg']};border:1.5px solid {c['danger.fg']};padding:0 8px;border-radius:4px}}
.main{{flex:1;display:flex;min-height:0;gap:{pad}px;padding:0 {pad}px {pad}px 0}}
.side{{width:{d['side']}px;flex:none;background:{c['bg.chrome']};padding-top:6px;overflow:hidden}}
.row{{height:{d['row']}px;display:flex;align-items:center;gap:8px;padding:0 12px 0 16px;color:{c['text.secondary']}}}
.row.wk{{padding-left:36px}} .row.sel{{background:{c['bg.selected']};box-shadow:inset 2px 0 {c['accent.fg']}}}
.nm{{flex:1;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;color:{c['text.primary']}}}
.st{{display:inline-flex;align-items:center;gap:5px;font-size:12px;white-space:nowrap}}
.meta{{font-size:12px;color:{c['text.muted']}}}
.sec{{font:600 12px/16px 'Segoe UI','Malgun Gothic';color:{c['text.muted']};letter-spacing:.02em}}
.panel{{flex:1;{panel_style}padding:20px 24px;display:flex;flex-direction:column;gap:16px;overflow:hidden}}
h2{{font:{d['steps'][0][2]} {d['steps'][0][1]}px/1.3 {d['font_head']};letter-spacing:-.01em}}
button{{font:600 14px/20px 'Segoe UI','Malgun Gothic';height:32px;padding:0 14px}}
.seg{{display:inline-block;padding:4px 12px;font-size:13px}}
.grid{{display:grid;grid-template-columns:1fr 1fr;gap:20px 28px}}
</style></head><body>
<div class="title"><b>Pod</b><span class="meta">작업 공간</span>
 <span class="tag">MOCKUP · 앱 캡처 아님 · {html.escape(d['north'])} · {mode}</span></div>
<div class="main"><div class="side">{sidebar(d, c, dark)}</div>
<div class="panel">
 <div><div class="sec">{html.escape(d['en'])} · W3 방향 시안</div><h2>{html.escape(d['north'])}</h2>
 <p style="color:{c['text.secondary']};margin-top:4px;max-width:620px">{html.escape(d['thesis'])}</p></div>
 <div class="grid">
  <div><div class="sec" style="margin-bottom:6px">상태 언어 (주의 상태만 색)</div>{legend_states}</div>
  <div><div class="sec" style="margin-bottom:6px">글자 단계 (W4 토큰 후보)</div>{steps}</div>
 </div>
 {empty}
 <div><div class="sec" style="margin-bottom:8px">컨트롤 가족: 주 · ghost · 보조 hover · 위험 · focus / 분절 · 입력</div>{controls}</div>
</div></div></body></html>'''


def main():
    PROFILE.mkdir(parents=True, exist_ok=True)
    for did in DIRS:
        for mode in ('dark', 'light'):
            out = HERE / did / f'mockup-{mode}.html'
            out.write_text(page(did, mode), encoding='utf-8')
            png = out.with_suffix('.png')
            subprocess.run([str(EDGE), '--headless=new', '--disable-gpu', '--hide-scrollbars', '--no-first-run',
                            f'--user-data-dir={PROFILE}', '--force-device-scale-factor=1', '--window-size=1024,700',
                            f'--screenshot={png}', out.as_uri()], check=True, timeout=60,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            print(png.relative_to(ROOT))
    return 0


if __name__ == '__main__':
    sys.exit(main())
