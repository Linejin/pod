# W3 · 새 기본 테마의 시각 방향 비교

2026-11-30 · 브랜치 `ui/w3-directions`(기준 `development` `d63afbd`) · 계획: [UI 다듬기 W3](../../superpowers/plans/2026-11-30-ui-refinement-agents.md#w3--시각-방향-시안-g1-이후)

**G2에서 고를 것:** 아래 세 방향 가운데 하나. 이 문서는 결정용 한 장이고, 제품 코드는 바꾸지 않았다.

| | **A · 한지 위의 인주** (`ink-seal`) | **B · 맑은 섬** (`clear-islands`) | **C · 명찰 진열장** (`name-plate`) |
|---|---|---|---|
| 한 줄 | 따뜻한 종이와 먹. 사람이 필요한 곳에만 인주 도장 하나 | 차가운 바탕 위 흰 섬. 확인할 것이 맨 위 섬으로 떠오른다 | 연보라 셸. 부르는 에이전트의 명찰만 제 색을 띤다 |
| 면 모델 | `layered`: 둥근 한지 면, 선 없이 색조 단계와 옅은 그림자 | `islands`: 둥근 흰 섬마다 hairline과 그림자, 간격 8 | `flat`: 선으로 나눈 평면. 사이드바와 dock이 모두 연보라 |
| 앱 캡처에서 사이드바·dock (`bg.chrome`) | 한지 #FBF9F4가 틀 #E2DCCF 위에 뜬다(1.30:1) | 흰 #FFFFFF 섬이 회색 #E6E9EF 위에 뜬다(1.22:1) | 연보라 #ECE8F8. 흰 면은 에이전트 창·보드·설정에만 |
| 썸네일 | [![A 다크](ink-seal/sheet-dark.png)](ink-seal/captures/) | [![B 다크](clear-islands/sheet-dark.png)](clear-islands/captures/) | [![C 다크](name-plate/sheet-dark.png)](name-plate/captures/) |
| | [![A 라이트](ink-seal/sheet-light.png)](ink-seal/captures/) | [![B 라이트](clear-islands/sheet-light.png)](clear-islands/captures/) | [![C 라이트](name-plate/sheet-light.png)](name-plate/captures/) |
| 목업 (앱 캡처 아님) | [다크](ink-seal/mockup-dark.png) · [라이트](ink-seal/mockup-light.png) | [다크](clear-islands/mockup-dark.png) · [라이트](clear-islands/mockup-light.png) | [다크](name-plate/mockup-dark.png) · [라이트](name-plate/mockup-light.png) |
| 테마 파일 | [theme.json](ink-seal/theme.json) | [theme.json](clear-islands/theme.json) | [theme.json](name-plate/theme.json) |

썸네일 한 장은 6장면이다(위: workspace · agents · new-task, 아래: review · orch-board · settings). 비교 기준인 지금 기본값 `quiet`의 같은 캡처는 [quiet-reference](quiet-reference/captures/)에 있다([다크](quiet-reference/sheet-dark.png), [라이트](quiet-reference/sheet-light.png)).

**추천: A · 한지 위의 인주.** 이유는 [추천](#추천)에 있다.

**앱 캡처만 보면 A와 B는 주로 따뜻함과 hairline에서 다르다**(그리고 간격 6과 8). 세 방향의 상태 언어 차이(인주 도장, 칩과 「확인할 것」 섬, 명찰)는 대부분 목업에 있다.

## 읽는 법: 무엇이 앱이고 무엇이 그림인가

- **앱 캡처** (`*/captures/*.png`, `sheet-*.png`): 실제 `pod-app.exe --ui-fixture`가 각 방향의 사용자 테마 JSON으로 그린 화면이다. 테마 파일이 표현할 수 있는 것만 바뀐다(색, 면 모델, 반경, 그림자, 간격, 밀도, 글자 크기, 아이콘 선, focus 굵기).
- **목업** (`*/mockup-*.png`): 테마로 표현할 수 없는 제안이다. 상태 표시, 컨트롤 가족, 글자 단계, 빈 상태와 배너를 그렸다. HTML을 로컬 Edge headless로 렌더한 그림이고, 화면 위에 **MOCKUP · 앱 캡처 아님** 표시가 있다. W4–W7이 코드로 옮길 대상이다.
- 상태 색 소음, 컨트롤 불일치, 빈 상자와 겹친 카드는 대부분 **화면 코드의 문제**다. 그래서 캡처만으로는 이 셋이 거의 나아지지 않는다. 방향마다 그 해법은 목업에 있다.

### 바탕·크롬·면: 앱에서 어디에 보이나

1024×700 캡처의 픽셀을 재서 확인했다(E3 1차 지적 W3-R1-01).

- **`bg.canvas`(바탕)**: `layered`·`islands`에서 패널 사이 간격과 창 테두리. 리뷰의 diff 영역도 이 색이다(세 방향 모두, 화면 코드).
- **`bg.chrome`(크롬)**: 사이드바, 작업대 dock 전체(빈 dock, 리뷰 패널 틀), 제목줄, 상태 표시줄.
- **`bg.surface`(면)**: 에이전트 창, 실행 보드, 설정 내용, 카드, 터미널.
- 그래서 A와 B는 이번 수정에서 **`bg.chrome`을 `bg.surface`와 같은 값**(A 한지, B 흰색)으로 바꿨다. 사이드바와 dock이 실제로 한지·흰 섬으로 보인다.
- C는 사이드바와 dock이 같은 `bg.chrome`이라서, 테마로는 "사이드바만 연보라, 작업면은 흰색"을 만들 수 없다. 캡처에서는 dock도 연보라다. 흰 작업면을 원하면 **W6/W7이 dock 패널을 `bg.surface`로 칠해야 한다.**

## 방향별 요약

### A · 한지 위의 인주 (Seal on Hanji) · `ink-seal`

**Creative North Star: "한지 위의 인주"**. 작업대는 한지 위에 먹으로 쓴 문서다. 평상 상태는 모두 먹색 획이고, 사람 손이 필요한 곳에만 붉은 인주 도장이 찍힌다.

- **부드럽게:**
  - 차가운 회색 대신 따뜻한 종이색이다. 라이트는 사이드바와 dock(`bg.chrome` = `bg.surface` #FBF9F4, 한지)을 짙은 종이 틀(`bg.canvas` #E2DCCF) 위에 올렸고, 다크는 먹돌색(#0D0C0A 틀, #1D1A16 면)이다.
  - 패널은 선 없이 둥근 종이 면(`layered`, 카드 반경 10, 간격 6)이다. 층은 색조 단계와 옅은 그림자(`soft`)로 나눈다. 캡처에서 틀과 패널의 색조 대비는 라이트 1.30:1, 다크 1.13:1이다. `quiet`는 사이드바와 바탕이 같아 1.00:1이다.
  - 컨트롤 반경 6(`quiet` 4), 행 30(`quiet` 28)이다.
- **또렷하고 개성 있게:**
  - 글자는 14px(`quiet` 13)이고, 먹색 본문은 면 위 16.4:1(라이트)이다. 흐린 글자(`text.muted`)도 7.6:1이다(`quiet` 5.8).
  - 아이콘 선은 1.75(`quiet` 1.5)로 붓 획처럼 또렷하다.
  - **시그니처: 인주 한 점.** 화면에서 채도가 높은 표시는 "승인 필요"와 "오류"의 도장뿐이다([목업](ink-seal/mockup-light.png)). 도장은 채운 사각형이고 글자는 굵은 먹색이다. 두 상태는 방패와 팔각형 모양, 그리고 문구로 구분한다.
  - 강조색은 쪽빛(라이트 #2B4787, 다크 #A3B8EA)이다. One Accent Rule을 지키며 파랑 계열로 남는다.

### B · 맑은 섬 (Clear Islands) · `clear-islands` · IMPECCABLE'S PICK

**Creative North Star: "맑은 섬"**. 요즘 한국 생활 앱 화면처럼 차가운 회색 바탕에 흰 섬이 뜨고, 굵은 큰 제목과 자신 있는 파랑 하나를 쓴다. 손이 필요한 작업은 사이드바 맨 위 「확인할 것」 섬으로 떠오른다([목업](clear-islands/mockup-dark.png)).

- **부드럽게:** 모든 패널이 둥근 섬이다(카드 12, 오버레이 14, 컨트롤 8). 사이드바와 dock은 흰 섬(`bg.chrome` #FFFFFF)이고 회색 바탕(#E6E9EF) 위에 뜬다(라이트 1.22:1, 다크 1.12:1). 간격 8과 그림자, hairline이 있고, 행은 32다.
- **또렷하고 개성 있게:** 흰 섬 위 본문 17.9:1(라이트)로 가장 또렷하다. 제목은 24/700으로 크기 대비를 크게 둔다. 시그니처는 「확인할 것」 섬이다(W6 배치 변경 필요).
- **솔직한 위험:** 가장 익숙한 방향이다. 이 범주의 앱 다수가 가는 곳이고, 그래서 개성은 가장 약하다.

### C · 명찰 진열장 (Name-Plate Shelf) · `name-plate`

**Creative North Star: "명찰 진열장"**. 캐릭터 굿즈 진열장처럼 에이전트마다 명찰이 있다. 쉬는 명찰은 회색으로 찍히고, 사람을 부르는 명찰만 제 색과 테두리를 띤다([목업](name-plate/mockup-light.png)).

- **부드럽게:** 크롬(사이드바·dock·제목줄·상태 표시줄)이 연보라다(라이트 #ECE8F8, 다크 #211D30). 행 34로 가장 여유롭고, 오버레이 반경 16이다.
- **또렷하고 개성 있게:** 흰 면(`bg.surface`)은 에이전트 창, 실행 보드, 설정 내용에 keyline(`border.subtle`) 한 줄과 함께 보인다. workspace와 review에서는 dock까지 연보라다([캡처](name-plate/captures/light-workspace.png)). 아이콘 선 2.0, 입력 경계 4.6:1(라이트, 면 위)이다.
- **명찰 색:** 테마에 `agent.claude`·`agent.codex`·`agent.gemini`·`agent.aider` 토큰을 넣었다(라이트는 진한 색에 흰 글자, 다크는 밝은 색에 바탕색 글자). 명찰 글자는 4.5:1 이상, 마크는 8개 면 위에서 3:1 이상이다([대비 검사](#대비-검사)). 앱의 에이전트 마크도 이 토큰을 쓴다.
- **솔직한 위험:** Operate 화면에 장난감처럼 읽힐 수 있다. 연보라 크롬과 에이전트별 색이 더해져 색상 수가 가장 많고, 크롬이 화면에서 가장 큰 색 면이 된다.

## 핵심 토큰과 `quiet` 대비 변화

값의 정본은 각 `theme.json`이고, 생성 스크립트는 [build.py](build.py)다. 세 파일 모두 `"extends": "quiet"`라서 고대비 팔레트는 `quiet`의 것을 그대로 쓴다.

| 토큰 | `quiet` | A `ink-seal` | B `clear-islands` | C `name-plate` |
|---|---|---|---|---|
| `surface` | flat | **layered** | **islands** | flat |
| `shadow` / `gap` | none / 0 | **soft / 6** | **soft / 8** | soft / 0 (오버레이에만) |
| `radius` control/card/overlay | 4/6/8 | **6/10/12** | **8/12/14** | **6/12/16** |
| `density.row` | 28 | **30** | **32** | **34** |
| titlebar/tab/panel/status | 36/32/30/24 | 38/32/30/**26** | **40/34/32/26** | **40/34/32/28** |
| sidebar 폭 | 248 | 256 | 260 | 264 |
| `ui_font` | 13 | **14** | **14** | **14** |
| `icon_stroke` | 1.5 | **1.75** | 1.5 | **2.0** |
| 다크 바탕 / 크롬 / 면 | #16181C / #16181C / #1B1D22 | #0D0C0A / #1D1A16 / #1D1A16 (먹) | #0E1014 / #191C22 / #191C22 | #16141D / #211D30 / #1C1A25 |
| 라이트 바탕 / 크롬 / 면 | #F3F4F6 / #F3F4F6 / #FFFFFF | #E2DCCF / #FBF9F4 / #FBF9F4 (한지) | #E6E9EF / #FFFFFF / #FFFFFF | #F7F5FC / #ECE8F8 / #FFFFFF |
| 다크 주 버튼 `action.primary.bg` | #3D6FD6 | #546FAF | #3A6EDD | #6C64E2 |
| 강조(라이트 `accent.fg`) | #2459BF | #2B4787 쪽빛 | #1957CC | #4136C2 |
| 본문 대비 `text.primary`/크롬 (다크·라이트) | 13.7 · 16.5 | 14.1 · 16.4 | 15.1 · 17.9 | 14.0 · 14.3 |
| 흐린 글자 `text.muted`/크롬 | 5.5 · 5.8 | 6.8 · 7.6 | 7.0 · 7.0 | 6.8 · 6.1 |
| 입력 경계 `border.control`/크롬 | 3.7 · 3.4 | 4.3 · 4.3 | 4.5 · 4.6 | 4.6 · 3.8 |
| 크롬↔바탕 색조 대비 (다크·라이트, 캡처에서 측정) | 1.00 · 1.00 | 1.13 · **1.30** | 1.12 · 1.22 | 1.11 · 1.11 |

`accent_override`는 세 방향 모두 `false`다. `quiet`의 강조색 프리셋은 `quiet`의 면에 맞춘 값이라서, 고른 방향은 W4에서 `gen.py`로 프리셋을 다시 만든다.

## 비평 4개 문제를 어떻게 고치나

| 문제 (2026-11-30 비평 27/40) | A · 한지 위의 인주 | B · 맑은 섬 | C · 명찰 진열장 |
|---|---|---|---|
| **상태 색 소음** (사이드바·에이전트 트리) | 평상 상태(작업 중·완료·대기·미확인)는 먹색 아이콘과 회색 문구. 주의 상태만 채운 인주 도장과 굵은 글자. 작업 행에는 주의 건수만 붉게(목업). *테마만으로는 안 바뀐다: W5 `status.rs`, W6 `tree.rs`* | 평상 상태는 회색. 주의 상태는 의미 색 칩. 주의 작업을 맨 위 「확인할 것」 섬에 모은다(목업). *W5 칩, W6 배치* | 평상 상태는 회색, 에이전트 명찰도 회색. 주의 상태만 의미 색 문구와 명찰 색·테두리(목업). *W5 `agent.rs`·`status.rs`* |
| **컨트롤 불일치** | 주 버튼(쪽빛 채움) · ghost · 보조 hover 면 · 위험(인주 글자) · focus 고리 2px+2. 분절은 종이 raised 면에 굵은 글자. 외곽선은 입력에만(목업). 반경 6 하나 | 같은 가족, 반경 8. 분절 선택 칸은 raised 면과 그림자(목업) | 같은 가족, 반경 6. 분절 바탕은 레일 색(목업) |
| **평평하고 작은 글자** | 테마: 14px, 행 30. 목업 단계 22/600 · 16/600 · 14/600 · 14/400 · 12/400. 위계는 굵기 대비로 만든다 | 테마: 14px, 행 32. 단계 24/700 · 16/600 · 14/600 · 14/400 · 12. 위계는 크기 대비로 만든다 | 테마: 14px, 행 34. 단계 22/600 · 16 · 14 · 14 · 12 |
| **빈 상자·겹친 카드** | **앱 캡처에서는 세 방향 모두 그대로다.** 실행 보드의 테두리 있는 0건 열(대기 0, 준비 0, 차단 0)과 패널 > 열 상자 > 워커 카드의 겹침은 화면 코드(W7)이고, 테마로는 바뀌지 않는다([A](ink-seal/captures/light-orch-board.png) · [B](clear-islands/captures/light-orch-board.png) · [C](name-plate/captures/light-orch-board.png) · [`quiet`](quiet-reference/captures/light-orch-board.png)). A의 선 없는 패널은 바깥 테두리 하나만 없앤다. 해법(목업): 빈 상태는 테두리 없이 CTA 하나, 배너는 의미 색 면, W7에서 0건 열 접기 | 보드는 A와 같다(W7). **B만의 추가 비용:** 섬은 hairline 테두리라서 빈 dock이 테두리 있는 빈 상자로 보인다([workspace 캡처](clear-islands/captures/light-workspace.png)) | 보드는 A와 같다(W7). 평면이라 dock에 바깥 테두리가 없다 |

## 비용과 위험

| | A · 한지 위의 인주 | B · 맑은 섬 | C · 명찰 진열장 |
|---|---|---|---|
| **GPUI 비용** | 낮음. 둥근 면 2–3개에 옅은 그림자. hairline 없음 | 가장 높음. 섬마다 그림자와 테두리, 오버레이 반경 14. 내장 `islands`(08)와 같은 경로라 새 코드는 없음 | 가장 낮음. 평면, 그림자는 오버레이에만 |
| **접근성** | 아래 대비 검사 통과. 승인 필요와 오류가 같은 인주색이므로 모양(방패·팔각형)과 문구가 꼭 필요하다. 따뜻한 바탕 위 ANSI 색과 diff 색은 W4에서 다시 확인 | 통과. 그림자는 고대비에서 꺼짐(`quiet` HC 상속) | 통과. 에이전트 색은 주의 상태에서만 쓰므로 색맹 사용자는 명찰 모양·문구에 기댄다 |
| **W4–W7 작업량** | W4: `gen.py`에 방향 추가, 강조 프리셋 재생성. W5: 도장형 상태 표시·컨트롤 가족. W6: 트리 상태 회색화. W7: 보드 0건 열·카드 겹침(세 방향 공통), 리뷰 diff 영역이 종이 면 안에서 `bg.canvas`로 칠해지는 이음([캡처](ink-seal/captures/light-review.png)) 정리 | W4 같음. W5 칩. **W6 「확인할 것」 섬은 새 배치**(가장 큼). W7: 보드(공통)에 더해 빈 dock 섬의 hairline 처리 | W4 같음. W5: 명찰(에이전트 마크) 두 상태. **W6/W7: dock을 `bg.surface`로 칠해야 흰 작업면이 된다.** 보드는 공통 |
| **취향 위험** | 따뜻한 색이 "누렇다"거나 옛스럽게 읽힐 수 있다 | 익숙하다. 차별점이 약하다 | 연보라와 명찰이 장난스럽게 읽힐 수 있다. "크롬은 물러선다"(PRODUCT 원칙 2)와 부딪친다 |

## 대비 검사

[build.py](build.py)가 `tools/themes/gen.py`의 `ratio`와 `pairs`(= `tools/visual/contrast.py`, `pod_ui::themes::contrast_pairs`와 같은 식과 쌍)를 그대로 읽어 검사한다. 여기에 W3 쌍을 더했다.
- 글자·상태 글자·강조·focus·입력 경계를 `bg.pressed` 위에서, focus와 입력 경계를 `bg.hover`·`bg.selected` 위에서.
- 주 버튼 채움 `action.primary.bg`를 바탕·크롬·면·raised·overlay 위에서 3:1(E3 W3-R1-03). 다크 주 버튼을 밝게 바꿨고, 흰 글자는 4.6:1 이상이다(A 4.92, B 4.71, C 4.61). hover·pressed 채움은 더 어두워 3:1에 못 미치지만, 잠깐의 상태이고 글자는 5.3:1 이상이다. W4의 B24 시험에 이 쌍을 넣을지 정한다.
- C의 `agent.*` 토큰: 마크는 8개 면 위에서 3:1, 명찰 글자는 마크 색 위에서 4.5:1.

결과 전체는 [contrast.json](contrast.json)이다.

```text
python -I docs/design/refine-2026-11/build.py
ink-seal       dark  83/83 pass; min text 4.92, min non-text 3.06
ink-seal       light 83/83 pass; min text 4.70, min non-text 3.02
clear-islands  dark  83/83 pass; min text 4.71, min non-text 3.06
clear-islands  light 83/83 pass; min text 4.98, min non-text 3.33
name-plate     dark  119/119 pass; min text 4.61, min non-text 3.07
name-plate     light 119/119 pass; min text 4.82, min non-text 3.20
```

- 앱도 같은 검사를 한다(`user_contrast_failures`). 세 테마 모두 설정 › 모양에 "대비 부족" 경고가 없어야 한다.
- 고대비 팔레트는 `quiet`의 것을 상속하므로 다시 검사하지 않았다.
- 목업의 인주 도장(채운 사각형 위 글리프)은 라이트 `bg.surface` on `danger.fg` 6.8:1, 다크 `bg.surface` on `danger.fg` 7.8:1이다.
- 목업의 명찰(C)은 테마의 `agent.*` 토큰과 `build.plate_letter`로 그린다. 하드코딩한 색은 없다.

## impeccable 10개 기준 점수

impeccable `critique-rubric.md`의 Nielsen 10개 기준을 0–4로 매겼다. H1 상태 가시성, H2 실제 세계와 맞음, H3 사용자 통제, H4 일관성, H5 오류 예방, H6 회상보다 인식, H7 유연성, H8 미적·최소, H9 오류 회복, H10 도움말이다.

- **채점자:** W3 구현자 자신이다. E3가 다시 채점한다.
- **`quiet` 기준:** 2026-11-30 비평은 전체 27/40이었다. 아래 장면별 `quiet` 점수는 같은 캡처를 내가 다시 매긴 값이라서 평균이 조금 높다(28.2).
- **테마만:** 이번 캡처 그대로의 점수다. 테마는 H8(미적)만 움직이고, 상태 표시·컨트롤·배치는 그대로라서 변화는 ±1이다.
- **목업 반영 시(예상):** W4–W7이 목업 제안을 구현했을 때의 예상이다. H1(주의 상태가 먼저 보임), H4(컨트롤 가족), H8이 바뀐다. 다른 기준은 행동이라 테마와 무관하다.

### 장면별 `quiet` 기준 (H1–H10)

| 장면 | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 | 합계 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| workspace | 3 | 3 | 3 | 2 | 3 | 3 | 3 | 2 | 3 | 2 | 27 |
| agents | 3 | 3 | 3 | 2 | 3 | 3 | 3 | 2 | 3 | 2 | 27 |
| new-task | 3 | 3 | 4 | 2 | 3 | 3 | 3 | 3 | 3 | 3 | 30 |
| review | 3 | 3 | 3 | 2 | 3 | 3 | 3 | 2 | 3 | 2 | 27 |
| orch-board | 3 | 3 | 3 | 2 | 3 | 3 | 4 | 1 | 3 | 3 | 28 |
| settings | 3 | 3 | 3 | 3 | 3 | 4 | 3 | 3 | 3 | 2 | 30 |

### 장면별 합계 /40 (테마만 → 목업 반영 시)

| 장면 | `quiet` | A 테마만 | A 반영 | B 테마만 | B 반영 | C 테마만 | C 반영 |
|---|---|---|---|---|---|---|---|
| workspace | 27 | 28 (H8+1: 한지 패널, 14px) | **31** | 26 (H8−1: hairline 빈 dock) | 30 | 27 (연보라 dock) | 30 |
| agents | 27 | 27 | **31** | 27 | 31 | 27 | 31 |
| new-task | 30 | 30 | **32** | 30 | 32 | 30 | 32 |
| review | 27 | 27 (종이 안 canvas 이음) | 29 | 27 | 29 | 27 | 29 |
| orch-board | 28 | 28 (열 상자·겹침 그대로) | 32 | 28 (열 상자·겹침 그대로) | 32 | 28 | 32 |
| settings | 30 | 31 (H8+1) | 31 | 31 (H8+1) | 31 | 30 | 31 |
| **평균** | **28.2** | **28.5** | **31.0** | **28.2** | **30.8** | **28.2** | **30.8** |

**반영 시 기준별 변화** (모든 장면 공통, 장면별 예외는 위 표의 괄호)
- **A:** H1 +1 (인주 도장 하나와 작업 행의 주의 건수), H4 +1, H8 +1~+2 (평상 상태가 먹색으로 가라앉음).
- **B:** H1 +1 (「확인할 것」 섬), H4 +1, H8 +1~+2. workspace는 빈 dock 섬의 hairline이 남아 +1에 그친다.
- **C:** H1 +1, H4 +1, H8 +1~+2 (회색 명찰). workspace는 dock을 `bg.surface`로 옮기기 전까지 연보라가 남아 +1에 그친다.
- **orch-board**는 세 방향 모두 같은 화면 코드(W7)에 달려 있으므로 같게 매겼다(E3 W3-R1-02).

어느 방향도 테마만으로는 W8 목표 32/40에 닿지 않는다. 목표는 W5–W7의 코드 변경에 달려 있다.

## 추천

**A · 한지 위의 인주를 추천한다.**

- **사용자 결정에 가장 맞는다.** "부드럽게"를 따뜻한 종이색, 선 없는 종이 면, 반경으로 만든다. "또렷하고 개성 있게"는 먹색 본문(면 위 14.1·16.4:1)과 인주 한 점으로 만든다. 세 방향 가운데 개성은 A가 가장 강하고, 다른 개발 도구에 흔치 않은 출처(한지·먹·인주)를 가진다.
- **상태 언어가 가장 단순하다.** 평상 상태는 먹색, 주의 상태는 인주 한 가지 표시다. PRODUCT 원칙 1(사람 손이 필요한 곳이 먼저 보인다)과 성공 기준(바로 찾는다, 오래 봐도 피로하지 않다)에 바로 맞는다.
- **`quiet`의 정신을 잇는다.** 크롬이 물러서고(원칙 2) 내용이 주인공이다. 바뀌는 것은 차가움과 평평함이다. C는 캡처에서 사이드바와 dock이 모두 연보라라서 크롬이 화면에서 가장 큰 색 면이 된다. B는 A와 같은 패널 구조에 hairline을 더해, 빈 dock이 테두리 있는 빈 상자로 보인다. 실행 보드의 0건 열과 카드 겹침은 세 방향 모두 같고 W7에서 고친다.
- **비용이 낮다.** GPUI에서 hairline이 없고 그림자는 면 2–3개뿐이다.
- 예상 점수는 A 31.0, B·C 30.8로 차이가 작다. 점수보다 위 세 이유가 A를 고른 근거다.

**A를 고를 때 남는 위험**
- 따뜻한 바탕이 낡은 종이처럼 읽힐 수 있다. G2에서 라이트 캡처를 꼭 같이 봐 달라.
- 승인 필요와 오류가 같은 인주색이다. W5에서 모양과 문구 구분을 계약으로 적어야 한다.
- 리뷰 diff 영역이 종이 면 안에서 `bg.canvas`로 칠해진다. W7에서 정리한다.

## 방향을 고른 과정 (impeccable shape · new-work-world)

- impeccable `shape`의 인터뷰는 건너뛰었다. 사용자 결정(느낌, Operate, 기본 테마 우선, 비평 4개 문제)이 이미 brief에 있고, 워커는 사용자에게 직접 물을 수 없다. 결정 페이지(`serve-question`)도 띄우지 않았다. **G2와 이 문서가 그 결정 라운드를 대신한다.**
- `concept-seed --scope direction --mode operate`를 실행했다(seed:0601ce67626b817a). 주어진 번호는 5번이었다.
- **근거 후보 7개** (사용자 세계에서, 공명 순서. 도구·계기는 제외):
  1. 한국 생활 앱의 화면 전통: 회색 바탕, 둥근 흰 카드, 큰 굵은 숫자, 파랑 하나. → B, IMPECCABLE'S PICK
  2. 서울 지하철 노선도와 역 번호 표지
  3. 원고지·모눈 노트
  4. 문구 인덱스 탭과 붙임쪽지 깃발
  5. **한지와 먹, 인주 도장(낙관)** → A, 주어진 방향
  6. 고려청자의 비색 유약
  7. 한글 글꼴 견본집
  - 재료군: 화면 전통(1, 7), 교통 그래픽(2), 종이·문구(3, 4, 5), 공예(6).
- **도전자 판정** (청중 공감, 제품 명료성 두 축):
  - 캐릭터 굿즈 카탈로그 → **경쟁(competitive)**. 청중 공감은 이기고 명료성은 진다. → C로 냈다.
  - 단색 제품 마케팅 화면 → 기각. **A에 더한 규율:** 강조색은 화면당 몇 번만 쓴다(쪽빛은 선택·focus·주 버튼뿐).
  - 카세트 J-카드 → 기각. **A에 더한 규율:** 시간·건수 같은 메타는 오른쪽 끝에 바짝 붙여 맞춘다.
  - 별자리 지도 → 기각. **A에 더한 규율:** 중요도는 색이 아니라 표시의 크기와 채움으로 올린다(도장 16 채움, 평상 14 선).
  - 중앙 레일 판식 → 기각. **A에 더한 규율:** 상태는 찍힌 표시다. 평상은 선, 주의는 채움, 끝남은 가라앉은 회색.
  - 가변 글꼴 견본 → 기각. **A에 더한 규율:** 글자 단계는 크기 대비가 분명해야 한다(22 · 16 · 14 · 12).
- impeccable의 플랫폼 경고(`windows-desktop`을 `web`으로 읽음)는 [PRODUCT.md](../../../PRODUCT.md#platform)의 결정대로 무시했다. `detect`, `shot`, `live`는 쓰지 않았다.

## 캡처와 재현

- **앱:** `pod-development-build`의 `target/release/pod-app.exe`(커밋 `5db3038`, `d63afbd`의 조상)를 읽기만 했다. 이 worktree에서 빌드하지 않았다.
- **테마 로드:** `POD_THEMES_DIR=target/qa/ui-refine/w3/themes`에 세 `theme.json`을 `<id>.json`으로 두었다.
- **명령** (방향마다, 다크·라이트 각각):

```powershell
$env:POD_THEMES_DIR = (Resolve-Path target/qa/ui-refine/w3/themes).Path
powershell -NoProfile -File tools/visual/capture.ps1 -Style ink-seal -Themes dark `
  -Scenes workspace,agents,review,orch-board,settings,new-task -Width 1024 -Height 700 `
  -Output target/qa/ui-refine/w3/ink-seal/1024x700/dark `
  -AppExe C:/Users/Sejin/orca/workspaces/pod/pod-development-build/target/release/pod-app.exe
```

- **크기:** 1024×700은 이 문서의 `captures/`에 있다. 1440×960 전체 크기는 커밋하지 않고 `target/qa/ui-refine/w3/<id>/1440x960/`에 두었다. 모니터: 1024×700은 DISPLAY2, 1440×960은 DISPLAY3이고 둘 다 96 DPI다(`manifest.json`의 `Display`). `new-task`로 끝난 실행은 스크립트가 실패로 끝나 `manifest.json`을 남기지 않았다.
- **알려진 실패:** `new-task` 장면은 PNG를 저장한 뒤 UIA 필수 노드 검사에서 실패한다. 이 빌드의 입력 안내 문구는 "작업명 (예: fix-login)"이고, 이 기준 커밋의 표는 "작업 이름 (예: fix-login"을 기대한다. 그림은 정상이라서 그대로 썼다. 그래서 `new-task`를 장면 목록의 마지막에 두었다.
- **목업:** `python -I docs/design/refine-2026-11/mockups.py`. 로컬 Edge headless와 `target/` 아래의 일회용 프로필을 쓴다. 네트워크와 글꼴 다운로드는 없다.
- **썸네일:** `sheet-*.png`는 1024×700 캡처 6장을 410×280으로 줄여 붙인 것이다.
