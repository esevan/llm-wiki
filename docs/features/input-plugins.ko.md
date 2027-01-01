# 입력 플러그인

[English](input-plugins.md) | **한국어**

LLM Wiki 실행 중 **설정 → AI 설정 → 입력 플러그인**에서 외부 업무 맥락을
자동 수집할 수 있습니다. **설정**을 누르면 플러그인별 위젯과 수집 로그가
표시됩니다. 새로 설치한 플러그인은 비활성 상태입니다.

```mermaid
flowchart TD
    P[Manifest + WASM] --> H[플러그인 Worker]
    P --> U[선언형 설정 위젯]
    U --> H
    H <-->|허용된 list / read| B[공통 Capability Broker]
    H --> S[필수 AI Screening]
    S -->|승인| C[Capture 저장]
    S -->|거절 / 검토 / 실패| L[수집 로그]
    C --> A[플러그인 ACK]
    A -->|허용된 보관 요청| B
```

## 파일 시스템

Vault 및 앱 데이터 외부의 전용 수집 폴더를 지정하고 활성화한 후 저장합니다.
WASM 수집기가 범용 폴더·파일 읽기 API를 사용하여 하위 폴더를 순회하고,
지원되는 파일을 선택하여 Capture 입력으로 변환합니다. 수집 원본은 Capture
저장 이후에만 `.llm-wiki-processed`에 안전하게 보관하고 기존 폴더에서
제거합니다. 거절·검토·실패·미지원 파일은 원래 위치에 남습니다.

수집 로그에서 파일별 상태, 오류, Screening 결과, Capture ID를 확인하고
검토 대상의 Screening을 다시 요청할 수 있습니다.
텍스트는 20 KB, PNG·JPEG·GIF·WebP 이미지는 2 MB까지 지원합니다.
10초 주기 및 AI 응답 시간에 따라 처리 시간이 달라집니다.

![파일 시스템 설정](images/input-plugin-settings.ko.png)

![수집 로그](images/input-plugin-log.ko.png)

## 설치 및 개발

Manifest와 WASM 바이너리가 포함된 `.llmplugin` 파일 한 개를 설치합니다.
별도 실행 환경이나 경로 설정은 필요하지 않습니다. Manifest의 설정 위젯과
소스 권한을 확인한 후 활성화합니다. 플러그인은 앱 전용 Worker의 WASM
실행 환경에서 제한된 메모리 및 연산량으로 동작하며, 임의로 OS에 접근할 수
없습니다. [SDK 및 빌드 가이드](../../plugins/README.md)와
[샘플](../../plugins/examples/static-note/)을 참고하세요.

공통 Host가 입력 검증, 도구 없는 Agent Screening, 중복 처리, Capture 저장,
ACK 관리를 담당합니다. 플러그인이 Task를 승인하거나 Knowledge를 발행할
수 없습니다. 수집 데이터는 Screening을 위해 설정한 AI 제공자에게 전달될
수 있으므로 설정 입력란에 인증 정보를 넣지 마세요.
