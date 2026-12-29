# 작업 계약 및 로컬 모델 벤치마크

합성 테스트는 내장 기본 카탈로그의 각 단일 LLM 작업(엄격한 JSON Schema,
일반 JSON 객체, 스트리밍 텍스트)을 대상으로 실제 AgentController 요청 생성,
응답 파싱·검증(네이티브 스키마, 필수 필드, 일반 배열/문자열 형태, SSE의
완료 여부와 비어 있지 않은 텍스트)을 실행합니다. 성공과 비정상 결과
테스트에는 모델이 필요하지 않습니다. 이 테스트는 단일 작업의 공급자
인터페이스 테스트입니다. 전체 네이티브 Workflow, DB 저장, 사용자 승인,
출처 추적, 전체 보고서의 의미 검증 및 모든 컨텍스트별 스키마 분기는
대상이 아니며 각각의 네이티브 작업 테스트가 필요합니다. 스키마 검증
성공과 결과 품질은 별개입니다.

## 실행

작업 워크트리에서 다음을 실행합니다.

```sh
cargo test --manifest-path src-tauri/Cargo.toml --lib \
  every_operation_contract_constructs_and_rejects_invalid_response -- --nocapture
```

실제 모델 테스트는 기본 실행에서 제외됩니다. 먼저 로컬 Ollama를
실행하고 모델을 다운로드합니다. 클라우드 모델은 사용하지 않습니다.

```sh
BENCH_OLLAMA_URL=http://127.0.0.1:11435/v1 \
BENCH_OLLAMA_MODEL=gemma4:latest BENCH_REPEATS=1 \
cargo test --manifest-path src-tauri/Cargo.toml --lib \
  live_operation_contract_benchmark -- --ignored --nocapture --test-threads=1
```

- `BENCH_OPERATIONS`에 작업 ID를 쉼표로 구분해 선택할 수 있습니다.
  생략 시 전체 작업을 실행합니다. `BENCH_REPEATS`는 작업별 1–10회
  반복, `BENCH_TIMEOUT_SECS`는 요청별 10–600초 제한(기본 180초)입니다.
  정상 동작 상태의 성능을 비교할 때는 모델을 먼저 로드하고 서버 버전,
  모델 digest, 가속기, 컨텍스트 크기, 장비를 별도로 기록합니다.
- 모델 테스트는 127.0.0.1 HTTP만 허용하고 리다이렉트를 차단합니다.
  앱 설정, 사용자 기록, API 키 및 실제 Vault를 읽지 않습니다.
  이미지 등 입력은 모두 합성 데이터입니다.
- `OPBENCH` JSONL 행에 작업 ID, 모델, 반복 번호, 전체 소요 시간,
  스트리밍 첫 텍스트 토큰 시간, 요청 크기, HTTP 상태, 제공된 토큰 수
  (없으면 null), 계약 성공/오류 분류, 독립적인 품질 평가용 합성
  입력과 출력을 기록합니다. 마지막 `OPBENCH_SUMMARY`는 성공/실패
  집계입니다. 실패하더라도 나머지 작업의 측정을 중단하지 않습니다.
- 동일 서버와 모델에서 비교합니다. Profile에 따라 변경되지 않은 단일
  작업은 공통 기준으로 사용하며, 별도의 Fast/Default 시간을 꾸며내지
  않습니다. 전체 DAG의 실행 시간과 효과는 실제 Workflow 진입점에서
  측정해야 합니다.
- 스키마 준수와 별도로 근거성, 완전성, 사용자 제약 준수, 가독성 및
  작업별 검증 기준을 평가합니다. 유효하지만 빈 배열은 유용한 결과를
  생성했다는 증거가 아닙니다.

## 고정 평가셋

`tests/fixtures/operation-evaluation/complex-v2-atomic.jsonl`에는 작업별 합성
입력 44개, 응답 계약, 독립적으로 작성한 의미 검증 기준 및 점수 가중치가
포함됩니다. manifest에서 정확한 기준 커밋 및 SHA256을 확인할 수 있습니다.
`complex-v2`가 기본이며 `BENCH_CORPUS=smoke-v1`로 단순 입력을 선택합니다.
finalizer만 참조 식별자를 수정한 입력 revision 1이며 나머지는 revision 0입니다.
`export_operation_evaluation_corpus` 테스트는 `EVALCASE` JSONL을 출력합니다.
평가셋 및 측정 결과는 평가 전용이며 학습 데이터가 아닙니다. 승인된 루프백
API 프록시 사용 시 `BENCH_PROVIDER_KEY` 환경 변수로 인증할 수 있으며 값은
로그 또는 커밋에 포함하면 안 됩니다. 모델 및 백엔드는 별도로 기록합니다.

현재 선언형 구조 테스트는 네이티브 Workflow 6개의 등록 및 DAG 정의도
검증하므로 총 50개 작업 매핑을 확인합니다. 해당 Workflow 실행 자체는
별도 네이티브 벤치마크 대상입니다. `complex-v2-atomic-latest-1ca03d7.jsonl`은
44개 기존 입력 및 평가 기준을 그대로 유지하고 새로운 계약 및 프롬프트
fingerprint를 기록합니다. 라이브 결과는 비교용 `operation`(단일 Agent ID)과
`logicalOperation`, `agent`, `contractVersion`을 함께 제공합니다.
