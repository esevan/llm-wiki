# LLM Wiki

[English](README.md) | **한국어**

LLM Wiki는 로컬 중심 데스크톱 작업 공간입니다. 생각을 기록하고 태스크로 다듬고, 작업 맥락을 이어가다가 준비된 결과를 휴대 가능한 Markdown으로 발행합니다.

![다른 태스크가 채워진 워크벤치와 도시락 요청 이미지가 첨부된 캡처](docs/features/images/tour-lunch-capture.ko.jpg)

[현재 인터페이스와 화면 캡처](docs/features/visual-guide.ko.md) · [전체 기능 안내](docs/features/README.ko.md) · [제품 원칙](docs/product-spirit.ko.md)

## 스크린샷 한 장에서 주간보고까지

**팀 워크숍 도시락 30개 준비**를 예로 듭니다.
화면은 예시 태스크·Vault 문서·AI 결과를 실제 앱 UI에 표시한 것입니다.

1. **캡처.** 워크벤치에 도시락 요청 스크린샷과 짧은 메모를 붙여넣고 Capture로 저장합니다.
2. **자동 정리와 AI 다듬기.** Capture가 읽기 쉽게 정리되면 AI에게 수량, 두 차례 배송 시간, 식단 요청을 완료 기준에 추가해 달라고 합니다. 제안을 검토하고 작업을 시작합니다.

   ![완료 기준, 다듬기 대화와 작업 시작 버튼이 있는 태스크 초안](docs/features/images/tour-lunch-refine.ko.jpg)
3. **작업 기록.** 행사 담당자가 확인한 배송 일정과 스크린샷을 작업 로그에 직접 남깁니다. 세션에서 Codex로 업체 견적 두 건을 비교하면 같은 태스크에 실행 로그가 연결됩니다. 주문은 하지 않습니다.

   ![직접 기록한 배송 확인과 스크린샷이 있는 작업 로그](docs/features/images/tour-lunch-work.ko.jpg)
4. **태스크 완료.** 검토 탭에 확정된 배송 시간을 적고 태스크를 완료합니다.
5. **Knowledge 아카이빙.** 검토 탭에서 완료 태스크를 바탕으로 비공개 Knowledge 초안을 생성합니다. 어떤 결정을 했는지, Codex가 무엇을 확인했는지, 무엇이 아직 확인되지 않았는지 검토하고 다음 행사에 참고할 글을 발행합니다. **Vault 검색 → 폴더**에서 완료 태스크와 연결된 발행 문서를 엽니다.

   ![배송 결정과 견적 비교 기록, 식단 요청에 대한 추가 근거를 묻는 AI 대화가 담긴 Knowledge 검토 화면](docs/features/images/tour-lunch-archive.ko.jpg)

   ![Vault에서 발행한 도시락 주문 체크리스트를 연 화면](docs/features/images/tour-lunch-vault.ko.jpg)
6. **보고서 생성과 수정.** 보고서에서 완료 태스크를 선택해 주간보고 초안을 만듭니다. 섹션을 직접 수정하거나 AI 정리 제안을 확인한 뒤 저장하고, 최근 보고서에서 다시 엽니다. 비공개 초안은 `Reports/Drafts/`에 저장되며 Knowledge 검색에는 포함되지 않습니다.

   ![생성한 초안을 열고 섹션을 수정하는 보고서 화면](docs/features/images/tour-lunch-edit.ko.jpg)

<details>
<summary>자동 정리, Codex 실행 로그, 작업 완료, 보고서 생성 화면 더 보기</summary>

| 단계 | 앱 화면 |
| --- | --- |
| 원본을 보존하면서 Capture가 정리됩니다. | ![워크벤치에 표시된 자동 정리 결과](docs/features/images/tour-lunch-distill.ko.jpg) |
| Codex 실행 결과가 작업 기록에 남습니다. | ![태스크 작업 로그의 Codex 실행 결과](docs/features/images/tour-lunch-codex.ko.jpg) |
| 완료 전에 최종 근거를 적습니다. | ![최종 근거를 입력한 태스크 검토 화면](docs/features/images/tour-lunch-complete.ko.jpg) |
| 완료 태스크를 골라 주간보고 초안을 생성합니다. | ![보고서 작성 조건과 생성한 초안](docs/features/images/tour-lunch-report.ko.jpg) |

</details>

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
