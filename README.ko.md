# LLM Wiki

[English](README.md) | **한국어**

LLM Wiki는 로컬 중심 데스크톱 작업 공간입니다. 생각을 기록하고 태스크로 다듬고, 작업 맥락을 이어가다가 준비된 결과를 휴대 가능한 Markdown으로 발행합니다.

![분홍색 로고 점과 캡처 저장 버튼, 짙은 배경에 노란 제목이 표시된 진행 중 태스크가 있는 워크벤치](docs/features/images/accent-workbench.ko.jpg)

[현재 인터페이스와 화면 캡처](docs/features/visual-guide.ko.md) · [전체 기능 안내](docs/features/README.ko.md) · [제품 원칙](docs/product-spirit.ko.md)

## 화면별 기능

| 사이드바 | 할 수 있는 일 |
| --- | --- |
| **워크벤치** | 생각을 기록하거나 태스크를 등록합니다. 태스크를 열어 다듬기, 작업 기록, 세션 관리, 완료 검토를 진행합니다. |
| **나침반** | 목표를 설정하고 완료된 태스크 전체를 봅니다. |
| **Vault 검색** | 키워드나 의미로 검색하고, 폴더나 MOC에서 Markdown을 읽습니다. 외부 웹 링크는 시스템 기본 브라우저에서 열립니다. |
| **메모장** | Enter로 메모를 저장하고 커서 위치에 스크린샷을 붙여넣습니다. 최근 메모를 날짜순으로 찾고 수정합니다. |
| **보고서** | 태스크를 고르고 기간과 톤을 지정한 뒤 초안을 검토합니다. |
| **AI 설정** | Vault, AI 제공업체와 모델, 권한 범위를 지정한 채팅 연결을 관리합니다. |

한국어와 영어를 지원합니다. 창이 좁아지면 동일한 탐색 메뉴를 아이콘으로 표시합니다.

## 데스크톱 앱 실행

Node.js 22, 안정 버전 Rust, [Tauri 사전 조건](https://v2.tauri.app/start/prerequisites/)이 필요합니다. 개발 환경에서 실행하려면:

```sh
npm ci
npm run build:desktop
npm run tauri -- dev
```

최초 실행에서는 흰색 소개 화면을 마치거나 건너뛴 뒤 Markdown Vault 폴더를 선택합니다. 개발 실행에서 기존 폴더를 지정하려면 `LLM_WIKI_VAULT`를 설정합니다. **AI 설정**에서 OpenAI 호환 엔드포인트와 모델을 지정하세요. Vault 검색과 수동 작업은 로컬에서 할 수 있고, AI 기능을 쓸 때는 필요한 자료를 설정한 제공업체로 보냅니다.

- [최초 실행 Vault 설정](docs/features/first-run-vault-setup.ko.md)
- [애플리케이션 설정과 API 키 저장](docs/features/application-settings.ko.md)
- [Codex 및 ChatGPT 데스크톱에서 작업 추적](docs/features/mcp-workbench-bridge.ko.md)

## 빌드와 기여

```sh
npm run tauri:build
```

React/Tauri 네이티브 빌드에는 글꼴과 체크섬으로 검증한 ONNX 임베딩 모델이 포함됩니다. 설치 앱은 시작할 때 해당 자산을 다운로드하지 않으며 Python 보조 프로세스나 브라우저 서버를 실행하지 않습니다.

- [macOS 패키징과 서명](docs/macos-packaging.ko.md) · [Windows 패키징](docs/windows-packaging.ko.md)
- [아키텍처](docs/architecture.ko.md) · [SQLite 마이그레이션](docs/database-migrations.ko.md)
- [기여 안내](CONTRIBUTING.ko.md) · [태스크용 worktree](docs/worktree-workflow.ko.md) · [필요한 데스크톱 E2E만 실행하기](docs/testing/desktop-e2e-runbook.ko.md)
