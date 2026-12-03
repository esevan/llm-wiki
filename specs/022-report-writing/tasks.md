# 구현 작업과 의존성 매트릭스

[스펙](spec.md) · [기술 설계](plan.md) · [데이터 모델](data-model.md) · [검증 계획](quickstart.md)

엔지니어 에이전트의 분해를 바탕으로 계획을 통합했다. **작업 24개, 게이트 3개**. P0는 데이터 보호·격리·복구·릴리스의 필수 작업, P1은 주간 작성 기본 가치, P2는 편집·재사용·레이아웃 확장이다. 행의 선행은 직접 의존성이고, W는 작업량이 같다고 놓은 구조적 순서다. 실제 소요일은 아직 산정하지 않았다.

## 전체 매트릭스

| ID | 파도 / 우선 | 직접 선행 | 결과물 | 추적 |
| --- | --- | --- | --- | --- |
| T01 | W0 / P0 | 없음 | 보고서 요청·블록·상태·오류 계약과 공용 fixture | FR1,4,9–11,13–16 |
| T02 | W0 / P0 | 없음 | macOS/Windows 교체 경합 스파이크, 지원 볼륨 및 안전한 실패 결정 | US7 |
| T03 | W1 / P0 | T01 | 보고서·요청·저널·revision·톤 스키마와 마이그레이션 | FR5,6,9,15,16 |
| T06 | W1 / P0 | T01 | AI 생성/정리 프롬프트 ID·schema·candidate validator | FR3,4,8,11,14,15 |
| T07 | W1 / P0 | T01 | 안전한 신규 파일·경로·해시 primitive | US1,7; FR5,9 |
| T04 | W1 / P1 | T01 | 읽기 전용 최근 태스크 페이지 | US1,4 |
| T09 | W1 / P1 | T01 | 기간·선택·태스크별 입력의 단일 편집 모델 | US1,3,4 |
| T05 | W2 / P0 | T01, T04 | 동결된 기간/근거 투영과 태스크별 예산 | US1–4; FR15 |
| T13 | W2 / P0 | T03, T07 | 보고서 전용 조회·전역 검색과 MCP 격리 | US1,5,11 |
| T17 | W2 / P0 | T02, T07 | 경합 안전한 교체와 복구 | US6,7 |
| T08 | W2 / P1 | T01, T06 | Markdown 렌더러와 결정적 목차 | US1,10 |
| T10 | W2 / P1 | T01, T09 | 가벼운 기본 작성 화면 | US1–4,11 |
| T15 | W2 / P2 | T03, T09 | 이전 작성 조건 및 톤 재사용 | US5 |
| T21 | W2 / P2 | T09 | 블록 순서/접기/태스크 동기화 reducer | US8,9 |
| T11 | W3 / P0 | T03, T05, T06, T08 | 전용 durable AI job과 생성 후보 저장 | US1,4,7,11 |
| T16 | W3 / P2 | T03, T13 | 편집기와 섹션 삭제·되돌리기 | US6,7 |
| T22 | W3 / P2 | T21, T06, T08 | 섹션 프리셋·직접 만들기 계약 | US8–10 |
| T12 | W4 / P0 | T03, T07, T11 | 결과 바이트 저장·재시도·재연결 | US1,7,11 |
| T19 | W4 / P0 | T01, T06, T16 | 제안 전용 AI 정리와 foreground origin | US6,7,10 |
| T18 | W4 / P2 | T16, T17 | AI 없이 수동 변경 저장 | US6,7 |
| T20 | W5 / P0 | T18, T19 | 정리 차이 표시와 정확한 후보 적용 | US6,7,10 |
| T14 | W5 / P1 | T04, T10, T12, T13 | 기본 화면과 보고서 native 명령 연결 | US1–4,7,11 |
| G1 | W6 / P0 | T12, T13, T14 | 기본 흐름·격리 내부 통과 게이트 | US1–4,7,11 |
| G2 | W7 / P0 | G1, T15, T20 | 재사용·편집 보호 내부 통과 게이트 | US5–7,10,11 |
| T23 | W7 / P2 | G1, T10, T22 | 선택형 레이아웃 UI 연결 | US8–10 |
| T24 | W8 / P1 | T23, G2 | 기능 문서·시나리오-테스트 연결·집중 재실행 | FR1–16 |
| G3 | W9 / P0 | T24, G2 | 전체 스펙 릴리스 판정 | 전체 |

## 작은 작업 단위 및 완료 기준

Rust 경로는 별도 표기가 없으면 `src-tauri/src/` 기준이다. frontend 경로의 `app/`은 `frontend/src/app/` 아래다. 기존 설계와 실제 구현 사이에 차이가 생기면 먼저 계약·의존성·회귀 테스트를 갱신한다.

