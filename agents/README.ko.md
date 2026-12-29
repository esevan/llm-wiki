# 선언형 Agent

논리 작업은 독립적인 계약을 가지며 라우팅 프로필은 그 계약을 구현하는 Agent를
선택합니다. 원자 Agent와 Workflow Agent 모두 동일한 내장 카탈로그를 사용합니다.

- 루트의 `operation-contracts.yaml`: 작업별로 버전이 있는 입력/출력 형식,
  필수 필드, 고정 프롬프트 템플릿을 정의합니다. Controller는 고정 템플릿에 원자
  Agent의 전략을 삽입하며 사용자 컨텍스트는 데이터로 전달합니다. strict JSON Schema,
  의미/출처 검증은 기존 native 구현이 담당합니다. Workflow 계약은 해당 native
  실행자의 입력 및 결과 형식을 명시하고 native 실행자가 실제 데이터 타입, 근거,
  승인 및 영속화를 검증합니다.
- `agents/<id>/agent.yaml`: `type: atomic` 또는 `type: workflow`, 구현 ID·버전,
  작업 계약 ID·버전을 연결합니다. 원자 Agent는 모델 선택 역할 및 공유 정책도 정의합니다.
- 원자 Agent의 `AGENT.md`: [Claude Code subagent Markdown 형식](https://code.claude.com/docs/en/sub-agents)입니다.
  YAML frontmatter의 하이픈으로 구분된 `name`, `description` 뒤에 전략 프롬프트가
  있습니다. Claude Agent 디렉터리에 파일을 복사하여 전략을 재사용할 수 있습니다.
  LLM Wiki는 frontmatter를 모델에 보내지 않습니다. 별도 YAML, 작업 템플릿,
  앱 도구, native 스키마 및 상태 처리는 LLM Wiki 전용이며 Claude Code가 이를
  실행하거나 검증을 상속하는 것은 아닙니다.
  공유 distillation 정책을 사용하는 두 Agent의 Markdown 본문은 정책과 동일해야 합니다.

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
policies: [first_person]
user_profile: true
```

```markdown
---
name: capture-distillation
description: Distill a capture into grounded work.
---
Extract the user's explicit intent and retain the original evidence.
```

이는 형식 설명을 위한 짧은 예시이며 전체 내장 프롬프트는 아닙니다.
작업의 입력/출력 요구사항과 고정 템플릿은 Agent 전략과 독립적입니다.
Controller는 이를 합성하고 구조화 작업의 실제 strict JSON Schema를 전달합니다.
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
