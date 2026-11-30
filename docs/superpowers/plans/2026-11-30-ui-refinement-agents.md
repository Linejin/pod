# 기본 테마 UI 다듬기: 에이전트별 작업 계획

작성: 2026-11-30 · 코디네이터: `pod-improvements`(`development`) · 실행: Orca 워커

## 목표와 사용자 결정

2026-11-30 impeccable 평가에서 Pod UI는 27/40점이었다. 투박함의 원인은 네 가지다:
- 사이드바와 에이전트 목록의 상태 색 소음
- 화면마다 다른 컨트롤 모양
- 평평하고 작은 글자 위계
- 빈 상자와 겹친 카드

사용자가 정한 내용:
- **느낌:** 전반적으로 **부드럽게**, 그러면서 **또렷하고 개성 있게**.
- **범위:** **기본 테마만 먼저.** 공용 컴포넌트 변경은 다른 테마에도 반영되므로, 나머지 17개 테마는 회귀만 확인한다.
- **방식:** 워커가 진행하고, 코디네이터가 검토와 통합을 맡는다.

기존 "04 조용한 편집기"(`quiet`)는 보존한다. 새 기본 스타일 테마를 추가하고 기본값을 그쪽으로 바꾼다(제안. G2에서 확정).

## 공통 규칙 (모든 워커)

- **작업 위치:** `development`의 기준 커밋에서 각자 브랜치와 Orca worktree를 만든다. 자기 브랜치에만 커밋하고, push·병합하지 않는다.
- **impeccable 사용:** 사용자 수준에 설치돼 있다. 시작할 때 다음을 한 번 실행한다:
  `& "C:/Users/Sejin/.claude/plugins/cache/impeccable/impeccable/4.12.0/skills/impeccable/scripts/impeccable.cmd" context`
  - PRODUCT.md, DESIGN.md, `docs/10-ui-design.md` D4·D5를 읽는다.
  - UI 코드를 고치기 직전에 `reference/craft-floor.md`를 읽는다.
  - Pod는 GPUI 네이티브 앱이다. `detect`, `shot`, `live`는 쓰지 않고, 시각 확인은 아래 캡처로 한다.
- **캡처:**
  - `tools/visual/capture.ps1`, `--ui-fixture` 모드, 다크·라이트, 1024×700 및 기본 크기.
  - W1이 스크립트를 이 PC에서 돌게 고치기 전까지는 각자 임시 복사본을 쓰지 않는다.
  - 장면 목록: `workspace`, `new-task`, `terminal`, `review`, `settings`, `palette`, `agents`, `editor`, `orch-board`, `gates`, `notifications`.
- **검증:**
  - 바꾼 크레이트의 시험과 `cargo clippy --locked -D warnings`.
  - 문서를 바꿨으면 `tools/check-docs.ps1`.
  - 바뀐 장면의 전후 캡처를 `target/qa/ui-refine/<워커>/`에 둔다.
- **파일 소유:** 아래 표의 범위만 수정한다. 다른 워커의 파일이 필요하면 `ask`로 코디네이터에게 묻는다.
- **중앙 문서:** `docs/24`, `docs/25`, `docs/27`은 코디네이터만 고친다.
- **완료 보고 (`worker_done`):** 커밋, 바꾼 파일, 문서, 실행한 명령과 결과, 캡처 경로, 남은 위험.

## 단계와 의존 관계

모든 W 단계는 아래 평가 루프(W → E → pass/revise)를 거친 뒤 다음 단계로 넘어간다.

```text
W1 캡처 도구 ─┐
W2 제품 맥락 ─┴─▶ [G1 PRODUCT.md 승인] ─▶ W3 시각 방향 시안 ─▶ [G2 방향 선택]
   ─▶ W4 토큰·테마·글자 ─▶ ┬─ W5 공용 컴포넌트(pod-ui)
                           ├─ W6 작업대 화면(사이드바·에이전트·상태줄)
                           └─ W7 대화상자·설정·보드·리뷰 화면
   ─▶ W8 통합 QA·기준 이미지 ─▶ [G3 사용자 전후 확인] ─▶ 코디네이터 통합·재빌드
```

