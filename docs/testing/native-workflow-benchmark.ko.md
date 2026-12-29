# 네이티브 워크플로 벤치마크

[워크플로 평가 고정 입력](../../tests/evals/workflow-complex-v1.json)과 동일한 내용을 정규화한 [JSONL](../../tests/evals/workflow-complex-v1.jsonl)을 사용한다. 모두 합성 데이터이며 평가 전용이다. 평가 기준은 근거 정확성 30점, 완전성 20점, 제약 준수 20점, 작업 적합성 15점, 명료성 10점, 형식 5점이다. 실제 출력에 맞춰 정답을 수정하거나 학습 데이터로 사용하지 않는다.

테스트마다 별도 SQLite, Vault, 설정 및 합성 레코드를 만들며 실제 네이티브 초안 생성, 다듬기 대화, 참조 조사, Knowledge 초안, 보고서 전체 생성 경로를 호출한다. 기준 버전에서 Default/Fast가 다른 초안과 다듬기 대화는 둘 다, 동일한 경로는 Default에서 한 번 측정한다.

선택한 소스 체크아웃에서 실행한다.

```sh
cargo test --manifest-path src-tauri/Cargo.toml --lib workflow_corpus_is_held_out_and_pins_five_features
cargo test --manifest-path src-tauri/Cargo.toml --lib live_complex_workflow_benchmark --no-run
python3 scripts/benchmark_native_workflows.py \
  --binary /path/to/copied-test-binary \
  --provider http://127.0.0.1:11435/v1 --model gemma4:latest \
  --output .tmp/workflow-benchmark/gemma-complex-v1.log
```

로컬 프로바이더에 인증이 필요한 경우에만 실행 프로세스 환경 변수 `BENCH_PROVIDER_KEY`를 설정한다. 키, 사용자 실제 데이터 로그, 앱 설정을 커밋하지 않는다. 브리지는 합성 요청을 직렬 전송하며 호출별 상태, 프로바이더 토큰 사용량(미제공 시 null), 요청/응답 크기, 경과 시간을 기록한다. 새 출력 경로를 사용한다. `WORKBENCH` 레코드에는 실제 저장된 결과, 상태, 고정 입력, 프로필, 경과 시간이 기록된다. 별도 `.http.jsonl` 파일은 호출 단위 측정이며, 작업 완료 이후의 추정적 백그라운드 호출은 사용자 대기 시간과 구분한다. 실패 및 품질 차단 결과를 누락하지 않고, 의미 품질 점수는 네이티브 완료 여부와 별개로 평가한다. 모의 프로바이더 테스트만으로 품질이나 성능을 단정하지 않는다.

최초 소스 기준은 `2cd91c9`이다. 다른 소스 버전으로 실행할 때 평가 데이터 기준 버전과 실제 실행 소스 버전을 구분한다. 전체 보고서 생성에는 내부 보고서 작업이 포함되며 내부 에이전트는 별도로 평가하지 않는다. 네이티브 테스트는 `src-tauri/src/native/workflow_benchmarks.rs`에 있으며 실제 모델 호출은 기본 테스트 실행에서 제외한다.

추가 기능 단위 평가에서는 고정 기능 평가 데이터와 테스트를 지정한다.
```sh
BENCH_SOURCE_REF=1ca03d7 python3 scripts/benchmark_native_workflows.py \
  --binary /path/to/copied-test-binary --provider http://127.0.0.1:11435/v1 \
  --model gemma4:latest --test-name live_feature_note_report_benchmark \
  --output .tmp/workflow-benchmark/gemma-note-report.log
```
[기능 평가 데이터](../../tests/evals/feature-complex-v1.json)에는 메모 정리 및 저장, 보고서 문장 정리 미리보기 입력이 고정돼 있다. `FEATUREBENCH` 레코드에는 다시 열어 확인한 메모 또는 실제 미리보기 결과가 저장되며, 원본 보고서 변경 여부를 별도로 확인한다. 이전 저장 보고서 생성은 측정 시간에서 제외한다. 과거 소스 체크아웃에서도 `BENCH_FEATURE_CORPUS`로 동일한 평가 데이터를 지정할 수 있다.
