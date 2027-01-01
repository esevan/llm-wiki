# LLM Wiki Plugin SDK — 0.1.0

Developer Preview. Host 코드 변경 없이 WASM Plugin을 작성한다. 저장소 소스에서 제공하며, 공개 패키지나 정식 앱 릴리즈를 뜻하지 않는다.

| 기능 | 계약 | 현재 상태 | 예제 |
| --- | --- | --- | --- |
| Capture로 수집 | Input protocol 1 | 데스크톱 소스에 구현 | [Static note](../examples/static-note/), [Filesystem](../filesystem/) |
| 외부 대상 연결·Write-back | Integration protocol 2 | 실제 Worker 기반 검증용 프로토타입 | [Jira](../integration-sdk/examples/jira/), [Slack](../integration-sdk/examples/slack/) |
| Plugin 자체 AI Agent/Workflow | `agent.invoke` 제안 | 미구현 | [설계 리뷰](../integration-sdk/DESIGN_REVIEW.md) |

SDK 릴리즈와 정수형 Protocol 버전은 별개다. [버전 관리](VERSIONING.md),
[변경 이력](CHANGELOG.md), [네이밍](NAMING.ko.md), [English](README.md).

## 1. 개발 환경

SDK를 포함한 특정 저장소 리비전을 체크아웃하고 루트에서 실행한다.
Integration 테스트에는 Node 22.13+와 저장소 Node 의존성, Rust/Cargo 및
WASM 타깃이 필요하다. 사용자 PC에 Node/Rust를 설치할 필요는 없다.

```sh
rustup target add wasm32-unknown-unknown
node plugins/sdk/check-version.mjs
```

새 개발 환경은 `cargo fetch --locked --manifest-path <guest/Cargo.toml>`로
의존성을 먼저 준비한다. Integration 빌드는 오프라인으로 실행된다.
공유 worktree 의존성을 임의로 다시 설치하지 않는다.

## 2. 입력 Plugin 작성

[Static note 예제](../examples/static-note/)를 기반으로 소스와 Manifest만
복사한다. (`target`, `dist`, 빌드된 WASM은 제외.)

```text
plugins/examples/my-collector/
  manifest.json
  guest/
    Cargo.toml
    Cargo.lock
    src/lib.rs
```

`manifest.json`에서 유일하고 안정적인 ID·표시 이름·release·설정·권한을
선언한다. [입력 Manifest 스키마](../manifest.schema.json)를 참고한다.
Cargo 패키지 이름을 변경하고 `cargo generate-lockfile --manifest-path
<guest/Cargo.toml>`로 lockfile을 갱신한다. 위 디렉토리 구조 기준 의존성은:

```toml
[dependencies]
llm-wiki-plugin-sdk = { path = "../../../sdk/rust", version = "=0.1.0" }
```

`plugin!(dispatch)`에서 `scan`(수집)과 `ack`(Capture 반영 확인)를 구현한다.
안정적인 외부 ID·정규화된 텍스트·receipt를 반환하고 이미 처리된 이벤트는
다시 수집하지 않는다. 파일 읽기는 `list`, `read`, `read_ref` 기능만
사용하며, 영속 Capture 확인 전 원본을 소비하지 않는다.

```sh
node plugins/build.mjs plugins/examples/static-note
node plugins/build.mjs plugins/examples/my-collector
```

결과는 `dist/<cargo-package>.llmplugin`. 입력 Plugin 기능이 포함된
데스크톱 앱 설정 → AI 설정 → Input plugins에서 설치·권한 확인·활성화 후
합성 데이터로 검증한다. 기존 v1 기능과 계약은 [입력 SDK 문서](../README.md).

## 3. Integration Plugin 작성 (Protocol 2 프로토타입)

[Jira·Slack 예제](../integration-sdk/README.ko.md)를 복사하고 고유 ID,
Cargo 패키지명·lockfile을 지정한다. 동일 레이아웃의 의존성 경로는
`../../../../sdk/rust`, 버전은 `=0.1.0`으로 고정한다.

| 메서드 | 입력 | 출력 |
| --- | --- | --- |
| `normalize` | 원격 이벤트 | Capture 후보, 안정적 event/target key, opaque target 또는 ignored |
| `prepare` | 선언된 Action, 대상, 스키마 준수 입력 | capability, HTTP method, 상대 path, JSON body |
| `interpret` | Action과 전송 결과 | confirmed/accepted/rejected/unknown receipt |

예를 들어 [Slack 구현](../integration-sdk/examples/slack/guest/src/lib.rs)은
thread timestamp를 Plugin 내부에서 해석하고 `reply_thread` 요청을 구성한다.
Host는 계정·권한·대상·승인을 검사하여 정확히 승인한 요청만 실행한다.
Guest에 인증정보, 임의 네트워크 또는 승인 권한을 부여하지 않는다.
[Wire Schema](../integration-sdk/protocol.schema.json)와
[Manifest Schema](../integration-sdk/manifest.schema.json)를 준수한다.

```sh
node plugins/integration-sdk/build.mjs plugins/integration-sdk/examples/jira
node plugins/integration-sdk/build.mjs plugins/integration-sdk/examples/slack
mkdir -p .tmp
node --test plugins/integration-sdk/tests/conformance.test.mjs
```

실제 WASM Worker 옵션을 포함한 debug 앱 바이너리가 필요하며, 기본 경로가
아니라면 `LLM_WIKI_PLUGIN_WORKER`를 지정한다. 결과는 `.llmintegration`이며
**현재 데스크톱 설치기에 넣을 수 없는 프로토타입 패키지**다. 실제 Worker,
격리 SQLite, 모의 HTTP로 검증하고 실제 계정에는 연결하지 않는다.

## 4. 배포 전 검증

- Manifest·Schema·버전·패키지·WASM import/export를 확인한다.
- 정상/중복/충돌·필드 누락·잘못된 타입·입력 크기·연결 격리를 검증한다.
- Write-back 대상과 payload, 승인 누락·취소·권한 변경, 실패·타임아웃·
  재시작 시 결과 불명을 검증한다. unknown 상태를 자동 재전송하지 않는다.
- 공급자별 Host 변경이 없는지, [설계 리뷰의 안정화 기준](../integration-sdk/DESIGN_REVIEW.md)을 확인한다.
- 실측 테스트 수, 모듈 크기, 실행 환경 및 확인되지 않은 범위를 기록한다.

AI를 사용하는 Plugin은 기존 AgentController, Plugin 소유 Agent 정의 및
공통 AI 로그·오른쪽 패널·FAB와 연결하도록 설계한다. 외부 Write-back 승인은
별도다. 현재 0.1.0에는 Guest AI 호출 기능이 아직 없으며 다음 버전의
설계 요구사항이다.

## 참조 및 문제 해결

- [입력 SDK](../README.md), [Integration SDK](../integration-sdk/README.ko.md), [Rust ABI](rust/src/lib.rs)
- [네이밍](NAMING.ko.md), [버전 관리](VERSIONING.md), [변경 이력](CHANGELOG.md)
- 빌드 실패: WASM 타깃·Cargo 캐시·lockfile·경로를 확인한다.
- 패키지 실패: 명시된 Schema/버전 오류를 수정한다. 임의 import나 절대 API 경로는 허용되지 않는다.
- Action 거절: 연결·Binding·권한·스키마를 확인한다. unknown은 결과 확인 후 새 승인으로 처리한다.
