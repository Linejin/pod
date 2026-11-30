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

```text
W1 캡처 도구 ─┐
W2 제품 맥락 ─┴─▶ [G1 PRODUCT.md 승인] ─▶ W3 시각 방향 시안 ─▶ [G2 방향 선택]
   ─▶ W4 토큰·테마·글자 ─▶ ┬─ W5 공용 컴포넌트(pod-ui)
                           ├─ W6 작업대 화면(사이드바·에이전트·상태줄)
                           └─ W7 대화상자·설정·보드·리뷰 화면
   ─▶ W8 통합 QA·기준 이미지 ─▶ [G3 사용자 전후 확인] ─▶ 코디네이터 통합·재빌드
```

동시에 실행하는 워커는 최대 4개다. 대화 보기 기능 워커(`feat/session-transcript-view`)가 `sessions_ui`와 `project_graph/history_view.rs`를 수정 중이다. 그 기능을 통합하기 전에는 W6과 W7이 이 파일들을 건드리지 않는다.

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
  - `podd 연결됨` 같은 내부 용어를 사용자 용어로 바꾼다.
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
- 통합할 때마다 대상 크레이트의 시험을 확인하고, `docs/24`(B23–B25 상태), `docs/25`, `docs/27`을 갱신한다.
- G3 뒤에 `pod-development-build`를 다시 빌드한다(사용자가 앞서 허락한 절차).

## 위험

- GPUI 렌더링은 웹 도구로 검증할 수 없다. impeccable 감지기 없이 캡처를 눈으로 검토하는 데 의존한다.
- W5와 W6·W7이 같은 컴포넌트 API에 의존한다. W5가 API를 먼저 커밋하고 이름을 알리면, W6·W7이 그 위에 리베이스한다.
- 기본 테마 변경은 기존 사용자의 화면을 바꾼다. 설정의 `quiet` 선택으로 되돌릴 수 있음을 변경 기록에 남긴다.
