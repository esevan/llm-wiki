# 현재 인터페이스 안내

[English](visual-guide.md) | **한국어**

주요 탭 캡처에는 포인트 컬러를 반영했습니다. Task 및 Knowledge 상세 화면은 2026-12-16 기준 소스 `3898f3f`의 화이트 UI입니다. 실제 App을 macOS WKWebView에서 합성 데이터로 렌더링했습니다. 설치 앱이나 실제 AI 서비스에서 촬영한 화면은 아닙니다.

[화면 재현 방법](../testing/current-ui-capture.md)

## 1. 아이디어를 Capture하거나 Task로 등록하기

사이드바에서 **워크벤치**, **나침반**, **Wiki**, **메모장**, **보고서**, **AI 설정**을 엽니다.

Workbench 입력은 Capture로 저장하거나 Task로 등록할 수 있습니다. 진행 중·최근 완료·보류 작업은 보드에서 확인합니다. **진행 중인 작업에 Focus**로 현재 작업 공간을 넓힙니다.

![합성 진행 중·완료·보류 Task가 있는 전체 App Workbench](images/accent-workbench.ko.jpg)

*화이트 바탕에 핑크 로고 점과 로즈색 저장 버튼을 뒀습니다. 진행 중인 Task 카드만 짙은 회색 바탕에 노란 제목과 상태를 표시합니다.*

[Task 중심 Workbench](conflict-gated-workflow.ko.md)와
[Capture 자동 정리](capture-auto-distillation.ko.md)를 참고하세요.

## 2. Task 안에서 다듬기

**다듬기** 탭에는 저장된 작업 초안과 대화·근거 영역이 함께 있습니다. Task 정의 값은
프리뷰 위치에서 계속 편집할 수 있으며 중복 정의 영역은 제거됐습니다. 목표, 완료 기준,
범위, 제약, 접근법과 가정을 검토한 뒤 Task에 적용합니다.

![작업 초안과 넓어진 대화 영역이 함께 있는 Task 다듬기 탭](images/white-preview.ko.jpg)

`@`로 저장된 문서나 절을 멘션합니다. 정확한 문서 버전과 출처 역할을 구분해 보존합니다.
메시지 전송, 출처 발견이나 초안 열기만으로 제안을 적용하지 않습니다. 저장된 초안 편집과
명시적인 Task 적용은 별도 동작입니다.

[근거를 반영하는 작업 초안](reference-aware-workbench.ko.md)을 참고하세요.

## 3. 네 개의 Task 탭에서 작업하기

탭은 **작업**, **세션**, **다듬기**, **검토** 순서입니다. 작업에는 체크리스트와 Work Log,
세션에는 저장된 작업 대화와 명시적 Codex 실행이 있습니다. 다듬기에서는 프리뷰·정의 편집·
다듬기 대화를 사용하고 검토에서는 완료와 Knowledge를 검토합니다. 채팅 응답이 Task를
완료하거나 발행하지는 않습니다.

![합성 작업 기록이 저장된 Task 작업 탭](images/white-task.ko.jpg)

*저장된 Work Log는 합성 출처·버전 확인을 설명합니다. 체크만으로 실제 수행이나 검증을
증명하지 않습니다.*

브라우저 파일 선택기 문구는 호스트 시스템 언어를 따르므로 한글 fixture에서도 영어로
표시될 수 있습니다. 제품 문구와 작성된 합성 내용은 문서 언어에 맞췄습니다.

[Task 작업 세션](task-work-sessions.ko.md)과
[Task 계보와 Knowledge](lineage-knowledge-layer.ko.md)를 참고하세요.

## 4. 작업 화면에서 AI와 대화하기

사이드바의 **AI 대화** 또는 Task 상세의 **Wiki AI**로 팝업을 엽니다. 전체 Wiki 대화와 첨부, 초안, 답변 생성 상태를 공유합니다. 다음 할 일을 추천받거나 근거를 첨부해 작업로그를 요청할 수 있습니다. 제안은 사용자가 검토하고 명시적으로 저장해야 실제 기록이 됩니다.

![Task 맥락이 표시된 AI 대화 팝업과 작업로그 제안](images/tour-lunch-popup.ko.png)

[Wiki 대화 및 연결 지식](wiki-chat.ko.md)을 참고하세요.

## 5. 발행 전에 Knowledge 수정하기

Task 완료 후 검토에는 비공개 Knowledge 초안과 별도의 수정 대화가 있습니다. 범위가 명확한
수정을 요청할 수 있으며 아래 이미지의 입력은 아직 전송하지 않은 상태입니다. 비공개 의견은
별도 기록이며 저장만으로 채팅을 전송하지 않습니다.

![비공개 Knowledge 초안과 넓어진 수정 채팅](images/white-knowledge.ko.jpg)

응답으로 받은 제안을 비교한 뒤 적용하면 비공개 버전이 추가됩니다. 발행은 검토 탭에서 별도로 실행합니다.

![변경 문장과 비공개 적용 동작이 표시된 Knowledge 수정 제안](images/white-knowledge-compare.ko.jpg)

![합성 수정 제안을 적용한 새 비공개 Knowledge 버전](images/white-knowledge-applied.ko.jpg)

*적용한 초안도 비공개입니다. 이 캡처는 네이티브 발행·출처 색인이나 실제 모델의 올바른
수정 능력을 검증하지 않습니다.*

[근거에 묶인 Knowledge 초안](knowledge-distillation.ko.md),
[검토 후 지식 아카이빙](knowledge-archive.ko.md),
[완료와 Knowledge](completion-writeback-archive.ko.md)를 참고하세요.

## 6. Wiki AI와 대화하고 근거 확인하기

**Wiki → AI 대화**는 선택한 검색 범위에 따라 연결된 Vault 문서와 Task 활동을 검색합니다. 인용을 클릭하면 원문을 읽고 그래프에서 연결된 문서를 확인합니다. 추가 지식은 검토 후 별도의 연결 문서로 저장할 수 있으며 다른 화면에서 팝업으로 같은 대화를 이어갑니다.

![도시락 준비 지식을 근거로 답변하고 연결 문서 그래프를 표시하는 Wiki AI 대화](images/tour-lunch-chat.ko.png)

두 Wiki 대화 화면은 2026-12-30 현재 React UI를 합성 도시락 예시와 함께 macOS WebKit에서 렌더링했습니다.

## 7. Vault 문서 열기, 메모 수정, 보고서 작성

**Wiki → 폴더**에서 폴더 트리 옆으로 Markdown 원문을 엽니다. **메모장** 왼쪽에는 날짜로 묶은 최근 메모가, 위에는 편집 탭이 있습니다. **보고서**는 창이 넓으면 작성 조건과 최근 보고서를 나란히 표시합니다.

![Vault 폴더 트리와 Markdown 읽기 창](images/accent-search.ko.jpg)

![날짜별 최근 메모와 기존 메모 편집 탭](images/accent-notepad.ko.jpg)

![작성 조건과 최근 보고서 목록](images/accent-reports.ko.jpg)

## 역사적 화면 기록

예전 스크린샷과 [10월 이미지 점검 기록](../testing/documentation-image-audit.md)은 당시 기록입니다. 별도 충돌 검토 구성요소는 현재 Task 탭으로 표시하지 않습니다.