- [ ] T01 보고서 요청·블록·상태·오류 계약과 공용 fixture. **대상:** domain/report.rs; frontend/src/types/report.ts (신규). **완료:** Rust/TS가 같은 정상·비정상 요청을 판정.
- [ ] T02 macOS/Windows 교체 경합 스파이크, 지원 볼륨 및 안전한 실패 결정. **대상:** native/vault.rs; native/knowledge_archive.rs; adapters/vault/mod.rs. **완료:** 실제 교체된 predecessor를 저장·검증하거나 교체 없이 실패; 사본 fallback 조건 문서화.
- [ ] T03 보고서·요청·저널·revision·톤 스키마와 마이그레이션. **대상:** native/migrations.rs; native/report_schema.sql; adapters/sqlite/report_repository.rs (후자 둘 신규). **완료:** 이전 DB 보존, 키 충돌·재시작·복구 상태.
- [ ] T04 읽기 전용 최근 태스크 페이지. **대상:** adapters/sqlite/report_task_projection.rs (신규); application/task_service.rs 참조. **완료:** 진행/정제/완료 중복 제거, Capture 제외, outbox 무변경.
- [ ] T05 동결된 기간/근거 투영과 태스크별 예산. **대상:** application/report_evidence.rs (신규); native/settings.rs. **완료:** DST·묵은 Knowledge·실제 사건일·누락·권위와 잘림 fixture, 미해결 충돌 및 확인된 계획/성과 구분.
- [ ] T06 AI 생성/정리 프롬프트 ID·schema·candidate validator. **대상:** workflow_foundation.rs; workflow_foundation/structured_output.rs; workflow_foundation/prompts/report.rs (신규). **완료:** 추가/중복 block ID, 미선택 source ID와 임의 경로 거부. 주장별 근거 연결, 미지원·충돌 주장과 별도 검토 메모 fixture.
- [ ] T07 안전한 신규 파일·경로·해시 primitive. **대상:** adapters/vault/report_files.rs (신규). **완료:** 정규 경로·symlink 거부, 동일 바이트 재생, 경쟁 파일 no-clobber.
- [ ] T08 Markdown 렌더러와 결정적 목차. **대상:** application/report_markdown.rs (신규). **완료:** 중복·한영 제목과 삭제 후 목차, 초안 표지, 생략 블록의 제목·목차 제외, 본문·요약·Wiki 주석·복사에 미확인 사항/검토 메모 없음, 원시 로그·지시어 미출력.
- [ ] T09 기간·선택·태스크별 입력의 단일 편집 모델. **대상:** frontend/src/features/reports/reportDraftReducer.ts (신규). **완료:** 기간/검색 변경 후 선택과 입력 보존.
- [ ] T10 가벼운 기본 작성 화면. **대상:** frontend/src/features/reports/ReportComposer.tsx (신규). **완료:** 기본 경로, 키보드, 선택 상태·직접 지정 및 저장 위치 안내.
- [ ] T11 전용 durable AI job과 생성 후보 저장. **대상:** native/jobs.rs; native/job_results.rs; application/report_generation.rs (신규); tests/fakes/openai_server.mjs. **완료:** 재시작/취소 경계, 기존 작업 우선순위 동일, 큐에 원시 입력 없음.
- [ ] T12 결과 바이트 저장·재시도·재연결. **대상:** application/report_save.rs (신규). **완료:** 동일 후보와 경로, 모델 호출 증가 0, 중복 문서 0, 단계 구분.
- [ ] T13 보고서 전용 조회·전역 검색과 MCP 격리. **대상:** application/report_discovery.rs (신규); native/vault*.rs; native/retrieval_index.rs; adapters/vault/mod.rs. **완료:** 일반 Knowledge 무변경, 이동 marker·오래된 index/evidence grant 차단.
- [ ] T14 기본 화면과 보고서 native 명령 연결. **대상:** application/report_service.rs (신규); native/mod.rs; lib.rs; frontend/src/services/tauriApplicationClient.ts; app/App.tsx·Sidebar.tsx. **완료:** 앱 흐름에서 저장/재개/다시 열기, 오류와 저장 여부 표시, 편집 화면 섹션 옆 전용 검토 메모, 전부 생략 시 파일 미생성.
- [ ] T15 이전 작성 조건 및 톤 재사용. **대상:** application/report_preferences.rs; frontend/src/features/reports/ReportReuse.tsx (신규). **완료:** 기간 재계산/재확인, 명시적 복사만, 과거 본문 모델 미전송.
- [ ] T16 편집기와 섹션 삭제·되돌리기. **대상:** frontend/src/features/reports/ReportEditor.tsx 및 reportEditReducer.ts (신규). **완료:** 파일은 읽기, 로컬 편집 유지, 전체 삭제 차단, 재열기.
- [ ] T17 경합 안전한 교체와 복구. **대상:** adapters/vault/report_files.rs. **완료:** 실제 predecessor 보존, 충돌·재시작·지원 불가 볼륨 테스트.
- [ ] T18 AI 없이 수동 변경 저장. **대상:** application/report_edit.rs (신규); ReportEditor. **완료:** 현재 파일 해시 바뀌면 거부, 사용자 편집과 외부 원본 유지.
- [ ] T19 제안 전용 AI 정리와 foreground origin. **대상:** application/report_cleanup.rs (신규); native/foreground_jobs.rs. **완료:** Task ID 차용 금지. 남은 편집본만 전송, 정리 후보 저장 금지.
- [ ] T20 정리 차이 표시와 정확한 후보 적용. **대상:** application/report_edit.rs; ReportEditor. **완료:** 정확한 파일/편집 해시, 늦은 응답·취소·충돌·TOC 갱신.
- [ ] T21 블록 순서/접기/태스크 동기화 reducer. **대상:** frontend/src/features/reports/reportDraftReducer.ts 또는 분리 모듈. **완료:** 태스크 추가·삭제·접기·키보드 재배치 시 나머지 입력 보존.
- [ ] T22 섹션 프리셋·직접 만들기 계약. **대상:** frontend/src/features/reports/reportPresets.ts 및 공용 fixture. **완료:** 한국어/영어 기본값, 입력 오버라이드, 목차 결정적 동작.
- [ ] T23 선택형 레이아웃 UI 연결. **대상:** frontend/src/features/reports/ReportLayout.tsx (신규); ReportComposer. **완료:** 접힌 기본 흐름은 그대로, 배치와 지시어를 한눈에 수정.
- [ ] T24 기능 문서·시나리오-테스트 연결·집중 재실행. **대상:** docs/features/report-writing{,.ko}.md; 기존 README 인덱스; scripts/desktop_e2e_helpers.mjs; frontend/src/test/desktopScenario.ts. **완료:** 시나리오 11개 추적, 미확인 사항·검토 메모의 본문/요약/복사/Wiki 유출 및 빈 파일 방지, KO/EN·넓고 좁은 폭 검토, 실제 IPC/재시작만 선별.

