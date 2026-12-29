# 일괄 보고서 지연 시간 실험

기존 고정 보고서 평가셋에서 `--profiles latency_batch --cases report_generation`으로 V1(`live_complex_workflow_benchmark`)과 V2(`live_feature_workflow_v2_benchmark`)를 실행합니다. 전체 소스 SHA, 실제 모델, 송수신, 네이티브 결과, 일괄/대체 경로 상태, 토큰 수 및 전체 지연 시간을 기록합니다. 동일한 Astra 채점 기준으로 grounded `latency`와 정확한 Default 실행을 비교합니다. 품질과 모든 중요 조건을 통과해야 시간 개선으로 인정하며 시간을 줄이기 위해 필요한 보고서 내용을 생략하지 않습니다. 일괄 작성은 조립 방식만 변경하며 네이티브 근거 및 권한 검증은 유지합니다. 실제 실행 결과는 아직 확인하지 않았습니다.
