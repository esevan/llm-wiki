# 네이티브 애플리케이션 아키텍처

[English](architecture.md) | **한국어**

LLM Wiki는 React와 Tauri로 구성한 네이티브 전용 애플리케이션입니다. React는 하나의 typed
`ApplicationClient`에 의존하며 Tauri adapter는 프레젠테이션 호환 작업을 제한된 도메인 command로
변환합니다. Rust가 애플리케이션 동작, SQLite Workflow persistence, home 디렉터리 설정, Vault 파일
접근, background job, provider 연동, localization, offline semantic retrieval을 소유합니다.

```text
React 기능 -> ApplicationClient -> Tauri 도메인 command -> Rust 애플리케이션 모듈
                                                    -> SQLite / ~/.llm-workbench 설정
                                                    -> Markdown Vault
                                                    -> 번들 ONNX 임베딩
                                                    -> 설정한 AI provider
```

FastAPI server, 내부 TCP listener, Python 백엔드 프로세스, 필수 백엔드 sidecar, HTTP application adapter, web 전달 모드는
없습니다. Content-security policy의 `http://ipc.localhost`는 Tauri의 가상 WebView IPC origin이며
수신 대기 소켓이 아닙니다. AI 호출은 설정한 제공업체로 나가고, 채팅 연결은 로컬 stdio MCP를 사용합니다. Vault의 외부 웹 링크는 시스템 기본 브라우저로 엽니다. 활성화한 [입력 플러그인](features/input-plugins.ko.md)은 앱 전용 stdio Worker에서 WASM 모듈로 실행됩니다. Manifest는 설정 위젯과 제한된 소스 권한을 선언하고, Core는 Screening 및 Capture 수집 영수증을 관리합니다.

## Frontend 경계

| 경계 | 위치 | 책임 |
| --- | --- | --- |
| App shell | `frontend/src/app/` | 창 탐색과 최상위 조립 |
| 기능 | `frontend/src/features/` | 도메인 화면과 사용자 상호작용 |
| 공용 UI | `frontend/src/components/` | 실제로 재사용하는 primitive |
| Application client | `frontend/src/services/` | Typed Tauri 애플리케이션 경계 |
| Theme | `frontend/src/theme/` | Semantic token, 전역 규칙, component style |
| 정적 controller | `frontend/public/runtime/` | 경계가 분명한 호환 controller 11개 |
| Localization | `frontend/public/i18n/` | 번들된 영어·한국어 resource |
| Build output | `dist/` | Tauri가 소비하는 재현 가능한 무시 대상 산출물 |

호환 컨트롤러에는 직접 HTTP나 IPC 호출이 없습니다. 중앙 애플리케이션 클라이언트를 사용합니다. 네이티브 설정 및 세션 같은 전용 기능은 해당 서비스 모듈에서 Tauri 명령을 호출합니다.

## 네이티브 경계

| 경계 | 위치 | 책임 |
| --- | --- | --- |
| Tauri 진입점 | `src-tauri/src/lib.rs` | 도메인 allowlist 검증과 command 위임 |
| Workflow | `src-tauri/src/native/workflow.rs` | Capture, Task, 선택적인 Problem 맥락, 완료, Knowledge, 근거, Compass |
| Job | `src-tauri/src/native/jobs.rs` | 지속 lifecycle, retry, timeout, cancellation |
| 메모·보고서 | `native/notepad.rs`, `native/reports.rs` | Vault 메모 저장 및 독립 보고서 생성·편집 |
| 결과 handler | `src-tauri/src/native/job_results.rs` | 작업별 결과 검증과 저장 |
| Completion/Lineage | `completion.rs`, `lineage.rs` | 완료 기록과 감사 가능한 lineage |
| Vault | `vault.rs`, `patches.rs`, `projection.rs` | 안전한 Markdown index, 검색, atomic write |
| Semantic engine | `semantic.rs` | 번들 다국어 ONNX 추론 |
| 설정 | `settings.rs`, `localization.rs` | Atomic home 설정, locale/provider routing, 기존 설정 이전 |
| Database | `database.rs`, `migrations.rs`, `schema.sql` | Connection, 순차 schema version, 기존 schema 정규화 |
| Provider | `src-tauri/src/provider.rs` | 유일한 외부 AI protocol adapter |

