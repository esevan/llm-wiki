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

## 라우팅 프로필

[agents.conf](../agents.conf) 버전 3에서는 사용자 관점의 AI 기능 13개만 설정합니다.
기본 프로필은 모든 기능에 Workflow Agent를 연결합니다. 내부 논리 작업 계약 50개는
구현 인터페이스로 남지만 프로필 설정 키는 아닙니다. 공개 기능 밖의 native 보조
경로는 기존 내장 구현을 사용합니다.

```yaml
version: 3
profiles:
  custom:
    extends: default
    agents:
      capture_intake: capture_distillation
      task_refinement_preview: reference_aware_preview_fast_workflow
  lean_report:
    extends: default
    agents:
      report_generation: report_generation_lean_workflow
```

단순 기능은 단일 단계 Workflow를 동일한 입력/출력 계약의 원자 Agent로 교체할
수 있습니다. 이 Wrapper는 native 처리의 모델 연결을 결정하며 기존 작업 스케줄링,
조건 분기, 트랜잭션 보호를 대체하지 않습니다. 복합 기능은 native가 지원하는
Workflow를 선택합니다. 보고서 Workflow는 `subworkflows`로 Task 보고서 Workflow를
선택합니다. 선택적 모델 단계는 `operation: report_polish`, `agent: null`로
비활성화할 수 있고 타입에 맞는 중립 출력으로 대체됩니다. 검증 단계가 비활성화된
경우 모델 주장을 승인하는 대신 제외하며 native 증거 검증과 저장 보호는 유지됩니다.

설정 파일 옆의 선택적 agents.conf가 내장 프로필을 덮어씁니다. AI 설정에서
프로필을 다시 불러온 후 선택·저장합니다. 버전 1 및 2는 파일 변경 없이
메모리에서 변환합니다. 기존의 유효한 동일 ID 매핑은 제거하고 지원하는 다듬기
변형 선택은 유지합니다. 알 수 없거나 비호환인 기능·Agent는 설정 오류가 됩니다.

Fast는 실험 기능입니다. 검색이 필요 없는 초안은 모델 1회 호출로 생성할 수 있지만
명시적 참조 및 필요 검색은 기존 검색·최종화 경로를 따릅니다. 잘못된 실험 결과는
기존 경로로 돌아가며 canonical Task에 적용하지 않습니다. 실제 실행된 prompt ID·버전은
기존 방식대로 저장합니다.

동일한 계약만으로 임의 Agent 교체를 보장하지 않습니다. 기존 원자 작업은 출처 및
의미 검증을 위해 구체적인 PromptId를 유지하고 복합 작업은 명시적으로 지원하는
Workflow 변형만 선택합니다. 임의 native 그래프 교체나 등록되지 않은 코드 실행은
지원하지 않습니다.


기본 보고서 Task DAG는 Writer, 출처 스크리닝, 의미 검토 Agent 및 검토 결과 ID를
적용하는 native 단계를 명시합니다. native 단계는 허용된 출처 ID를 검사하고 기존
문장과 제목 필터링을 유지하며 자체적으로 의미 검증하지 않습니다.
기본 및 기존 Lean report 전략, 프롬프트와 모델 호출 순서는 변경되지 않습니다.


## Latency 실험

`latency` 프로필은 기본 프로필에서 Knowledge 초안과 보고서 경로만 바꿉니다.
실험용 보고서에서 작성 Agent가 제공된 기록을 검토하고 native는 출처, 인용,
기간, 범위를 검사합니다. 각 문장의 근거에는 `verificationMode: writer_grounded`를
기록하며 별도 검증 결과라고 표시하지 않습니다. 추가 섹션 Agent는 구조 검사를
통과한 기존 문장만 선택할 수 있으며 새로운 문장을 발명할 수 없습니다.
마지막 표현 정리는 중립 출력으로 대체합니다. 기본 프로필은 별도 검토 및 기존
렌더링과 출처 기록 방식을 유지합니다.

Knowledge는 동일한 불변 출처 스냅샷, 작성 전략, canonical 기사 계약을 사용합니다.
전송 계층에서 중복된 인용 ID를 제거하고 요청 내 인용 ID를 전달한 후 기존의
정확한 출처 검사 전에 원래 sourceRef를 복원합니다. 인용값이 null이면 카탈로그의
원문 인용을 복원하고 문자열이면 해당 원문에 포함된 연속 인용문이어야 합니다.
알 수 없는 ID와 허위 인용은 거부합니다. canonical 완료 스냅샷이 없거나 최신이
아니면 전송 계약이 근거 없는 최종 결과를 허용하지 않습니다. 자동 수정은 후보와
진단 정보를 보존하며 중복 사본만 제거합니다. 적용 전 동일한 기능 평가셋에서
기본 대비 품질, 신뢰성, 응답 시간을 검증해야 합니다.

