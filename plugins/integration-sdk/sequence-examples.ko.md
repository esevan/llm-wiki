# Integration Plugin 시퀀스 예시
SDK conformance fixture에 기반한 목표 제품 플로. 실제 서비스 연결 및 앱 UI는 아직 구현하지 않았다.

## Jira · 티켓과 작업 로그 연동

Issue ID · ADF · 상태 전환은 Jira Plugin 책임

```mermaid
sequenceDiagram
    actor U as 사용자
    participant H as Host
    participant P as Jira Plugin
    participant A as Routing Agent
    participant J as Jira API
    J-->>H: issue event / comment webhook
    H->>P: normalize(raw payload)
    P-->>H: Capture + opaque binding (1001)
    H->>H: Screening · Task 후보 검색
    U->>H: Task 연결 (T1 ↔ OPS-42)
    U->>H: @jira 작업로그를 티켓에 반영
    H->>A: log + action schema + binding
    A-->>H: add_comment + comment
    H->>P: prepare(action, target, input)
    P-->>H: POST /issue/1001/comment + ADF
    H-->>U: 대상·실제 내용·권한 확인
    U->>H: 승인
    H->>J: approved HTTP request
    J-->>H: HTTP 201 + comment ID
    H->>P: interpret(response)
    P-->>H: confirmed + remote ID
    H->>H: Outbox receipt 저장
```

## Slack · 기존 스레드 답장

Channel ID · thread_ts · ok=false는 Slack Plugin 책임

```mermaid
sequenceDiagram
    actor U as 사용자
    participant H as Host
    participant P as Slack Plugin
    participant A as Routing Agent
    participant S as Slack API
    S-->>H: message event + thread_ts
    H->>P: normalize(raw payload)
    P-->>H: Capture + opaque thread binding
    H->>H: Screening · 중복/기존 Task 확인
    U->>H: Task 연결 (T1 ↔ C123:1234.5678)
    U->>H: @slack 이 스레드에 결과 보내줘
    H->>A: log + action schema + binding
    A-->>H: reply_thread + text
    H->>P: prepare(action, target, input)
    P-->>H: POST chat.postMessage + channel/thread_ts
    H-->>U: 대상·실제 내용·권한 확인
    U->>H: 승인
    H->>S: approved HTTP request
    S-->>H: HTTP 200 + ok/ts
    H->>P: interpret(response)
    P-->>H: confirmed / rejected / unknown
    H->>H: Outbox receipt 저장
```
