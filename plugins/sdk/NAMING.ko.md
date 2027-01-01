# Plugin SDK 네이밍 규칙

신규 v1 입력 수집기와 v2 Integration에 공통 적용한다. 식별자는 영속
API의 일부라 기존 이름을 임의로 변경하지 않는다. v2는 현재 동작 검증용
프로토타입이며, 아래의 향후 기능 규칙은 구현 완료를 뜻하지 않는다.

| 항목 | 규칙 | 예시 |
| --- | --- | --- |
| Plugin ID (`id`) | 소문자 snake_case, 안정적인 값; 외부 배포 시 publisher 접두어 | `acme_jira`, `acme_slack` |
| Action ID (`actions[].id`) | 소문자 snake_case, 동사_목적어; Plugin 내부 유일 | `add_comment`, `reply_thread`, `transition_issue` |
| 전체 Action 참조 | `<plugin_id>.<action_id>`; Connection 별도 선택 | `acme_jira.add_comment` |
| Host 이벤트 | `domain.object.past_tense`, 각 구간 snake_case | `task.work_log.created`, `chat.action.requested` |
| Capability | `resource.verb`, Host 공통 기능은 공급자 독립적 | `fs.read`, 향후 `agent.invoke` |
| v1 설정 key | 소문자 snake_case | `scan_interval` |
| JSON 필드 | lower camelCase, 식별자는 `Id`, 버전은 `Version`, 참조는 `Ref` | `eventKey`, `targetLabel`, `remoteId` |
| JSON enum/discriminator | 소문자 snake_case | `not_sent`, `dispatching`, `unknown` |
| Rust 타입/variant | PascalCase | `Transport`, `Receipt::Confirmed` |
| Rust 함수/필드 | snake_case | `on_request`, `remote_id` |
| 디렉토리/Cargo 패키지 | kebab-case | `jira-integration-example` |
| 선언 파일 | 기존 프로젝트 관례 유지 | `agent.yaml`, `AGENT.md`, `manifest.json` |
| JSON Schema 파일 | 명확한 kebab-case 이름 + `.schema.json` | `protocol.schema.json` |

현재 Manifest 검사 규칙은 `[a-z0-9_-]{1,64}`를 허용한다. 새 ID는
snake_case를 사용하되 `static-note-example`, `jira_example`, `transition`
같은 기존 식별자는 호환성을 위해 그대로 둔다. 표시 이름·번역은 별도다.

## 의미 분리

- `pluginId`: 패키지 식별자. `connectionId`: 설정된 개별 연결/계정.
  `actionId`: Plugin 내 기능. ID에 계정명이나 비밀을 넣지 않는다.
- `eventKey`: 원격 이벤트/변경의 안정적 식별자. `targetKey`: 원격
  객체/스레드의 안정적 식별자. `targetLabel`: 변경 가능한 표시 이름.
  `target`: Plugin 소유 데이터. Host는 Jira `issueId`, Slack `threadTs`
  등의 의미를 해석하지 않는다. 외부 식별자는 Task ID가 아니다.
- `state`: Wire receipt의 구분자. `status`: 영속 실행 상태 또는 HTTP
  상태. 정의된 enum 의미를 지킨다.
- `version`: 정수형 계약/ABI 버전. `release`: Plugin 릴리즈 SemVer.
  digest는 콘텐츠 식별값이며, 버전이나 배포자 서명이 아니다.
  호환되지 않는 변경은 새 협상 버전 또는 명시적 마이그레이션이 필요하다.
- Host 메서드명은 동사(`normalize`, `prepare`, `interpret`), 이벤트는
  발생한 사실을 뜻한다. 공급자명이나 전용 분기를 Host 공통 명세에 넣지 않는다.

## AI 확장 규칙 (설계 예정, 미구현)

기존 AgentController 및 `agent.yaml` / `AGENT.md` 구조를 재사용한다.
Plugin 내부 `agent_id`는 snake_case(예: `summarize_issue`), 전체 참조는
`<plugin_id>.<agent_id>`로 한다. Agent와 외부 Action, 실행 ID
(`agentRunId`)를 구별하고 Workflow의 `depends_on` 관례를 유지한다.
Plugin이 Agent·Workflow·명령·입출력 계약을 소유하며 Host는 모델 선택,
실행 및 진행 상태를 관리한다. Plugin의 실행도 내장 Agent와 동일한 AI
실행 로그, 오른쪽 패널, FAB에 표시해야 한다. Plugin, 연결, Action,
Agent/실행 ID를 기록하되 비밀과 불필요한 개인정보는 기록하지 않는다.
공급자별 Agent를 Host에 정의하지 않는다.

## 검증

구현 전 이름을 결정하고 해당 Manifest/Wire 스키마, 식별자 유일성,
안정성, 새 패키지의 conformance 검증을 완료한다. 단순히 네이밍 규칙을
맞추기 위해 기존 ID를 바꾸지 않는다. 문서·예제·향후 scaffold도 동일한
규칙을 사용한다. 기계용 ID와 사용자용 표시 이름은 분리한다.