동시에 실행하는 워커는 최대 4개다. 대화 보기 기능 워커(`feat/session-transcript-view`)가 `sessions_ui`와 `project_graph/history_view.rs`를 수정 중이다. 그 기능을 통합하기 전에는 W6과 W7이 이 파일들을 건드리지 않는다.

## 평가 루프 (모든 구현 단계 공통)

사용자 요청(2026-11-30): 단계마다 결과를 평가하고, 개선이 필요하면 다시 돌린다.

```text
구현 워커 Wn ──worker_done──▶ 평가 워커 En(새 컨텍스트) ──판정──┬─ pass     ─▶ 게이트 또는 통합
       ▲                                                      ├─ revise   ─▶ 지적 사항을 Wn에 send (라운드 +1)
       └───────────────────────── 수정 후 worker_done ◀──────┘
                                                              └─ escalate ─▶ 사용자 결정
```

### 역할 분리
- **구현자(Wn):** 자기 브랜치에서 만들고 고친다. 평가 지적을 받으면 같은 dispatch에서 수정한다(`orca orchestration send`로 재개). 그래서 앞선 맥락이 유지된다.
- **평가자(En):** 라운드마다 **새 워커**로 시작해 이전 판단에 끌려가지 않게 한다. 제품 코드는 수정하지 않는다.
  - 받는 것: 설계·계획, DESIGN.md 계약, 대상 브랜치와 커밋, 이 단계의 평가 기준, 그리고 이전 라운드 지적 목록(해결됐는지 확인하는 용도).
  - 받지 않는 것: 구현자의 자체 평가 문장.
  - 캡처와 시험은 평가자가 직접 다시 실행하고, 구현자가 낸 이미지는 참고로만 본다.
  - 다른 시각이 필요한 단계(W3, W8)는 사용자가 원하면 평가자를 Codex로 둔다.
- **코디네이터:** 판정을 받아 다음 행동을 정한다. 판정을 바꾸거나 기준을 낮추지 않는다. 기준을 바꾸려면 사용자 결정이 필요하다.

### 판정 형식
평가자는 `target/qa/ui-refine/<단계>/round-<n>/verdict.json`과 `report.md`를 쓰고 `worker_done`으로 보고한다.

```json
{
  "stage": "W5", "round": 2, "commit": "<sha>",
  "verdict": "pass | revise | escalate",
  "scores": { "impeccable_total": 31, "max": 40, "h4_consistency": 3, "h8_aesthetic": 3 },
  "checks": [ { "id": "tests", "result": "pass", "evidence": "..." } ],
  "findings": [
    { "id": "W5-R2-03", "severity": "P1", "where": "crates/pod-ui/src/components/buttons.rs:62",
      "issue": "...", "evidence": "round-2/dark-new-task.png", "fix": "...", "repeat_of": "W5-R1-02" }
  ]
}
```

### 판정 규칙
- **pass:** P0·P1이 0건이고, 아래 단계 기준을 모두 충족한다. P2 이하는 기록하고 다음 단계나 W8로 넘긴다.
- **revise:** P0·P1이 있거나 단계 기준을 하나라도 못 맞춘다. 코디네이터가 `findings`를 구현자에게 보낸다.
- **escalate:** 다음 중 하나면 루프를 멈추고 사용자에게 묻는다.
  - 라운드가 **3회**를 넘었다.
  - 같은 지적(`repeat_of`)이 두 라운드 연속 남았다.
  - 이전 라운드보다 점수가 떨어졌다.
  - 지적이 사용자 결정(방향, 범위, 기본값)과 충돌한다.
- 판정 기록은 `target/qa/ui-refine/loop-ledger.md`에 단계·라운드별 한 줄로 쌓는다(판정, 점수, P0–P3 수, 커밋). 코디네이터가 작성한다.

