# 선언형 Agent

논리 작업은 독립적인 계약을 가지며 라우팅 프로필은 그 계약을 구현하는 Agent를
선택합니다. 원자 Agent와 Workflow Agent 모두 동일한 내장 카탈로그를 사용합니다.

- 루트의 `operation-contracts.yaml`: JSON Schema 2020-12 / OpenAPI 3.1
  Schema Object로 버전이 있는 논리 작업 50개의 입출력을 정의합니다. 타입,
  nullable union, 필수 속성, enum, 배열과 참조를 명시합니다. Controller는
  이 스키마를 provider 요청과 로컬 응답 검증에 사용합니다. Native 컨텍스트는
  실제로 텍스트 또는 JSON일 수 있어 알려진 필드는 값이 있을 때 검사하며, 구체적인
  출처와 업무상 필수 조건은 native가 검증합니다. Native Workflow 스키마는
  입출력의 경계를 의미하며 임의의 상태 변경 권한은 부여하지 않습니다.
- `agents/<id>/agent.yaml`: 구현 ID/버전, 작업 계약, 모델 선택 역할,
  선택적인 로컬 사용자 정보 사용 여부를 정의합니다.
- 원자 Agent의 `AGENT.md`: [Claude Code subagent Markdown 형식](https://code.claude.com/docs/en/sub-agents)입니다.
  YAML frontmatter의 하이픈으로 구분된 `name`, `description` 뒤에 전략 프롬프트가
  있습니다. Claude Agent 디렉터리에 파일을 복사하여 전략을 재사용할 수 있습니다.
  LLM Wiki는 frontmatter를 모델에 보내지 않습니다. 별도 YAML, 작업 스키마,
  앱 도구, native 스키마 및 상태 처리는 LLM Wiki 전용이며 Claude Code가 이를
  실행하거나 검증을 상속하는 것은 아닙니다.
  톤, 판단 기준, 1인칭 서술, 정보·근거 활용, 사용자 정보 해석은 각 AGENT.md에
  있는 전략입니다. 별도의 정책 디렉터리가 없으며 공통 데이터 신뢰 경계와
  전송 인코딩은 Controller의 역할입니다.

빌드 시 파일을 검색하고 내장하므로 설치 앱은 소스 저장소가 없어도 동작합니다.
임의의 외부 Agent를 런타임에 설치하거나 Claude Code를 추론 엔진으로 연결하는 기능은 아닙니다.

## 원자 Agent 예시

```yaml
id: capture_distillation
type: atomic
version: 1
contract: capture_distillation
contract_version: 1
model_task: capture_distillation
user_profile: true
```

```markdown
---
name: capture-distillation
description: Distill a capture into grounded work.
---
Extract the user's explicit intent and retain the original evidence.
Write newly generated prose from the user's first-person perspective;
never attribute third-party or tool actions to the user.
```

이는 형식 설명을 위한 짧은 예시이며 전체 내장 프롬프트는 아닙니다.
작업 계약에는 입출력 형태만 정의합니다. 예시:

```yaml
output:
  format: json_object
  schema_name: json_object
  schema:
    type: object
    properties:
      claimIds:
        type: array
        items: {type: string}
    required: [claimIds]
    additionalProperties: false
```

Controller가 공통 명령을 제공하고 strict 응답 스키마를 변환합니다. 참조 ID,
semantic 대상 revision, 기록된 event ID는 요청별로 제한합니다. JSON-object
호환 전송은 동일 스키마를 프롬프트에 포함하고 응답도 로컬 검증합니다.
보고서 작성 단계는 잘못된 한 섹션 때문에 다른 유효 섹션까지 버리지 않도록
native 부분 격리 경로를 유지합니다. 기존 구조화 응답의 생략 필드 복원은
native 복원 규칙을 따르며 `native_required`는 복원 후 최소 필요 필드입니다.
Knowledge, distillation, 보고서 출력 DTO는 Rust 타입과 스키마 일치 테스트로 검증합니다.
Agent의 구현 버전과 작업 계약 버전을 구분하며 기존 typed prompt의 실제 ID·버전은
기존 영속화 출처와 연결됩니다. 새 native 스키마나 상태 변경은 native 구현
및 검토가 필요합니다.

## Workflow Agent 예시

```yaml
id: reference_aware_preview_workflow
type: workflow
contract: reference_aware_preview
contract_version: 1
version: 1
steps:
  - id: plan
    agent: work_preview_planner
  - id: retrieve
    native: retrieve_exact_references
    depends_on: [plan]
  - id: finalize
    agent: work_preview_finalizer
    depends_on: [retrieve]
```

`depends_on`은 나중에 선언한 단계도 참조할 수 있습니다. 누락·중복 의존성,
자기 참조, 순환을 검증하고 안정적인 위상 정렬을 수행합니다. 동시에 실행 가능한
단계는 선언 순서로 정렬한 뒤 기존 데이터 처리·트랜잭션을 유지하기 위해 순차 실행합니다.
조건을 만족하지 않아 건너뛴 단계의 후속 작업도 native 사전 조건을 검사합니다.
임의 코드나 권한, 알 수 없는 native 처리기 및 조건, 비호환 Agent를 허용하지 않습니다.

현재 지원하는 native 실행자는 참조 기반 다듬기/조사, 다듬기 대화,
Knowledge 작성, 보고서 Task 작성·검증, 보고서 생성입니다.
임의의 중첩/병렬 그래프 실행은 지원하지 않습니다.
영속화 및 출처 규칙은 [Workflow Foundation](../docs/features/workflow-foundation.ko.md)을 참조하세요.

### 제한된 Tool Loop

Tool을 쓰는 Agent는 `agent.yaml`에 사용할 Tool 목록을 선언합니다.
Tool 입력 계약은 [wiki-tool-contracts.yaml](../wiki-tool-contracts.yaml)에 있습니다.
Controller가 인자를 검사하고 native Tool을 실행해 결과를 다시 Agent에
전달하며, 최종 출력 계약을 검사합니다. 순환 없는 DAG와 별도로 Workflow의
반복 한도를 선언합니다.

```yaml
loop:
  until: final_answer
  max_rounds: 6
  max_tool_calls: 8
transport:
  reasoning_effort: low
```

최종 JSON 파싱 또는 도메인 증거 검증 실패 시 선언된 라운드 한도 내에서 한 번만 복구 요청합니다. 모든 스키마와 인용 검사는 유지합니다.

최대 횟수이며 실제로 항상 반복하는 횟수는 아닙니다. 진행 상태는 실행된
Tool 이벤트만 표시하며 내부 추론 내용은 표시하지 않습니다.
기본 Wiki는 `wiki_chat_low_effort_workflow`를 사용합니다. 프로파일에서
`wiki_chat: wiki_chat_workflow`로 변경하면 제공업체 기본 추론량을 사용합니다.
모델 추론량과 Workflow 반복 한도는 별도 제어입니다. 각 Task의 지원 Tool 목록은 [operation-contracts.yaml](../operation-contracts.yaml)의 `supported_tools`에 Tool 이름과 검색 범위로 선언합니다. `agent.yaml`은 그중 필요한 Tool만 선택할 수 있으며, 필드가 없는 계약은 Tool을 지원하지 않습니다. Native는 실제 실행만 담당하고 Controller가 선택 범위와 지원 여부를 검증합니다.

Controller는 실제 요청 전에 선언된 Wiki Tool 목록을 선택한 검색 범위와 교차시킵니다. Wiki는 `search_wiki`/`read_image`, Task는 `search_tasks`, 공통으로 `list_activity`/`read_document`를 제공합니다. Native 조회도 선택 범위만 허용합니다.

Wiki Tool은 읽기 전용입니다. `list_activity`는 날짜 범위의 태스크·작업로그 및 최근 수정 Vault 파일을 조회하고, `search_wiki`는 의미 검색에 사용합니다.
새 문서 쓰기는 사용자 승인 후 native가 수행합니다.

`input_screening`은 도구를 사용하지 않는 원자 Agent이며 엄격한 판정 계약을 준수합니다.
Capture 생성 전 필수로 검사하며 실패 시 자동 수집하지 않습니다.
[입력 플러그인](../docs/features/input-plugins.ko.md)을 참고하세요.

## 라우팅 프로필

[agents.conf](../agents.conf) 버전 4에서는 프로필마다 별도 파일을 import합니다.
각 프로필은 사용자 관점의 AI 기능 15개를 선택하며 상속받는 프로필은 달라지는 기능만
재정의할 수 있습니다. 기본 프로필은 Workflow Agent 또는 원자 Agent를 연결합니다.
내부 논리 작업 계약 55개는 구현 인터페이스이며 프로필 설정 키는 아닙니다.
공개 기능 밖의 native 보조 경로는 기존 내장 구현을 사용합니다.

```yaml
# agents.conf
version: 4
profiles:
  default:
    import: profiles/default.conf
  fast:
    import: profiles/fast.conf
  lean_report:
    import: profiles/lean_report.conf
```

```yaml
# profiles/fast.conf
extends: default
agents:
  task_refinement_preview: reference_aware_preview_fast_workflow
```

내장 프로필 파일은 앱 바이너리에 포함됩니다. 설정 파일 옆의 선택적 agents.conf로
같은 문법의 추가 프로필을 등록하거나 기존 프로필을 덮어쓸 수 있습니다.
로컬 import는 해당 설정 디렉터리 기준 상대 경로이며, 각 파일은 프로필만 정의합니다
(다른 레지스트리를 import하지 않음). 정규화된 상대 .conf 경로만 허용하며
상위 경로나 심볼릭 링크를 통한 디렉터리 탈출은 거부합니다.
누락된 파일, 중복 import·YAML 키, 알 수 없는 필드·상속 프로필, 순환 상속은 오류입니다.

AI 설정의 **.conf 가져오기**로 최상위 레지스트리가 아닌 개별 프로필 파일을
선택할 수 있습니다. 지정하지 않은 기능은 자동으로 기본 프로필을 상속하며
필요하면 `extends`로 기존 프로필을 명시할 수 있습니다. 전체 상속 결과를 검사한 뒤
별도 관리 복사본과 import 레지스트리를 저장합니다. 기존 수동 agents.conf나 중복
프로필 이름을 덮어쓰지 않습니다. 가져온 프로필을 저장해야 적용됩니다.

단순 기능은 단일 단계 Workflow를 동일한 입력/출력 계약의 원자 Agent로 교체할
수 있습니다. 이 Wrapper는 native 처리의 모델 연결을 결정하며 기존 작업 스케줄링,
조건 분기, 트랜잭션 보호를 대체하지 않습니다. 복합 기능은 native가 지원하는
Workflow를 선택합니다. 보고서 Workflow는 `subworkflows`로 Task 보고서 Workflow를
선택합니다. 선택적 모델 단계는 `operation: report_polish`, `agent: null`로
비활성화할 수 있고 타입에 맞는 중립 출력으로 대체됩니다. 검증 단계가 비활성화된
경우 모델 주장을 승인하는 대신 제외하며 native 증거 검증과 저장 보호는 유지됩니다.

설정 파일 옆의 선택적 agents.conf가 내장 프로필을 덮어씁니다. AI 설정에서
프로필을 다시 불러온 후 선택·저장합니다. 기존 인라인 버전 1, 2, 3도 파일 변경 없이
메모리에서 변환합니다. 기존의 유효한 동일 ID 매핑은 제거하고 지원하는 다듬기
변형 선택은 유지합니다. 알 수 없거나 비호환인 기능·Agent는 설정 오류가 됩니다.

Fast는 기존 이름과 설정 키를 유지하며 과거 벤치마크 `0325c2628c62`에서 측정한
6개 경로를 사용합니다. 빠른 초안, 통합 다듬기 대화, 참조 별칭, 압축 Knowledge 작성,
출처 기반 압축 보고서(태스크별 대체 경로 포함), 제한 시간 내 Knowledge 수정입니다.
나머지 9개 기능은 Default를 상속합니다. Default의 독립 보고서 검증은 유지됩니다.
과거 측정 결과는 이번 릴리스의 재측정 결과가 아닙니다. 검색이 필요 없는 초안은 모델 1회 호출로 생성할 수 있지만
명시적 참조 및 필요 검색은 기존 검색·최종화 경로를 따릅니다. 잘못된 실험 결과는
기존 경로로 돌아가며 canonical Task에 적용하지 않습니다. 실제 실행된 prompt ID·버전은
기존 방식대로 저장합니다.

동일한 계약만으로 임의 Agent 교체를 보장하지 않습니다. 기존 원자 작업은 출처 및
의미 검증을 위해 구체적인 PromptId를 유지하고 복합 작업은 명시적으로 지원하는
Workflow 변형만 선택합니다. 임의 native 그래프 교체나 등록되지 않은 코드 실행은
지원하지 않습니다.