## 우선순위 및 병렬 배치

- W0: T01, T02
- W1: T03, T06, T07, T04, T09
- W2: T05, T13, T17, T08, T10, T15, T21
- W3: T11, T16, T22
- W4: T12, T19, T18
- W5: T20, T14
- W6: G1
- W7: G2, T23
- W8: T24
- W9: G3

- 구조적으로 가장 긴 경로의 한 예: `T01 → T04 → T05 → T11 → T12 → T14 → G1 → T23 → T24 → G3`. 실제 일정의 위험 경로는 **T02 → T17 → T18**이다. 교체 안전은 제품 UI가 다 만들어진 뒤 확인하지 않는다.
- **우선 시작:** T01 계약과 T02 지원 볼륨 검증을 동시에 시작한다. T07 최초 신규 저장은 T02 교체 방식 결론을 기다리지 않는다. 신규 생성은 별도의 검증된 no-clobber 계약을 따른다. T17 수정 적용만 T02 판단에 의존한다.
- **P2를 기다리지 않는 P1:** 편집·기본 생성과 별개로 톤 및 레이아웃 reducer/preset은 typed fixture로 먼저 진행할 수 있다. 최종 advanced UI 통합은 G1 이후, 최종 릴리스는 G2/G3 이후만 가능하다. 중간 게이트는 내부 검증 단계이며 전체 스펙의 완료가 아니다.
- **공유 파일 충돌:** T14가 `native/mod.rs`, `lib.rs`, Tauri client·공용 라우팅 등록을 한 번에 통합한다. T11(백그라운드)과 T19(포그라운드)는 별도 파일 경계를 유지한다. T07/T17의 파일 쓰기와 T13 경로 분류는 공통 계약을 사용하고 같은 파일은 순차 인계한다. T09 기본 reducer를 T21이 인수하거나 독립 모듈로 확장하고, T10 화면 변경을 합친 뒤 T23이 컴포저를 연결한다.
- **실패하면 순서를 바꿀 것:** T02에서 교체 보장을 입증하지 못하면 대상 환경은 충돌 표시·명시적 사본 경로를 먼저 만든 뒤 재검증한다. T13에 회귀가 있으면 G1을 통과시키지 않는다. UI 진행과 별개로 안전·격리를 먼저 복구한다.

## 게이트 증빙

1. G1: KO/EN 정상 보고서, 근거/기간, 후보가 있는 저장 실패 재시도·재시작, 실제 Wiki 노트 한 개와 다시 열기, 검색 비노출, 기존 Task/Knowledge/큐 불변.
2. G2: 늦게 돌아온 정리 후보가 새 편집을 덮지 않음, 외부 writer 내용과 사용자의 수동 편집 각각 보존, 삭제된 내용과 예전 프롬프트가 provider 요청에 없음, 미승인 저장 없음. 기존 Knowledge 편집/발행 회귀 포함.
3. G3: 표준 React/Rust/경계 테스트, macOS·Windows 파일 계약을 확인. 실제 Tauri invoke와 재시작을 fake 환경에서 확인해야 할 때만 `report-write-reopen` 패키지 시나리오를 새로 등록해 최종 변경 후 해당 시나리오만 실행. 모델이 의미를 보존하는 실제 품질은 구조 검증이 아닌 별도 synthetic 평가 대상으로 둔다.