Tauri command는 도메인 선택, 작업 경계 검증, `NativeApplication` 호출, 결과 변환만 담당합니다.
Persistent write는 transaction 또는 임시 파일 교체를 사용하고 source hash가 오래된 게시를 차단하며,
Windows overwrite는 `ReplaceFileW`를 사용합니다.

## 시작과 리소스

새 설치에서는 Rust가 중앙 메인 창 위에 현재 모니터 크기의 투명·무테·always-on-top Tauri 창을
만듭니다. 전용 React 화면은 흰색 소개 화면을 렌더링하고, 완료를 Tauri 명령에
위임합니다. Command는 최초 1회 상태를 기록하고 overlay를 닫은 뒤 네이티브 폴더 선택기를 엽니다.
Rust가 선택 경로를 검증해 `~/.llm-workbench/settings.json`에 저장한 뒤 해당 Vault로 앱을
재시작합니다. 기존 version 0 DB는 locale/provider 값을 가져오기 전에 순서가 고정된 SQLite
migration을 transaction 안에서 실행합니다. 더 새로운 앱이 만든 DB는 자동 downgrade하지 않고
열기를 거부합니다. 기존 DB는 선택 화면 없이 이전 Documents Vault를 승계하고 설정 값을 한 번
가져옵니다. 소개 상태가 없는 설정은 기존 설치로 판단하므로 animation을 새로 표시하지 않습니다.
창은 Vault indexing보다 먼저 표시되지만 설정 미완료 중에는 색인을
시작하지 않습니다. Blocking worker가 초기 scan을 실행하고 semantic 작업이 필요할 때만 checksum 고정
다국어 MiniLM model을 로드합니다. Release 앱은 runtime에 model이나 font를 내려받지 않습니다. Build
준비 단계가 model 파일 5개와 Nunito, DM Mono, Noto Sans KR WOFF2 subset 148개를 검증합니다.

애플리케이션 설정은 `native/settings.rs`의 프로세스 공통 `SettingsStore` Singleton이 관리합니다. 모든 설정 사용처는 캐시된 스냅샷을 읽고 저장도 같은 객체를 통합니다. 디스크 파일의 원자적 교체가 성공한 뒤에만 새 스냅샷을 공유하며, 설정 경로가 다른 개발·테스트 home은 격리합니다. 공통 provider-client 생성 함수가 응답 스트리밍을 포함한 모든 외부 AI 제공자 HTTP 요청에 공유 Timeout을 적용합니다. 저장, 기본값, 갱신 동작은 [애플리케이션 설정](features/application-settings.ko.md)을 참고하세요.

## 검증 경계

- Vitest가 React 조립과 Tauri application adapter를 보호합니다.
- `verify_runtime.mjs`가 호환 controller 11개를 parse하고 HTTP fallback을 거부합니다.
- Rust 단위·command test가 실제 SQLite, filesystem, workflow, cancellation, ONNX 동작을 검증합니다.
- 패키징 desktop E2E는 React → Tauri → Rust → SQLite/Vault와 전체 재실행을 검증합니다.
- 패키징 최초 설치 검증은 무테 소개 창, 네이티브 선택기 인계, 선택 취소 복구, 프로세스
  재실행 뒤 비재생을 검증합니다.
- macOS는 `.app`을 만들며 Windows agent는 [Windows 패키징 안내](windows-packaging.ko.md)에 따라 MSI와
  NSIS installer를 만듭니다.

폐기된 FastAPI 구현과 characterization test는 Git commit `caef236`에서 확인할 수 있습니다.
[폐기 기록](migrations/python-browser-retirement.md)을 참고하세요.
