# Desktop 보고서 명령 계약

표에는 설계 계약을 정리하고, 실제 데스크톱 명령의 호환 규칙은 아래 구현 참고에 기록한다. 외부 HTTP 또는 MCP endpoint를 새로 열지 않는다. 기존 React application client → Tauri adapter → native report service를 통과하며 모든 작업은 현재 데스크톱 사용자/Vault 범위를 재확인한다.

| 명령 | 핵심 입력 | 성공 출력 및 부작용 |
| --- | --- | --- |
| `report.taskCandidates` | `query?, states?, cursor?, limit` | ID·제목·상태·최근 활동의 작은 페이지. 작업 상태, outbox, Knowledge 읽기/쓰기 없음. |
| `report.generate` | `operationId, audience, toneSnapshot, locale, period, orderedBlocks` | 영속 요청 및 해당 Queue ID와 단계. 호출 시 사용자에게 초안 저장 위치 고지; 아직 성공한 저장으로 표시하지 않는다. 최종 선택만 스냅샷으로 동결한다. |
| `report.status` | `reportId` | 단계, retry target, `relativePath?, revision?, fileHash?, warnings?`. 저장한 바이트가 읽을 수 있어야 `saved`. |
| `report.retrySave` | `reportId, saveOperationId` | 이미 검증한 후보를 동일 경로에 다시 적용. 새 모델 호출 없음. |
| `report.history`, `report.list`, `report.open` | `query/recipient/cursor?` 또는 `reportId` | 전용 결과·입력 스냅샷·현재 버전·근거 네비게이션·편집 화면 전용 `reviewNotes?`. 과거 본문을 모델 입력에 보내지 않는다. |
| `report.tone.list/save/delete` | 기대 revision 및 값/ID | 톤 목록과 현재 버전만 변경. 기존 스냅샷 불변. |
| `report.cleanup.preview` | `reportId, baseRevision, baseHash, editableSections, editDigest` | 정리 후보 ID, 변경 표시, 경고. 원본 Task/작성 프롬프트를 읽지 않으며 저장하지 않는다. |
| `report.revision.apply` | `operationId, reportId, proposalId, baseRevision, baseHash, editDigest` | 미리 본 정확한 바이트를 적용. 오래되었거나 바뀐 로컬 편집/외부 파일은 충돌로 돌려준다. |
| `report.revision.manualSave` | `operationId, reportId, baseRevision, baseHash, editableSections` | 모델 없이 안전 저장. 같은 검증/목차/복구를 사용한다. |

## 오류와 모델 경계

- 응답의 실패 종류는 `invalid_input`, `missing_task`, `context_limit`, `generation_failed`, `generation_interrupted`, `save_failed`, `external_conflict`, `stale_proposal`, `vault_unavailable`처럼 분리한다. UI에는 번역 키와 안전한 사용자 메시지를 전달하고 API 키·프롬프트·원시 근거는 오류/로그에서 제거한다.
- Generate 출력은 블록 ID마다 근거가 있는 본문, 주장별 source ID·근거 위치, 분리된 섹션별 검토 사유를 돌려준다. 위조 ID, 순서, 금지된 링크 경로 또는 초과 길이를 검증한다. 근거 부족·미해결 충돌로 판정된 주장은 본문·요약 후보에서 제외하며, 렌더러·복사 출력에는 검토 사유를 넘기지 않는다. 본문이 모두 비면 `no_reportable_content`로 입력과 검토 사유만 반환하고 파일은 생성하지 않는다. TOC 블록의 실제 heading/anchor 목록은 모델에게 위임하지 않는다.
- Cleanup 출력은 남은 ID 집합과 순서를 보존하고, 제목·언어·사용자가 고친 의미를 유지한다. TOML/Markdown 등 자유 응답을 통으로 파일에 쓰지 않는다. 숨겨진 구조 제약(금지된 작업, 순서·ID 유지)과 남은 편집 내용 외 원래 근거·지시어는 입력하지 않는다.
- 문서 적용은 읽은 원본의 해시와 후보 해시를 각각 비교하고 사용자 승인을 전제한다. 모델 출력은 임의 요청, 파일명·경로, 태스크 수정 권한이 없다.


## 데스크톱 구현 참고

- `report.generate`의 `missing_task`는 요청에서 사라지거나 선택 불가능해진 `taskId`를 반환한다. 이 경우 작업과 파일을 만들지 않는다. UI는 선택 당시 표시한 제목으로 대상을 알려준다.
- `report.cleanupPreview`는 `reportId`, `baseHash`, 남은 `sections`를 받아 정리 미리보기와 `previewHash`를 반환한다. 미리보기만으로 Wiki 파일은 바뀌지 않는다.
- `report.applyEdit`은 이미 바뀐 원본을 `external_conflict`로 구분한다. 현재 보장할 수 있는 같은 경로 교체가 없으면 `safe_replace_unavailable`을 반환한다.
- `report.saveCopy`는 명시적으로 요청한 수정 사항을 다른 파일로 저장한다. 정리 제안 적용 시 `previewHash`와 정확한 후보를 검사한다. 같은 작업 ID 재시도는 동일 바이트·파일을 재사용한다. 원본이 외부에서 바뀐 경우에도 원본에는 쓰지 않는다.
- macOS atomic swap과 Windows ReplaceFileW의 백업 옵션은 모두 외부 writer에 대한 예상 해시 조건부 쓰기를 제공하지 않는다. 원본은 읽기만 하고, 신규 경로의 no-clobber 저장으로 충돌을 격리한다. 다른 편집기가 원본을 지운 경우 그 파일을 자동으로 복원하지 않는다.