실험용 grounded 작성 에이전트는 추측과 명시적으로 기록된 미결 조건을 구분한다. 이 프로필에서는 네이티브의 단어 목록이 해당 출처 인용을 제거하지 않는다. 정확한 인용문, 숫자, 태스크 범위, 날짜, 소스 종류 및 저장 검증은 유지한다. Default는 변경하지 않는다. 별도 검증이나 구매 승인을 만들어 내지 않는다.

### 일괄 보고서 실험

`latency_batch`는 `latency`를 상속하며 보고서만 변경합니다. 하나의 작성 에이전트가
목차를 제외한 요청 블록과 변경되지 않은 전체 소스를 받아 작성합니다. 태스크별 주장
ID는 전체에서 유일하며 추가 섹션은 해당 태스크 범위 안에서 이미 생성된 주장 ID만
선택합니다. 네이티브의 정확한 인용, 출처 ID, 숫자 표기, 소스 종류, 날짜, 범위 검증은
유지합니다. 요청 블록 누락, 구조 오류 또는 사용 가능한 근거가 없으면 태스크별 기존
경로를 한 번 실행하고 검토 이력에 표시합니다. 취소는 재시도하지 않습니다. 제목은
작성 에이전트가 원래 제목을 충실히 번역한 제안이며 기존 숫자/문자 검사를 통과해야
합니다. 별도의 독립 의미 검증을 주장하지 않습니다. 과거 주문/결제 여부뿐 아니라
향후 주문·결제 금지와 승인 조건을 명시하도록 합니다. 선택적인 실험 프로필이며 같은
고정 V1/V2 평가셋으로 개선 여부를 비교해야 합니다.

### 압축 인용 보고서 실험

`latency_compact_report`는 `latency_batch`를 상속합니다. 선언형 작성 에이전트는
요청 범위 인용 ID와 압축된 주장 메타데이터를 사용하되 전체 수집 원문과 유의미한
주장 문장을 보존합니다. 인용 ID는 정확한 출처 ID, 태스크, 위치, 인용문에 묶이며
선택적인 인용 변경은 같은 출처에 존재하는 연속 원문이어야 합니다. 컨트롤러는 기존
네이티브 구조, 근거, 숫자, 범위, 날짜 검사 전에 표준 인용/출처와 결정적인 주장 ID를
복원합니다. 추가 섹션은 요청된 태스크 범위의 해당 ID만 선택합니다. 알 수 없는 ID,
다른 출처의 ID, 잘못된 인용 및 불완전한 구조는 선언된 기존 태스크별 작성 에이전트로
한 번 전환합니다. 실제 경로를 표시하며 독립 검증을 주장하지 않습니다. 의미 있는
보고서 내용을 줄이는 방식이 아닌 메타데이터 인코딩 실험입니다.

### 실험용 정확한 개정 패치

`revision_patch`는 Knowledge 개정을 제외한 모든 기능에서 Default를 상속한다. 간단한 검토 요청은 변경되지 않은 원본을 기준으로 정확한 본문/주장 패치를 시도한다. 유일하게 일치하고 겹치지 않는 편집 및 표준 주장 바인딩만 검토 제안으로 허용한다. 부적합한 요청 또는 잘못된 패치는 일반 개정 에이전트로 한 번 대체 실행한다. 네이티브 검증과 사용자의 명시적 적용은 그대로 유지하며 실행 이력은 실제 채택 전략을 기록한다. 실험 프로필이며 지연 시간 보장은 아니다.

### 단일 마감 압축 개정 실험

`revision_patch_compact`는 Knowledge 개정만 변경합니다. 변경되지 않은 전체
source manifest 및 검토 원문을 유지하고 동일한 인용을 중복 제거하며 바뀌는 주장
바인딩에는 요청 범위 별칭을 사용합니다. 기존 개정 검증 전에 원래 출처를 복원합니다.
설정된 요청 제한 시간은 연속된 두 번의 제한이 아니라 하나의 전체 마감입니다.
패치에는 남은 시간의 절반 및 최대 30초가 주어지며 빠르게 거절되거나 잘못된 패치는
남은 전체 시간 안에서 기존 Agent를 한 번 사용할 수 있습니다. 전송 오류와 패치
시간 초과는 명시적으로 실패 처리하며 대기열에 추가 호출을 넣지 않습니다. 사용자의
검토 없이 편집을 적용하지 않습니다.
