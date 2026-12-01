# 데이터 모델과 불변조건

[스펙](spec.md) · [기술 설계](plan.md) · [명령 계약](contracts/report-commands.md)

## 권위와 수명

| 개체 | 필드와 의미 | 저장 및 불변조건 |
| --- | --- | --- |
| Report | `reportId, vaultIdentity, relativePath, createdAt, activeRevision, kind=report, status=draft` | 안정 ID는 서버가 발급한다. SQLite의 revision 포인터와 검증된 Wiki 파일을 함께 확인한 뒤 저장 성공으로 표시한다. 제목이 같아도 동일 개체가 아니다. |
| ReportRequest | `operationId, requestHash, reportId, audience, toneSnapshot, locale, resolvedPeriod, orderedBlocks, jobId` | 첫 수락 시 동결. 동일 operation ID+hash는 재생, 동일 ID+다른 입력은 충돌. 요청 기준으로 Vault를 고정하고 재시작 시 대상 Vault를 재확인한다. |
| Block | `blockId, type, position`과 discriminated payload. Task: `taskId, intent, emphasis?`. Preset: `presetKey, presetVersion, title, instruction`. Custom: `title, instruction`. | 순서는 배열이 권위다. Task ID와 block ID는 중복 불가. 최종 요청에 Task는 한 개 이상. 프리셋을 편집해도 catalog에는 쓰지 않는다. 선택된 task ID의 별도 권위 리스트를 저장하지 않는다. |
| Period | `mode, startLocalDate, endLocalDate, timeZone` | 요청 시작에 동결. 일주일은 오늘 포함 7일, 한 달은 30일. 유효 IANA locale zone 또는 앱의 확인 가능한 로컬 zone을 사용한다. DB 조회는 첫 날 로컬 자정 포함, 마지막 날 다음 로컬 자정 미포함. |
| Evidence manifest | `sourceId, taskId, kind, revisionOrHash, locator, eventDate?, recordedAt?, periodClass, verificationState, omissionCode?` | 포털·Vault 전역·관계 자동 확장 불가. 생성에 쓰는 제한된 본문은 큐 재개에 필요한 기간 동안 비공개로 별도 보관하고, terminal 이후 중복 원문은 제거한다. 식별자·버전·필요한 근거 구간은 열람에 남기되 오래된 원본이 확인되지 않으면 unavailable로 표시한다. |
| Generated candidate | `promptVersion, inputDigest, title, blocks[], claimEvidenceBindings[], reviewNotes[], contentHash` | 검증 성공 전에는 파일에 손대지 않는다. 정확 바이트를 저장 재시도에 사용한다. 주장과 근거 구간을 연결하고 근거 미지원·미해결 충돌로 판정된 문장은 렌더링하지 않는다. 구조 검증이나 ID 일치만으로 사실 정확도를 보장하지 않는다. 검토 메모(`blockId, reasonCode`)는 보고서 데이터와 분리해 편집 화면에만 노출한다. |
| ReportRevision | `reportId, revision, fileHash, markdown, sectionBindings, provenanceState, reviewedAt?` | 저장된 버전의 대상을 정확히 식별. 사용자가 고친 사실은 인간 편집으로 표시하고 기존 근거가 자동 검증된 것으로 유지하지 않는다. 불변 revision은 복구 및 대조 용도. TOC는 작성된 문서에서 파생. |
| ReportWrite | `writeId, reportId, expectedHash/null, desiredHash, candidateId, beforeRef?, afterRef, stage, failureKind?` | 작업 저널은 이미 수행된 모델을 재실행하지 않는다. 파일 현재 해시가 before/after 어느 쪽도 아니면 자동 덮어쓰기 금지. 같은 보고서에 활성 파일 적용 한 개. |
| CleanupProposal | `proposalId, reportId, baseRevision, baseHash, editDigest, checkedCandidate, diff` | 비공개 검토 제안. 편집 배열과 정리 제안에 삭제된 행의 본문·원래 태스크 근거·생성 프롬프트를 재사용하지 않는다. 새 편집 또는 파일 변경 시 이전 제안 무효. |
| ToneTemplate | `templateId, displayName, instruction, revision, archivedAt?` | 사용자의 로컬 설정. 수정/삭제해도 기존 보고서의 toneSnapshot은 변하지 않는다. 작성 이력 조회는 로컬 보고서 범위에서만. |

## 상태와 불변조건

1. 생성: `queued → generating → generated → save_pending → saved`. `generation_failed`, `cancelled`, `save_failed`, `conflict`는 서로 다른 사유와 재시도 경로를 가진다. 앱을 닫았다 열었을 때 작업을 다시 식별할 수 있다.
2. 정리: 편집본 → 미리보기 → 적용/취소. 수정 원본 저장은 정리가 없어도 가능하다. 미리보기 완료는 파일 쓰기가 아니다.
3. 파일 생성/갱신은 안정 경로에 정확히 한 번. 생성은 no-clobber, 갱신은 사전 해시와 실제 교체 predecessor 확인, 필요한 경우 복구 잔존. 일시적으로 파일과 DB가 어긋나면 저널로 회복한다.
4. 보고서에 내보낼 것은 보고서 본문·제목·안정 ID·언어·기간·초안 marker 등 필요한 메타데이터뿐. 작성 지시어, 수신자 적재 방식, 원시 로그, 섹션 검토 메모, 비공개 후보를 의도치 않게 내보내지 않는다. 사용자가 본문에 넣으라고 한 내용은 일반 본문과 같은 Wiki 권한을 따른다.
5. 앱 표시 언어, 출력 언어, 원본 근거 언어는 각각 독립이다. 명시적으로 제공한 섹션 제목은 그대로 보존한다.