### 단계별 평가 기준
| 단계 | 평가자 | 통과 기준 |
|---|---|---|
| W1 | E1 | 이 PC에서 장면 2개 이상의 캡처와 UIA 트리 성공, 쉼표로 구분한 장면 목록 처리, `compare-selftest`·`uia-selftest` 통과, 하드코딩 경로 0건 |
| W2 | E2 | PRODUCT.md가 사용자 결정 세 가지(부드럽게·또렷하게, Operate, 기본 테마 우선)를 담고, 근거 없는 사용자 정보를 지어내지 않음. DESIGN.md가 `docs/10`·테마 파일과 모순되지 않고 같은 내용을 중복하지 않음. 문서 검사 통과 |
| W3 | E3 | 방향마다 장면 6개 × 다크·라이트 캡처 완비. 각 방향이 "부드럽게"와 "또렷·개성"을 어떻게 만족하는지 근거가 있음. 텍스트 4.5:1, 비텍스트 3:1. 방향끼리 실제로 다름(색만 바꾼 변형 금지). 장면별 impeccable 평가 점수 표 |
| W4 | E4 | 새 테마가 `gen.py`로만 생성됨. 대비 시험(텍스트 4.5, 테두리·포커스·컨트롤 3.0, hover·선택 배경 포함)이 모든 테마·모드에서 통과. 기본값 변경과 `quiet` 보존. 글자 단계 토큰이 DESIGN.md 계약과 일치 |
| W5 | E5 | 버튼 3종·분절·입력·배지·상태의 7개 상태를 갤러리 캡처로 확인. 접근성 이름 유지, B25 role. `pod-ui` 시험·clippy 통과. impeccable 4(일관성)·8(미적) 각 3점 이상 |
| W6 | E6 | workspace·agents 장면에서 평상 상태가 회색이고 주의 상태만 색. 잘린 이름에 툴팁. 개발자 용어(podd·worker·Run·worktree·Gate)는 유지. Gate 배지에 포커스·role. impeccable 8(미적) 3점 이상, 1(상태 가시성) 하락 없음 |
| W7 | E7 | new-task·settings·orch-board·review·gates 장면 정리. B23의 지정 위치 전부를 키보드와 UIA로 확인. 빈 열과 카드 테두리 감소. impeccable 4·8 각 3점 이상 |
| W8 | E8 | 기본 테마 impeccable 합계 **32/40 이상**(이전 27). 17개 테마 회귀에서 깨진 장면 0. 기준 이미지 차이를 모두 검토함. 대비 시험 통과. P0·P1 0건 |

## 워커별 범위

### W1 · 캡처 도구 이식 (즉시, W2와 병렬)
- **목표:** 시각 회귀 도구가 이 PC에서 돌게 한다.
  - `capture.ps1`의 하드코딩 경로(`C:\ai\ide\tools\cpu-gate.ps1`, `RUSTC_WRAPPER`)를 선택 사항으로 바꾼다. 없으면 건너뛰거나 환경 변수로 받는다.
  - `-Scenes`를 `-File`로 넘겨도 배열로 해석되게 한다(쉼표 문자열 분리).
  - 보조 모니터가 작으면 안내하고, 주 모니터를 선택할 수 있게 한다.
- **소유:** `tools/visual/*`, `tools/visual/README.md`.
- **완료 기준:**
  - `powershell -NoProfile -File tools/visual/capture.ps1 -Scenes workspace,review -Width 1024 -Height 700`이 이 PC에서 성공하고, 장면별 PNG와 UIA 트리가 나온다.
  - `compare-selftest.ps1`과 `uia-selftest.ps1`이 통과한다.
- **impeccable:** 사용 안 함.

### W2 · 제품 맥락 정리 (즉시)
- **목표:** `/impeccable init`으로 루트에 `PRODUCT.md`를 쓰고, `/impeccable document`로 `DESIGN.md`를 쓴다.
  - DESIGN.md는 `docs/10` D4·D5와 `crates/pod-ui/themes`를 링크하고, 같은 내용을 두 번 적지 않는다.
  - init 인터뷰의 질문은 `ask`로 코디네이터에게 보낸다. 코디네이터가 사용자에게 전달한다.
  - 사용자가 정한 "부드럽게 + 또렷하고 개성 있게", "Operate 모드", "기본 테마 우선"을 반영한다.
- **소유:** `PRODUCT.md`, `DESIGN.md`(새 파일), 필요하면 `.impeccable/` 설정.
- **완료 기준:**
  - 문서 검사 통과.
  - 코디네이터가 **G1**(사용자 승인)을 받는다.

