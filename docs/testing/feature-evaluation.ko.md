# 기능 단위 평가

품질과 속도의 기본 평가 단위는 개별 모델 Agent의 수나 내부 단계가 아니라
사용자가 실행하는 기능의 입력과 최종 확인 가능한 결과다.
[기능 평가셋 v1](../../tests/evals/feature-complex-v1.json)은 실제 기능 계약
13개와 합성 입력, 기대 사실, 중요 제약, 최종 결과를 정의한다. 평가 입력은
모델 학습이나 평가 결과에 맞춘 조정에 사용하지 않는다.

5개는 실행 가능한 [네이티브 워크플로 평가](native-workflow-benchmark.ko.md)
사례를 참조한다. 다듬기 초안, 다듬기 대화 후 초안, 명시적 참고자료 조사,
Knowledge 초안, 최종 보고서 생성이다. 추가 8개는 고정된 독립 입력과 최종 결과를 통해 실제 네이티브 경로를
실행하는 사례다. 실행 코드가 있다는 것만으로 측정 통과를 의미하지는
않으며, 실제 모델 실행 결과를 확인해야 한다.
이미지 사례는 고정 합성 PNG이며, 이미지 존재 자체는 모델 측정 결과가 아니다.

각 `featureId`에는 버전이 있는 `caseId`, 원본 평가셋 및 사례 ID, 실제
네이티브 진입점, 프로필, 기대 사실, 중요 제약, 최종 결과가 연결된다.
Agent 경로와 내부 Agent는 기존 구현의 진단 정보이지 기능 식별자가
아니다. 향후 `agents.conf`에서 단일 Agent나 다중 Agent 워크플로를
선택하더라도 동일 계약으로 평가할 수 있어야 한다. 현재 네이티브 검증은
임의 Agent 교체에 제약을 두므로, 실제 실행이 검증되지 않은 선택적 단계
제거를 지원한다고 주장하지 않는다.

예를 들어 보고서 검증·다듬기 생략 전후 비교는 동일한 요청과 근거
스냅샷의 최종 보고서를 채점하고, 네이티브 안전 검증을 유지하면서 전체
소요 시간 및 모델 호출 횟수를 비교해야 한다. 내부 보고서 작성·검증 같은 Agent 단계는 기능 단위 대표 평가 지표에
포함되지 않는다.

기존 100점 평가 기준(근거 30, 완전성 20, 제약 20, 기능 적합성 15,
명료성 10, 형식 5)을 유지한다. 실패, 차단, 근거 없는 실행·승인 주장,
시간 초과는 기록에서 제외하지 않는다. 소스 버전, 모델, 프로필, 사례 ID,
소요 시간과 호출 횟수를 기록하고 미측정·실패·성공을 구분한다. Agent
단독 속도를 전체 기능 속도로 대신하지 않는다.

실제 실행 방법은 [네이티브 워크플로 평가](native-workflow-benchmark.ko.md)를 참고한다.

추가 6개 기능은 동일한 로컬 제공자 브리지와 선택 실행 가능한
네이티브 테스트 실행 파일을 사용한다.

```sh
cargo test --manifest-path src-tauri/Cargo.toml --lib live_complex_additional_feature_benchmark --no-run
python3 scripts/benchmark_native_workflows.py \
  --binary /path/to/copied-test-binary \
  --provider http://127.0.0.1:11435/v1 --model gemma4:latest \
  --test-name live_complex_additional_feature_benchmark \
  --profiles default \
  --cases capture_intake,task_conflict_review,work_log_localization,image_summary,knowledge_revision,task_history_distillation \
  --output .tmp/additional-features.log
```

실제 앱의 네이티브 기능 진입점, 저장, 결과 조회를 실행한다. 작업 이력
평가는 가상의 종료된 Run을 저장한 다음 실제 복구 기능을 사용한다.
외부 코딩 실행 자체가 아니라 결과를 정제하는 과정을 평가한다. 이미지
요약은 고정 합성 PNG를 사용하며, 현재 측정 시간에는 다음 사례로
넘어가기 전 자동 번역 작업 완료를 기다리는 시간이 포함될 수 있다.
보고서 정리 및 메모장 평가는 별도의 네이티브 실행기를 사용한다.
제공자 호출 로그에서 백그라운드 비용을 구분한다.

### Fast 경로 반영

과거 Optimized 측정 결과는 소스 `0325c2628c62d2300d210eb6e8d3285b6b2f22de`의
기록으로 유지합니다. 현재 내장 `fast` 프로필은 해당 6개 기능 경로를 선택하며
나머지 7개 기능은 기본 프로필을 상속합니다. 현재 소스를 다시 측정할 때 workflow
하네스에서는 `--profiles fast`, 추가 기능 및 메모/보고서 하네스에서는
`BENCH_FEATURE_PROFILE=fast`를 사용합니다. `optimized` 이름은 과거 실험 소스에서만
유효하며 과거 측정값을 새 Fast 측정값으로 바꾸지 않습니다.
