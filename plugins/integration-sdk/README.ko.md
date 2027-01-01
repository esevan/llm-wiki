# 양방향 Integration Plugin SDK v2 (동작 검증용)

기존 앱의 **실제 WASM Worker**에서 Jira·Slack 예제를 실행한다.
SQLite를 사용하는 공통 참조 Host와 가상 HTTP 응답으로 계약을 검증하며,
실제 외부 계정·네트워크·Task DB에는 접근하지 않는다.
기존 입력 전용 v1 Filesystem 플러그인은 그대로 유지한다.

## 책임 분리

| 공통 Host | 개별 Plugin |
|---|---|
| 연결/계정 범위와 명시적 권한, 이벤트 구독·라우팅 | 공급자 이벤트 해석과 stable ID 결정 |
| Capture 스크리닝, 후보 선택, Task 연결의 영속화 | 공급자 고유 target schema와 action schema |
| Agent가 작성한 입력과 실행 계획의 계약 검사 | 입력을 해당 공급자의 API 요청으로 변환 |
| 사용자 승인, 권한 제한 및 승인한 요청 실행 | 공급자 응답 해석과 receipt 생성 |
| Outbox 상태 및 중복/재전송 방지 | 공급자별 결과 확인 전략(후속) |

Host 코드에는 Jira·Slack API 경로나 공급자 필드가 없다.
Jira ADF·이슈 ID·상태 전환, Slack 채널 ID·thread_ts·ok값 판단을
각 Plugin에서 처리한다. Host는 승인한 정확한 목적지·계정·요청만 실행한다.
작업로그나 외부에서 수집한 텍스트에 단순 멘션이 나타났다고 전송하지 않는다.

[SDK 0.1.0 개발자 가이드](../sdk/README.ko.md)를 참조한다.

공통 [SDK 네이밍 규칙](../sdk/NAMING.ko.md)을 먼저 확인한다.

SDK 확정 전 [설계 리뷰 및 검증 기준](DESIGN_REVIEW.md)도 확인한다.

## 계약과 예제

- [Manifest](manifest.schema.json): 구독 이벤트, 선언형 Action과 입력/대상 스키마, 제한된 HTTP capability.
- [Wire 계약](protocol.schema.json) / [Rust SDK](../sdk/rust/src/integration.rs)
- [Jira](examples/jira/manifest.json), [Slack](examples/slack/manifest.json)
- [두 플로의 Mermaid 시퀀스](sequence-examples.ko.md)
- [패키징 및 테스트 실행 지침 (영문)](README.md)

`normalize`는 원본 이벤트를 Capture 후보로 변환하고, `prepare`는
정해진 Action과 대상에 맞는 HTTP 실행 계획을 반환한다.
`interpret`는 실제 전송 응답에서 공급자별 receipt를 생성한다.
Host가 계정과 범위를 확정한 후, 승인한 계획을 실행하며 guest에
임의 네트워크·자격증명 접근권은 제공하지 않는다.

결과는 confirmed(원격 ID), accepted(접수/확인 중), rejected, unknown으로
구분한다. unknown 자동 재전송 금지, 재시작 시 dispatching도 unknown
처리, 연결/권한/플러그인/Binding 변경 시 기존 승인 무효가 원칙이다.
실제 connector에는 원격 조회로 결과를 확인하는 전략이 추가되어야 한다.

## 검증 결과 (2026-12-31)

- 실제 WASM Worker IPC 및 격리 SQLite 기반 모의 HTTP 33/33 통과.
- 외부 입력 중복·충돌, Task 후보 복수, 계약 위반, 권한 기본값/회수,
  승인 누락·취소·변경, 경로 탈출, 공급자 응답 차이, 재시작·타임아웃 검증.
- Jira WASM 90,050바이트 / Slack WASM 79,781바이트.
- 기존 v1 Filesystem / static-note WASM 빌드 및 2/2 실제 Worker smoke test 통과.

현재 SDK 및 참조 실행기 검증까지 완료했다. 앱의 실제 Event Bus,
Task DB, 인증 및 Secret Store, Agent와 승인 UI 연결과 실제 서비스
테스트는 다음 단계다. 기존 데스크톱 설치기에서 v2 패키지는 아직
지원하지 않으며, UI 변경 없이 SDK 계약을 검증하는 작업이므로
패키지 전체 E2E 대신 실제 WASM worker 기반 시험을 수행했다.