### W3 · 시각 방향 시안 (G1 이후)
- **목표:** `/impeccable shape`와 new-work-world 지침으로 기본 테마의 시각 방향 2–3개를 만든다.
  - 각 방향은 **사용자 테마 JSON**(`POD_THEMES_DIR`, `"extends"`)으로 표현한다. 색, 면 모델, 반경, 그림자, 밀도, 글자 크기가 대상이다.
  - 에이전트 상태를 Pod다운 방식으로 표현하는 방안을 목업 PNG와 짧은 설명으로 함께 낸다.
  - 이 단계에서 제품 코드는 바꾸지 않는다.
- **산출물:** `docs/design/refine-2026-11/` 아래에 방향별 테마 JSON과, 장면 6개의 다크·라이트 캡처. 비교 문서 1장에 장점, 비용, impeccable 기준 점수를 적는다.
- **완료 기준:** 코디네이터가 비교 문서를 사용자에게 보여 **G2**(방향 선택)를 받는다.

### W4 · 토큰·테마·글자 (G2 이후, 다음 단계의 선행 작업)
- **목표:**
  - 고른 방향을 새 내장 스타일 테마로 만든다. `tools/themes/gen.py`로 생성하고, 손으로 편집하지 않는다.
  - 기본값을 새 테마로 바꾸고, 기존 `quiet`는 유지한다.
  - `/impeccable typeset`에 따라 글자 크기 4단계와 굵기 2단계, 한글 줄 높이를 토큰으로 정한다.
  - B24: 모든 테마·모드에서 대비를 자동 검사하는 시험을 `pod-ui/tests/theme_keys.rs`에 추가한다. 텍스트 4.5:1, 테두리·포커스·컨트롤 3:1을 hover·선택 배경까지 확인하고, 실패한 테마는 `gen.py` FIXES로 고친다.
- **소유:** `crates/pod-ui/themes/*`, `tools/themes/gen.py`, `crates/pod-ui/src/{themes.rs,tokens.rs,theme.rs}`, `crates/pod-ui/tests/theme_keys.rs`, `docs/10` D5 표.
- **산출물 계약:** W5–W7이 쓸 토큰 이름(글자 단계, 반경, 면 단계, 상태 강조)을 DESIGN.md에 적는다.

### W5 · 공용 컴포넌트 (`pod-ui`, W4 이후, W6·W7과 병렬)
- **목표:** `/impeccable polish`와 `quieter`.
  - 버튼은 주 버튼·보조(ghost)·위험 3종만 남기고, 외곽선은 입력란에만 쓴다.
  - 분절 컨트롤을 공용으로 하나 만든다.
  - 입력란, 배지, 상태 표시를 통일한다: 평상 상태는 회색, 주의 상태만 색과 글자.
  - 에이전트 마크를 단색 실루엣으로 바꾼다.
  - B25의 목록 role 헬퍼도 여기서 만든다.
- **소유:** `crates/pod-ui/src/components/*`, `crates/pod-ui/src/controls/*`, `crates/pod-ui/src/{status.rs,agent.rs}`, `crates/pod-ui/examples/gallery.rs`.
- **완료 기준:**
  - 갤러리와 캡처에서 모든 상태(기본, hover, focus, active, disabled, loading, error)를 확인한다.
  - 기존 접근성 이름은 유지한다.
  - `cargo test --locked -p pod-ui`.

### W6 · 작업대 화면 (W4 이후)
- **목표:** `/impeccable quieter`, `layout`, `clarify`.
  - 사이드바, 에이전트 트리, 상태 표시줄, 제목줄의 색 소음을 줄이고 정렬을 맞춘다.
  - 잘린 작업 이름에 툴팁을 달고, 행 오른쪽 정보를 줄인다.
  - 사이드바 머리 아이콘의 인식성을 높인다.
  - 화면 용어는 개발자 용어를 그대로 쓴다(사용자 결정 2026-11-30). 용어를 바꾸지 말고, 표기 일관성(대소문자·띄어쓰기)만 맞춘다.
  - B23 중 `orch.rs`의 Gate 배지를 고친다.
- **소유:** `crates/pod-app/src/workspace/{sidebar.rs,status_bar.rs,shell.rs}`, `crates/pod-app/src/tree.rs`, `crates/pod-app/src/layouts/workbench*`, `crates/pod-app/src/orch.rs`, 해당 `strings` 항목.
- **W5와의 경계:** 공용 컴포넌트의 모양은 W5가, 그 컴포넌트를 쓰는 배치는 W6이 맡는다. 컴포넌트 API가 필요하면 `ask`로 묻는다.

### W7 · 대화상자·설정·보드·리뷰 화면 (W4 이후)
- **목표:** `/impeccable layout`, `clarify`, `polish`.
  - 새 작업 등 대화상자의 필드 격자, 라벨, 바닥줄을 정리한다.
  - 설정의 테마 갤러리를 정리한다.
  - 실행 보드의 0건 열을 접고, 카드 테두리 대신 면과 간격으로 구분한다.
  - 리뷰의 빈 상태와 오류 배너를 정리한다.
  - B23의 Gate **터미널 열기**, 리뷰 카드·체크, 편집기 취소를 고친다.
  - B25의 리뷰 파일 목록과 빠른 열기를 고친다.
- **소유:** `crates/pod-app/src/workspace/dialogs.rs`, `crates/pod-app/src/chrome/{settings.rs,palette.rs,notifications.rs}`, `crates/pod-app/src/orch_ui/*`, `crates/pod-app/src/review/*`, `crates/pod-app/src/gates.rs`, `crates/pod-app/src/groups/*`, `crates/pod-editor/src/ui/{quick_open.rs,workspace/render_overlays.rs}`, 해당 `strings` 항목.

### W8 · 통합 QA와 기준 이미지 (W5–W7 통합 후)
- **목표:**
  - 통합한 `development`에서 기본 테마의 장면 11개를 다크·라이트·고대비로 캡처한다.
  - 나머지 17개 테마는 장면 3개(workspace, new-task, review)로 회귀를 확인한다.
  - `/impeccable critique`를 다시 실행해 이전 27/40과 비교한다.
  - UIA 필수 노드를 확인한다.
  - 바뀐 이미지를 모두 육안으로 확인한 뒤 `tools/visual/baseline`을 갱신한다.
- **소유:** `tools/visual/baseline/*`, `tools/visual/uia-required.ps1`, `docs/10`에 결과 절을 추가한다.
- **완료 기준:**
  - 전후 비교 문서를 만든다.
  - 비교 결과는 모든 차이를 검토했고 의도한 차이만 남았다는 상태여야 한다.
  - 대비 시험이 통과한다.
  - 코디네이터가 **G3**(사용자 전후 확인)을 받는다.
- **B26:** 실제 Narrator 낭독은 잠금 해제된 대화형 세션이 필요하다. 가능하면 이 단계에서 실행하고, 안 되면 BLOCKED로 남긴다.

## 코디네이터 역할

- 기준 커밋을 정하고 워커를 시작한다(`orca orchestration`). 질문에 답하고, 사용자 결정이 필요하면 G1–G3로 전달한다.
- 통합 순서: W1 → W2 → (G1) → W3 → (G2) → W4 → W5 → W6 → W7 → W8 → (G3).
- 각 단계는 [평가 루프](#평가-루프-모든-구현-단계-공통)에서 **pass**를 받은 커밋만 통합하거나 게이트에 올린다. 사용자 게이트(G1–G3)에는 마지막 평가 보고서와 루프 기록을 함께 보여준다.
- 동시 실행 4개 제한에는 평가 워커도 포함한다. 예: W5·W6·W7을 병렬로 돌리면 평가자는 한 번에 하나씩 돌린다.
- 통합할 때마다 대상 크레이트의 시험을 확인하고, `docs/24`(B23–B25 상태), `docs/25`, `docs/27`을 갱신한다.
- G3 뒤에 `pod-development-build`를 다시 빌드한다(사용자가 앞서 허락한 절차).

## 위험

- GPUI 렌더링은 웹 도구로 검증할 수 없다. impeccable 감지기 없이 캡처를 눈으로 검토하는 데 의존한다.
- W5와 W6·W7이 같은 컴포넌트 API에 의존한다. W5가 API를 먼저 커밋하고 이름을 알리면, W6·W7이 그 위에 리베이스한다.
- 기본 테마 변경은 기존 사용자의 화면을 바꾼다. 설정의 `quiet` 선택으로 되돌릴 수 있음을 변경 기록에 남긴다.
