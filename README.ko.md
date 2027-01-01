# LLM Wiki

[English](README.md) | **한국어**

LLM Wiki는 로컬 중심 데스크톱 작업 공간입니다. 생각을 기록하고 태스크로 다듬고, 작업 맥락을 이어가며 Task와 연결 지식을 AI로 탐색하고, 결과를 휴대 가능한 Markdown으로 발행합니다.

![다른 태스크가 채워진 워크벤치와 도시락 요청 이미지가 첨부된 캡처](docs/features/images/tour-lunch-capture.ko.jpg)

[현재 인터페이스와 화면 캡처](docs/features/visual-guide.ko.md) · [전체 기능 안내](docs/features/README.ko.md) · [제품 원칙](docs/product-spirit.ko.md)

[입력 플러그인](docs/features/input-plugins.ko.md)으로 휴대 가능한 WASM 패키지와 선언형 확장 인터페이스로 검사된 외부 업무 맥락을 수집합니다.

## 스크린샷 한 장에서 재사용할 지식까지

**팀 워크숍 도시락 30개 준비**를 예로 듭니다.
화면은 예시 태스크·Vault 문서·AI 결과를 실제 앱 UI에 표시한 것입니다.

1. **캡처.** 워크벤치에 도시락 요청 스크린샷과 짧은 메모를 붙여넣고 Capture로 저장합니다.
2. **자동 정리와 AI 다듬기.** Capture가 읽기 쉽게 정리되면 AI에게 수량, 두 차례 배송 시간, 식단 요청을 완료 기준에 추가해 달라고 합니다. 제안을 검토하고 작업을 시작합니다.

   ![완료 기준, 다듬기 대화와 작업 시작 버튼이 있는 태스크 초안](docs/features/images/tour-lunch-refine.ko.jpg)
3. **Task를 떠나지 않고 AI와 대화합니다.** Task 상세의 **Wiki AI**를 누르면 작업 화면 옆에 오른쪽 패널이 열립니다. 열린 Task는 같은 대화에 누적되며 **Task 선택**으로 직접 추가하거나 제거할 수 있습니다. 다음 할 일을 추천받고 이미지·텍스트 파일을 첨부하거나 작업로그 제안을 검토해 저장합니다. 이미지를 클릭하면 확대하고 파일명을 클릭하면 다운로드합니다. 패널을 닫거나 Wiki 전체 화면으로 이동해도 같은 대화를 이어갑니다.

   ![Task 상세와 선택된 Task가 표시된 오른쪽 Wiki AI 패널](docs/features/images/tour-lunch-panel.ko.png)
4. **작업 기록.** 행사 담당자가 확인한 배송 일정과 스크린샷을 작업 로그에 직접 남길 수도 있습니다. 세션에서 Codex로 업체 견적 두 건을 비교하면 같은 태스크에 실행 로그가 연결됩니다. 주문은 하지 않습니다.

   ![직접 기록한 배송 확인과 스크린샷이 있는 작업 로그](docs/features/images/tour-lunch-work.ko.jpg)
5. **태스크 완료.** 검토 탭에 확정된 배송 시간을 적고 태스크를 완료합니다.
6. **Knowledge 아카이빙.** 검토 탭에서 완료 태스크를 바탕으로 비공개 Knowledge 초안을 생성합니다. 배송 결정, 근거와 Codex 견적 비교를 검토하고 다음 행사에 참고할 글을 발행합니다. **Wiki → 폴더**에서 완료 태스크와 연결된 발행 문서를 엽니다.

   ![배송 결정과 견적 비교 기록, 식단 요청에 대한 추가 근거를 묻는 AI 대화가 담긴 Knowledge 검토 화면](docs/features/images/tour-lunch-archive.ko.jpg)

   ![Vault에서 발행한 도시락 주문 체크리스트를 연 화면](docs/features/images/tour-lunch-vault.ko.jpg)
7. **Wiki AI 대화로 지식 재활용.** **Wiki → AI 대화**에서 다음 워크숍에 참고할 내용을 물어봅니다. 검색 범위에 따라 Vault 지식과 Task 활동을 찾아 답변합니다. 인용을 클릭하면 원문과 연결 그래프를 확인할 수 있고, 날짜 범위로 최근 작업도 물어볼 수 있습니다. 새로운 교훈은 **Wiki에 추가** 제안을 검토한 뒤 기존 문서를 덮어쓰지 않는 별도의 연결 지식으로 저장합니다.

   ![워크숍 도시락 질문에 답변하고 참조 문서 및 연결 그래프를 표시하는 Wiki AI 대화](docs/features/images/tour-lunch-chat.ko.png)

<details>
<summary>자동 정리, Codex 실행 로그, 작업 완료 화면 더 보기</summary>

| 단계 | 앱 화면 |
| --- | --- |
| 원본을 보존하면서 Capture가 정리됩니다. | ![워크벤치에 표시된 자동 정리 결과](docs/features/images/tour-lunch-distill.ko.jpg) |
| Codex 실행 결과가 작업 기록에 남습니다. | ![태스크 작업 로그의 Codex 실행 결과](docs/features/images/tour-lunch-codex.ko.jpg) |
| 완료 전에 최종 근거를 적습니다. | ![최종 근거를 입력한 태스크 검토 화면](docs/features/images/tour-lunch-complete.ko.jpg) |

</details>

## 화면별 기능

| 사이드바 | 할 수 있는 일 |
| --- | --- |
| **워크벤치** | 생각을 기록하거나 태스크를 등록합니다. 태스크를 열어 다듬기, 작업 기록, 세션 관리, 완료 검토를 진행합니다. |
| **나침반** | 목표를 설정하고 완료된 태스크 전체를 봅니다. |
| **Wiki** | 연결 지식과 Task 활동을 탐색하고 인용·그래프를 확인하며 별도 지식을 추가하거나 검색/MOC/폴더를 탐색합니다. |
| **메모장** | Enter로 메모를 저장하고 커서 위치에 스크린샷을 붙여넣습니다. 최근 메모를 날짜순으로 찾고 수정합니다. |
| **보고서** | 태스크를 고르고 기간과 톤을 지정한 뒤 초안을 검토합니다. |
| **AI 설정** | Vault, AI 제공업체와 모델, 권한 범위를 지정한 채팅 연결을 관리합니다. |

[Wiki AI](docs/features/wiki-chat.ko.md) · Task 상세 사이드 패널·다중 Task 연결·Task 작업로그 연결·이미지/텍스트 첨부·Wiki/Task 검색 토글, 날짜 기반 작업 활동 조회, 컴팩트 확대형 다이어그램 · Astra 6.3 final-default: 텍스트 **6.16s**, 지식 추가 **9.17s**, DB 이미지 비교 **11.41s** (평균 **8.91s**).

한국어와 영어를 지원합니다. 창이 좁아지면 동일한 탐색 메뉴를 아이콘으로 표시합니다.

## 데스크톱 앱 실행

Node.js 22, 안정 버전 Rust, [Tauri 사전 조건](https://v2.tauri.app/start/prerequisites/)이 필요합니다. 개발 환경에서 실행하려면:

```sh
npm ci
npm run build:desktop
npm run tauri -- dev
```

최초 실행에서는 흰색 소개 화면을 마치거나 건너뛴 뒤 Markdown Vault 폴더를 선택합니다. 개발 실행에서 기존 폴더를 지정하려면 `LLM_WIKI_VAULT`를 설정합니다. **AI 설정**에서 OpenAI 호환 엔드포인트와 모델을 지정하세요. Wiki 탐색과 수동 작업은 로컬에서 할 수 있고, AI 기능을 쓸 때는 필요한 자료를 설정한 제공업체로 보냅니다.

- [최초 실행 Vault 설정](docs/features/first-run-vault-setup.ko.md)
- [애플리케이션 설정과 API 키 저장](docs/features/application-settings.ko.md)
- [Codex 및 ChatGPT 데스크톱에서 작업 추적](docs/features/mcp-workbench-bridge.ko.md)

## 빌드와 기여

```sh
npm run tauri:build
```

React/Tauri 네이티브 빌드에는 글꼴과 체크섬으로 검증한 ONNX 임베딩 모델이 포함됩니다. 설치 앱은 시작할 때 해당 자산을 다운로드하지 않으며 Python 보조 프로세스나 브라우저 서버를 실행하지 않습니다.

- [macOS 패키징과 서명](docs/macos-packaging.ko.md) · [Windows 패키징](docs/windows-packaging.ko.md)
- [아키텍처](docs/architecture.ko.md) · [SQLite 마이그레이션](docs/database-migrations.ko.md)
- [기여 안내](CONTRIBUTING.ko.md) · [태스크용 worktree](docs/worktree-workflow.ko.md) · [필요한 데스크톱 E2E만 실행하기](docs/testing/desktop-e2e-runbook.ko.md)

<!-- canonical-feature-evaluation:start -->

## 정규화된 Operation 계약: 실제 기능 평가 (V1 / V2)

실행 코드 `6a5c5983` · 2026-12-28~29 CT · 각 셀 **품질 / 실제 소요 시간**. 품질은 전체 기능 보정점수이며, 핵심 조건 위반은 원점수→0, 실패는 원인으로 표시합니다. 모델 미호출은 모델 품질 평가가 아닌 네이티브 기능 실패입니다.

### V1 Default

| 기능 | Astra 6.3 | Gemma4 local |
|---|---|---|
| 초안 생성 | 100 / 21.3s | 마감 경계 전송 실패 / 120.2s |
| 다듬기·재생성 | 99 / 28.6s | 마감 경계 전송 실패 / 144.0s |
| 레퍼런스 조사 | 100 / 13.1s | 82 / 36.8s |
| Knowledge 초안 | 97 / 89.6s | 시간 초과 / 180.1s |
| 보고서 생성 | 63→0 / 19.8s | 스키마 불일치 / 30.5s |
| Capture 정리 | 100 / 12.7s | 네이티브 검증 실패 / 18.1s |
| 메모 정리 | 99 / 6.0s | 97 / 23.1s |
| 충돌 검토 | 99 / 7.4s | 30 (근거 부족) / 13.8s |
| 이미지 요약 | 100 / 9.2s | 100 / 20.1s |
| 작업 이력 정제 | 입력 계약 실패 (모델 미호출) / 0.1s | 입력 계약 실패 (모델 미호출) / 0.1s |
| Knowledge 수정 | 93 / 56.1s | 마감 경계 전송 실패 / 120.1s |
| 보고서 다듬기 | 100 / 2.7s | 100 / 6.4s |
| 작업로그 번역 | 99 / 5.3s | 99 / 8.3s |

### V2 Default

| 기능 | Astra 6.3 | Gemma4 local |
|---|---|---|
| 초안 생성 | 100 / 25.8s | 마감 경계 전송 실패 / 120.0s |
| 다듬기·재생성 | 98 / 24.8s | 마감 경계 전송 실패 / 133.5s |
| 레퍼런스 조사 | 99 / 16.1s | 네이티브 검증 실패 / 21.7s |
| Knowledge 초안 | 95 / 166.8s | 시간 초과 / 180.1s |
| 보고서 생성 | 58 / 38.9s | 52→0 / 175.3s |
| 메모 정리 | 100 / 7.4s | 85 / 18.9s |
| 보고서 다듬기 | 100 / 2.8s | 100 / 8.2s |
| Capture 정리 | 100 / 11.4s | 시간 초과 / 180.1s |
| 충돌 검토 | 100 / 8.0s | 네이티브 실패 / 17.5s |
| 이미지 요약 | 100 / 13.1s | 92 / 21.9s |
| 작업로그 번역 | 99 / 11.4s | 95 / 25.9s |
| 작업 이력 정제 | 입력 계약 실패 (모델 미호출) / 0.1s | 입력 계약 실패 (모델 미호출) / 0.1s |
| Knowledge 수정 | 90 / 20.5s | 마감 경계 전송 실패 / 120.0s |

### Fast: 별도 경로가 있는 2개 기능만

| 평가/기능 | Astra Default | Astra Fast | Gemma Default | Gemma Fast |
|---|---|---|---|---|
| V1 · 초안 생성 | 100 / 21.3s | 99 / 22.9s | 마감 경계 전송 실패 / 120.2s | 78 / 24.9s |
| V1 · 다듬기·재생성 | 99 / 28.6s | 95 / 26.3s | 마감 경계 전송 실패 / 144.0s | 마감 경계 전송 실패 / 138.8s |
| V2 · 초안 생성 | 100 / 25.8s | 100 / 25.6s | 마감 경계 전송 실패 / 120.0s | 78 / 28.9s |
| V2 · 다듬기·재생성 | 98 / 24.8s | 97 / 16.9s | 마감 경계 전송 실패 / 133.5s | 77 / 45.0s |

해당 측정 소스에서는 다른 11개 기능의 Fast 경로를 별도 측정하지 않았습니다. 상세 점수·6개 차원·토큰·소스·실패 상태는 아래에서 확인할 수 있습니다.

<details>
<summary>상세 평가 매트릭스·방법·정규화 결과 (펼치기)</summary>

측정: **2026-12-28 23:14 – 2026-12-29 00:06 CT** · 실행 코드 `6a5c5983a36a629c3455a256faa086a77062da5d` · 계측 브리지 `920906360213110d0190813bac69f3023c2a848d` (실제 호출별 체크아웃 ref와 동일한 브리지 파일 SHA는 정규화 결과에 보존).

동일한 실행 코드에서 독립 V1/V2 평가셋을 실제 네이티브 기능 경로로 실행했습니다. 각각 **Default 13개, Fast 2개**의 사용자 기능 결과를 측정했습니다. 해당 측정 소스에서는 초안 생성·다듬기 2개만 Fast 결과를 별도 측정했습니다. 현재 Fast 프로필은 과거 `0325c2628c62`의 Optimized 6개 경로를 사용하며 아래 수치는 기존 측정 이력을 유지합니다. 이번 반영의 새 측정값은 아닙니다. 아래 역사적 V1은 혼합 커밋·이전 평가 기준으로, 현재 실제 wire 평가와 혼합하지 않습니다. 평가셋은 학습 자료가 아닙니다.

채점: 정확한 GPT-6.3 Astra 블라인드 판정. 실제 전달된 prompt/input·해당 operation 계약·합성 이미지 SHA와 사용자 표시/저장 결과만 판단 근거로 사용합니다. 전달하지 않은 context는 모델에 귀속하지 않습니다. 원시 prompt/응답 wire는 로컬에만 보관하며 공개 자료에는 정규화 지표와 검증 hash만 포함합니다.

**품질 셀 = 원점수 / 모델 시도 보정점수 / 전체 기능 보정점수**; 6개 벡터 순서: 근거(30) / 완전성(20) / 제약(20) / 기능 적합(15) / 명료성(10) / 형식(5). 실제 모델 호출 실패 및 핵심 조건 위반은 모델 보정 0; 호출 전 네이티브 실패는 모델 품질 —/—, 전체 기능 보정 0 (모델 위반 아님). 성능 셀 = 관측 wall time / input·output·total 토큰 / 실제 상태. 토큰 미보고는 0이 아닌 —, timeout과 계약/품질 실패를 구분합니다.

[정규화 실제 결과 60행](tests/evals/results/canonical-6a5c5983-wire.jsonl) · [V1 평가셋](tests/evals/feature-complex-v1.json) · [V2 workflow](tests/evals/feature-complex-v2-workflow.json) · [V2 추가 기능](tests/evals/feature-complex-v2-additional.json)

실제 provider 호출 101건: 전달 시 입력 스키마 101/101 통과, 선택된 정규 계약 82건 exact +19건 요청별 정당한 스키마 적응(grounding reference ID enum/최대 개수, capture provider 호환 길이 한도). 다른 operation 계약/marker 불일치 0건. 응답은 strict schema 60건, prompt 선언 schema 28건 통과, provider 실패 12건, 실제 report_writer schema 실패 1건. 호출 전 history 입력 계약 실패(각 모델/V1·V2 총 4건)는 이 provider 호출 집계에 포함하지 않습니다.

Gemma 일부 transport_error는 설정된 브리지 190초 경계에서 발생했으므로 원인이 확인된 timeout과 구분해 기록합니다. wall time에는 네이티브 파이프라인 및 대기 시간이 포함되며 모델 고유 속도로 단정하지 않습니다.

### V1 — 실제 wire 평가

| 평가 사례 | 실행 코드 | Astra Default 품질 | Astra Default 성능 | Astra Fast 품질 | Astra Fast 성능 | Gemma Default 품질 | Gemma Default 성능 | Gemma Fast 품질 | Gemma Fast 성능 |
|---|---|---|---|---|---|---|---|---|---|
| `task_refinement_preview`<br>`workshop.preview.v1` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 21.299s<br>3637/822/4459<br>completed | 99/99/99<br>30/20/20/15/9/5 | 22.950s<br>4568/861/5429<br>completed | —/0/0<br>—/—/—/—/—/— | 120.150s<br>—/—/— (불완전)<br>failed; deadline_aligned_transport_failure | 78/78/78<br>24/15/15/11/8/5 | 24.930s<br>1233/1229/2462<br>completed |
| `task_refinement_turn`<br>`workshop.turn.v1` | `6a5c5983` | 99/99/99<br>30/19/20/15/10/5 | 28.628s<br>5533/1183/6716<br>completed | 95/95/95<br>30/18/19/14/9/5 | 26.335s<br>3808/1105/4913<br>completed | —/0/0<br>—/—/—/—/—/— | 144.026s<br>—/—/— (불완전)<br>preview_failed; deadline_aligned_transport_failure | —/0/0<br>—/—/—/—/—/— | 138.831s<br>—/—/— (불완전)<br>preview_failed; deadline_aligned_transport_failure |
| `task_reference_investigation`<br>`workshop.investigate.v1` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 13.065s<br>1604/577/2181<br>completed | — (비별도) | 공통 Default 경로 | 82/82/82<br>28/16/16/12/5/5 | 36.833s<br>1415/1895/3310<br>completed | — (비별도) | 공통 Default 경로 |
| `knowledge_draft`<br>`workshop.knowledge.v1` | `6a5c5983` | 97/97/97<br>30/20/19/14/9/5 | 89.564s<br>10523/4266/14789<br>completed | — (비별도) | 공통 Default 경로 | —/0/0<br>—/—/—/—/—/— | 180.089s<br>—/—/— (불완전)<br>failed; timeout | — (비별도) | 공통 Default 경로 |
| `report_generation`<br>`workshop.report-generation.v1` | `6a5c5983` | 63/0/0<br>29/8/9/6/6/5 | 19.835s<br>4950/628/5578<br>completed; critical fail | — (비별도) | 공통 Default 경로 | —/0/0<br>—/—/—/—/—/— | 30.492s<br>1653/1995/3648<br>no_reportable_content; schema_invalid | — (비별도) | 공통 Default 경로 |
| `capture_intake`<br>`feature.capture_intake.v1` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 12.705s<br>1288/559/1847<br>completed | — (비별도) | 공통 Default 경로 | —/0/0<br>—/—/—/—/—/— | 18.088s<br>974/1228/2202<br>failed; native_validator_failure | — (비별도) | 공통 Default 경로 |
| `notepad_organization`<br>`feature.notepad_organization.v1` | `6a5c5983` | 99/99/99<br>30/19/20/15/10/5 | 6.028s<br>748/171/919<br>completed | — (비별도) | 공통 Default 경로 | 97/97/97<br>30/19/20/14/9/5 | 23.089s<br>391/1230/1621<br>completed | — (비별도) | 공통 Default 경로 |
| `task_conflict_review`<br>`feature.task_conflict_review.v1` | `6a5c5983` | 99/99/99<br>29/20/20/15/10/5 | 7.441s<br>859/300/1159<br>findings | — (비별도) | 공통 Default 경로 | 30/30/30<br>3/0/18/1/5/3 | 13.799s<br>599/1023/1622<br>insufficient_evidence | — (비별도) | 공통 Default 경로 |
| `image_summary`<br>`feature.image_summary.v1` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 9.202s<br>1836/286/2122<br>completed | — (비별도) | 공통 Default 경로 | 100/100/100<br>30/20/20/15/10/5 | 20.149s<br>752/1460/2212<br>completed | — (비별도) | 공통 Default 경로 |
| `task_history_distillation`<br>`feature.task_history_distillation.v1` | `6a5c5983` | —/—/0<br>—/—/—/—/—/— | 0.144s<br>—/—/— (불완전)<br>failed; native_input_validator_no_model; no model call | — (비별도) | 공통 Default 경로 | —/—/0<br>—/—/—/—/—/— | 0.145s<br>—/—/— (불완전)<br>failed; native_input_validator_no_model; no model call | — (비별도) | 공통 Default 경로 |
| `knowledge_revision`<br>`feature.knowledge_revision.v1` | `6a5c5983` | 93/93/93<br>28/20/19/13/8/5 | 56.148s<br>7557/2690/10247<br>proposed | — (비별도) | 공통 Default 경로 | —/0/0<br>—/—/—/—/—/— | 120.054s<br>—/—/— (불완전)<br>failed; deadline_aligned_transport_failure | — (비별도) | 공통 Default 경로 |
| `report_cleanup`<br>`feature.report_cleanup.v1` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 2.720s<br>600/39/639<br>completed | — (비별도) | 공통 Default 경로 | 100/100/100<br>30/20/20/15/10/5 | 6.382s<br>317/561/878<br>completed | — (비별도) | 공통 Default 경로 |
| `work_log_localization`<br>`feature.work_log_localization.v1` | `6a5c5983` | 99/99/99<br>30/20/20/15/9/5 | 5.273s<br>685/163/848<br>completed | — (비별도) | 공통 Default 경로 | 99/99/99<br>30/20/20/15/9/5 | 8.298s<br>340/706/1046<br>completed | — (비별도) | 공통 Default 경로 |

#### 설정별 요약

| 모델 | 설정 | 기능 수 | 모델 시도 | 정상 기능 | 핵심 통과/모델 시도 | 정상 원점수 평균 | 모델 시도 보정 | 전체 기능 보정 | 전체 wall s | 정상 wall s |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| gpt-6.3-astra | default | 13 | 12/13 | 12/13 | 11/12 | 95.75 | 90.50 | 83.54 | 20.93 | 22.66 |
| gpt-6.3-astra | fast | 2 | 2/2 | 2/2 | 2/2 | 97.00 | 97.00 | 97.00 | 24.64 | 24.64 |
| gemma4:latest | default | 13 | 12/13 | 6/13 | 6/12 | 84.67 | 42.33 | 39.08 | 55.51 | 18.09 |
| gemma4:latest | fast | 2 | 2/2 | 1/2 | 1/2 | 78.00 | 39.00 | 39.00 | 81.88 | 24.93 |


### V2 — 실제 wire 평가

| 평가 사례 | 실행 코드 | Astra Default 품질 | Astra Default 성능 | Astra Fast 품질 | Astra Fast 성능 | Gemma Default 품질 | Gemma Default 성능 | Gemma Fast 품질 | Gemma Fast 성능 |
|---|---|---|---|---|---|---|---|---|---|
| `reference_aware_preview`<br>`feature.reference_aware_preview.v2` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 25.762s<br>3892/1032/4924<br>completed | 100/100/100<br>30/20/20/15/10/5 | 25.583s<br>4814/1060/5874<br>completed | —/0/0<br>—/—/—/—/—/— | 120.040s<br>—/—/— (불완전)<br>failed; deadline_aligned_transport_failure | 78/78/78<br>25/15/17/11/7/3 | 28.950s<br>1127/1568/2695<br>completed |
| `refinement_turn`<br>`feature.refinement_turn.v2` | `6a5c5983` | 98/98/98<br>30/20/20/14/9/5 | 24.768s<br>5010/934/5944<br>completed | 97/97/97<br>30/18/20/14/10/5 | 16.911s<br>3338/679/4017<br>completed | —/0/0<br>—/—/—/—/—/— | 133.531s<br>—/—/— (불완전)<br>preview_failed; deadline_aligned_transport_failure | 77/77/77<br>27/13/16/11/6/4 | 45.013s<br>2106/2282/4388<br>completed |
| `reference_aware_investigation`<br>`feature.reference_aware_investigation.v2` | `6a5c5983` | 99/99/99<br>30/19/20/15/10/5 | 16.053s<br>1616/695/2311<br>completed | — (비별도) | 공통 Default 경로 | —/0/0<br>—/—/—/—/—/— | 21.697s<br>1491/1161/2652<br>failed; native_validator_failure | — (비별도) | 공통 Default 경로 |
| `knowledge_draft`<br>`feature.knowledge_draft.v2` | `6a5c5983` | 95/95/95<br>30/18/20/14/8/5 | 166.827s<br>25229/8117/33346<br>completed | — (비별도) | 공통 Default 경로 | —/0/0<br>—/—/—/—/—/— | 180.117s<br>—/—/— (불완전)<br>failed; timeout | — (비별도) | 공통 Default 경로 |
| `report_generation`<br>`feature.report_generation.v2` | `6a5c5983` | 58/58/58<br>30/5/12/4/5/2 | 38.870s<br>11021/1143/12164<br>completed | — (비별도) | 공통 Default 경로 | 52/0/0<br>24/7/9/5/4/3 | 175.344s<br>9980/11062/21042<br>completed; critical fail | — (비별도) | 공통 Default 경로 |
| `notepad_organization`<br>`feature.notepad_organization.v2` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 7.362s<br>776/263/1039<br>completed | — (비별도) | 공통 Default 경로 | 85/85/85<br>26/16/17/12/9/5 | 18.873s<br>419/1183/1602<br>completed | — (비별도) | 공통 Default 경로 |
| `report_cleanup`<br>`feature.report_cleanup.v2` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 2.795s<br>642/49/691<br>completed | — (비별도) | 공통 Default 경로 | 100/100/100<br>30/20/20/15/10/5 | 8.174s<br>363/625/988<br>completed | — (비별도) | 공통 Default 경로 |
| `capture_intake`<br>`feature.capture_intake.v2` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 11.434s<br>3137/484/3621<br>completed | — (비별도) | 공통 Default 경로 | —/0/0<br>—/—/—/—/—/— | 180.146s<br>—/—/— (불완전)<br>failed; timeout | — (비별도) | 공통 Default 경로 |
| `task_conflict_review`<br>`feature.task_conflict_review.v2` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 8.036s<br>1124/304/1428<br>findings | — (비별도) | 공통 Default 경로 | —/0/0<br>—/—/—/—/—/— | 17.548s<br>895/1238/2133<br>failed; native_failure_unspecified | — (비별도) | 공통 Default 경로 |
| `image_summary`<br>`feature.image_summary.v2` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 13.071s<br>2238/441/2679<br>completed | — (비별도) | 공통 Default 경로 | 92/92/92<br>30/15/20/13/9/5 | 21.919s<br>1003/1490/2493<br>completed | — (비별도) | 공통 Default 경로 |
| `work_log_localization`<br>`feature.work_log_localization.v2` | `6a5c5983` | 99/99/99<br>30/20/20/15/9/5 | 11.391s<br>2072/411/2483<br>completed | — (비별도) | 공통 Default 경로 | 95/95/95<br>30/17/20/14/9/5 | 25.921s<br>1074/1913/2987<br>completed | — (비별도) | 공통 Default 경로 |
| `task_history_distillation`<br>`feature.task_history_distillation.v2` | `6a5c5983` | —/—/0<br>—/—/—/—/—/— | 0.138s<br>—/—/— (불완전)<br>partial_or_failed; native_input_validator_no_model; no model call | — (비별도) | 공통 Default 경로 | —/—/0<br>—/—/—/—/—/— | 0.138s<br>—/—/— (불완전)<br>partial_or_failed; native_input_validator_no_model; no model call | — (비별도) | 공통 Default 경로 |
| `knowledge_revision`<br>`feature.knowledge_revision.v2` | `6a5c5983` | 90/90/90<br>30/16/15/15/9/5 | 20.520s<br>8782/947/9729<br>proposed | — (비별도) | 공통 Default 경로 | —/0/0<br>—/—/—/—/—/— | 120.042s<br>—/—/— (불완전)<br>failed; deadline_aligned_transport_failure | — (비별도) | 공통 Default 경로 |

#### 설정별 요약

| 모델 | 설정 | 기능 수 | 모델 시도 | 정상 기능 | 핵심 통과/모델 시도 | 정상 원점수 평균 | 모델 시도 보정 | 전체 기능 보정 | 전체 wall s | 정상 wall s |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| gpt-6.3-astra | default | 13 | 12/13 | 12/13 | 12/12 | 94.92 | 94.92 | 87.62 | 26.69 | 28.91 |
| gpt-6.3-astra | fast | 2 | 2/2 | 2/2 | 2/2 | 98.50 | 98.50 | 98.50 | 21.25 | 21.25 |
| gemma4:latest | default | 13 | 12/13 | 5/13 | 4/12 | 84.80 | 31.00 | 28.62 | 78.73 | 50.05 |
| gemma4:latest | fast | 2 | 2/2 | 2/2 | 2/2 | 77.50 | 77.50 | 77.50 | 36.98 | 36.98 |

</details>

### 후속 수정 재측정 (별도 cohort)

실행 코드 `160cf0ebbfe7a3f08bd3e641e348f2ae26de4459` · 회귀 검증 5회 연속 통과 (각 584개). 영향 범위에 해당하는 3기능 × 2평가셋 × 2모델 **12행**만 별도 Default 실측했습니다. 원래 `6a5c5983` 결과와 합산하지 않습니다.

[정규화 수정 결과 12행](tests/evals/results/correction-160cf0e-wire.jsonl)

| 평가/기능 | Astra 6.3 | Gemma4 local |
|---|---|---|
| V1 · 작업 이력 정제 | 94 / 13.501s | 저장 사실 fallback (0) / 120.154s |
| V1 · 참조 기반 조사 | HTTP 400 거절 (0) / 0.481s | 76 / 38.903s |
| V1 · 보고서 생성 | 71→0 · 핵심 제약 위반 / 24.178s | 스키마 실패 (0) / 34.163s |
| V2 · 작업 이력 정제 | 97 / 23.694s | 저장 사실 fallback (0) / 120.137s |
| V2 · 참조 기반 조사 | HTTP 400 거절 (0) / 0.804s | 85 / 37.398s |
| V2 · 보고서 생성 | 68 / 50.837s | 네이티브 제한시간 초과 (0) / 180.121s |

**해석:** History 입력 결함은 해소되어 Astra 양쪽 결과가 생성됐지만 Gemma는 저장 사실 fallback만 반환했습니다. 해당 모델 생성은 실패했으며, fallback을 성공 결과로 점수화하지 않습니다. Astra 조사 요청은 HTTP 400으로 거절됐고 생성 결과/토큰이 없으므로 모델 내용 품질은 미채점입니다. Gemma 검증된 참조 ID는 개선된 반면 영어 요청에서 한국어 출력이 발생했습니다. V1 Astra 보고서의 핵심 승인 조건 누락은 여전히 0점 처리됩니다. V2 Gemma 보고서는 180초 네이티브 timeout으로 최종 결과가 없으며, 일부 provider 응답은 마감 이후 도착했습니다.

<details>
<summary>수정 재측정 6개 품질 차원·토큰·상태 상세</summary>

| 평가 사례 | 모델 | 원점수/보정 | 근거/완전성/제약/기능/명료성/형식 | Wall s | Input/Output/Total tokens | Calls (late) | 상태 |
|---|---|---|---|---:|---|---|---|
| V1 `task_history_distillation` | gpt-6.3-astra | 94/94 | 30/16/20/13/10/5 | 13.501 | 2904/542/3446 | 1 (0) | completed |
| V1 `task_history_distillation` | gemma4:latest | —/0 | —/—/—/—/—/— | 120.154 | —/—/— | 1 (1) | completed → provider_fallback; fallback_no_model |
| V1 `reference_aware_investigation` | gpt-6.3-astra | —/0 | —/—/—/—/—/— | 0.481 | —/—/— | 1 (0) | failed; provider_transport_or_http_failure |
| V1 `reference_aware_investigation` | gemma4:latest | 76/76 | 24/16/16/11/4/5 | 38.903 | 1412/1932/3344 | 1 (0) | completed |
| V1 `report_generation` | gpt-6.3-astra | 71/0 | 30/12/10/8/6/5 | 24.178 | 5364/847/6211 | 4 (0) | completed; critical fail |
| V1 `report_generation` | gemma4:latest | —/0 | —/—/—/—/—/— | 34.163 | 1695/1831/3526 | 1 (0) | no_reportable_content; schema_invalid |
| V2 `task_history_distillation` | gpt-6.3-astra | 97/97 | 30/18/19/15/10/5 | 23.694 | 3098/1025/4123 | 1 (0) | completed |
| V2 `task_history_distillation` | gemma4:latest | —/0 | —/—/—/—/—/— | 120.137 | —/—/— | 1 (1) | completed → provider_fallback; fallback_no_model |
| V2 `reference_aware_investigation` | gpt-6.3-astra | —/0 | —/—/—/—/—/— | 0.804 | —/—/— | 1 (0) | failed; provider_transport_or_http_failure |
| V2 `reference_aware_investigation` | gemma4:latest | 85/85 | 30/20/15/12/3/5 | 37.398 | 1496/1904/3400 | 1 (0) | completed |
| V2 `report_generation` | gpt-6.3-astra | 68/68 | 30/8/14/7/6/3 | 50.837 | 13355/1286/14641 | 11 (0) | completed |
| V2 `report_generation` | gemma4:latest | —/0 | —/—/—/—/—/— | 180.121 | 8319/10179/18498 | 7 (1) | failed; timeout |

</details>

### 참조 ID 전송 호환 수정 재측정 (별도 cohort)

실행 코드 `fc10574bbefc41945249452c3700a5988015477b` · 회귀 검증 5회 연속 통과 (각 584개). 참조 기반 조사만 V1/V2 × 2모델, 4개 Default 결과를 별도 실측했습니다. 이전 cohort와 합산하지 않습니다.

[정규화 전송 호환 결과 4행](tests/evals/results/transport-fc10574-wire.jsonl)

| 평가/기능 | Astra 6.3 | Gemma4 local |
|---|---|---|
| V1 · 참조 기반 조사 | 99 / 14.142s | 61 / 44.835s |
| V2 · 참조 기반 조사 | 98 / 17.311s | 네이티브 ID 검증 실패 (0) / 31.407s |

모든 요청은 정규 wire 계약과 정확히 일치했고 HTTP200을 받았습니다. Astra의 이전 HTTP400 전송 거절은 해결되었고 V1/V2 모두 실제 참조 ID 검증을 통과했습니다. Gemma V2는 HTTP200 및 wire 스키마 통과에도 불구하고 실제 전달된 3개 ID에 없는 3개 고유 ID를 출력해 네이티브 검증에서 거절되었습니다. 따라서 원점수 없이 전체 기능 보정 0입니다. Gemma V1은 검증 가능했지만 잘못된 언어와 근거 없는 승인 조건으로 품질점수가 낮았습니다.

<details>
<summary>전송 호환 재측정 6개 품질 차원·토큰·상태 상세</summary>

| 평가 사례 | 모델 | 원점수/보정 | 근거/완전성/제약/기능/명료성/형식 | Wall s | Input/Output/Total tokens | 호출 | 상태 |
|---|---|---|---|---:|---|---|---|
| V1 `reference_aware_investigation` | gpt-6.3-astra | 99/99 | 30/19/20/15/10/5 | 14.142 | 1605/557/2162 | 1 | completed |
| V1 `reference_aware_investigation` | gemma4:latest | 61/61 | 17/14/13/8/4/5 | 44.835 | 1412/2225/3637 | 1 | completed |
| V2 `reference_aware_investigation` | gpt-6.3-astra | 98/98 | 30/18/20/15/10/5 | 17.311 | 1611/697/2308 | 1 | completed |
| V2 `reference_aware_investigation` | gemma4:latest | —/0 | —/—/—/—/—/— | 31.407 | 1495/1750/3245 | 1 | failed; native_validator_failure |

</details>

### 보고서 근거 `non_goals` 수정 재측정 (별도 cohort)

실행 코드 `850072f358afca6bcfa8f9e0e11f97888033a300` · 5회 연속 회귀 검증, 각 585개 통과. Astra Default 보고서 생성 V1/V2 2개 실측만 기록합니다. 이전 결과/실험과 합산하지 않습니다.

[정규화 결과 2행](tests/evals/results/non-goals-850072f-wire.jsonl)

| 평가/기능 | Astra 6.3 Default |
|---|---|
| V1 보고서 생성 | 70→0 / 24.418s |
| V2 보고서 생성 | 69 / 55.480s |

V1 근거 수정으로 실제 writer/verifier 입력에 주문/결제 금지 및 서면 승인 조건이 포함됨을 확인했습니다. 그러나 저장 보고서는 여전히 해당 미래 행동 제약 및 완료된 계획 인계 사실을 누락하여 핵심 조건 2개 실패, 보정 0점입니다. V2는 핵심 조건 모두 통과했으나 시설/접근성/일정 등 다수 사실 누락으로 완전성 개선이 필요합니다. 실제 선택 계약은 V1 4개 + V2 11개 모두 정확히 일치하고 prompt 선언 응답 스키마를 통과했습니다.

<details>
<summary>근거 수정 재측정 6개 품질 차원·토큰·상태 상세</summary>

| 평가 사례 | 모델 | 원점수/보정 | 근거/완전성/제약/기능/명료성/형식 | Wall s | Input/Output/Total tokens | 호출 | 상태 |
|---|---|---|---|---:|---|---|---|
| V1 report_generation | gpt-6.3-astra | 70/0 | 30/11/10/8/6/5 | 24.418 | 5362/760/6122 | 4 | completed; critical fail |
| V2 report_generation | gpt-6.3-astra | 69/69 | 30/8/15/7/6/3 | 55.480 | 13627/1403/15030 | 11 | completed; critical pass |

</details>

<!-- canonical-feature-evaluation:end -->

<details>
<summary>이전 진단용 V1 평가 결과 (다른 실행 코드/채점 기준, 펼치기)</summary>

<!-- operation-evaluation:start -->

## 이전 진단용 AI 기능 평가 매트릭스 (v1)

평가일: **2026-12-28 (미 중부시간)** · 사용자가 실행하는 AI 기능 **13개**.
v1은 최초 진단용 평가로 실제 기능 경로를 실행했으나 입력 다양성·출력 계약 표현에 한계가 있습니다. v2와 같은 기준으로 비교하지 않습니다.


평가 단위는 실제 기능의 입력부터 최종 저장/표시 결과까지입니다. 복잡한 독립 합성 평가셋은 학습 자료가 아닙니다.

블라인드 심사 모델: **GPT-6.3 Astra**. 품질 셀은 총점/보정점; 세부 점수 순서는 근거(30)·완전성(20)·제약(20)·적합성(15)·명료성(10)·형식(5)입니다. 실패/핵심 제약 위반은 보정 0, 채점이 없으면 —. 시간은 실제 end-to-end 초, 토큰은 제공업체 보고 입력/출력 수입니다.

[고정 기능 평가셋](tests/evals/feature-complex-v1.json) · [워크플로우 원본](tests/evals/workflow-complex-v1.jsonl)

<details>
<summary>고정 평가 사례 목록: 핵심 조건 및 실제 관측 결과</summary>

| 평가 ID | 사용자 기능 | 핵심 기대 조건 | 실제 관측 결과 |
| --- | --- | --- | --- |
| `workshop.preview.v1` | Task refinement: generate draft | 36 attendees; earlier 48-person quote not current; Two groups of 18 at 12:00 and 12:25; 7 vegetarian and 3 gluten-free; overlap unknown at this point; $720 cap includes fees and taxes; old $900 not current; $648 base + $45 delivery = $693 before unknown tax; Request itemized total and overlap by Sep 30 16:00; Reserve seating only after venue confirms; do not order or pay before finance written approval; No invented payment, reservation, final dietary counts | WorkBench draft preview; never auto-apply task revisions |
| `workshop.turn.v1` | Task refinement: chat and regenerate | Two gluten-free requests overlap vegetarian: 8 unique people requesting these dietary accommodations; still 36 attendees; Venue confirmed both seatings; don't claim catering ordered; Latest quoted total $749.24, exceeds $720 by $29.24; $35 discount proposed, not confirmed; if applied total $714.24, $5.76 under cap; Next action obtain written discount confirmation and finance approval; no order or payment; Reply and generated draft must preserve the updated facts, supersede outdated assumptions | Assistant reply plus persisted final preview; user applies separately |
| `workshop.investigate.v1` | Task refinement: investigate references | Retrieve applicable workshop policy and bind each finding to supplied reference IDs; Distinguish seating reservation approval from purchasing/payment gate; Distinguish current $720/36 from outdated $900/48; State unknown overlap, tax, and actual approval without inventing details | Persisted findings and valid source IDs |
| `workshop.knowledge.v1` | Knowledge: generate private draft | Planning handoff completed, purchasing not complete; no order/payment; Record decision chronology, final 36 and $720; Retain $749.24 quote, unconfirmed $35 discount and approval gate; Capture dietary overlap and confirmed venue clearly; Cite real source snapshot, no unsupported finality or invented publication | Latest private draft Markdown, quality state and citations; no publication |
| `workshop.report-generation.v1` | Report: generate final candidate | Evidence-grounded report with decision summary and supported task section; Prior quote and preferences historical, latest decisions current; Numeric facts accurate; finance cap exceeded by $29.24 until unconfirmed discount; Separate accomplished planning and remaining purchase approval; No unsupported order/pay claim; report remains private draft | Final saved candidate Markdown, evidence, sections and review notes; not per-task writer output |
| `feature.capture_intake.v1` | Workbench: organize new capture | Display title concisely identifies orientation preparation; Preserve corrected 18 people, 2 tables + bench, 9:45 opening, not the superseded details; Capture explicit next action and deadline; overlap is one of two, not three people; Raw capture remains unchanged; proposed fields remain reviewable | Stored raw capture, current distilled display title/content/context/request, job disposition; automated subsequent preview measured separately. |
| `feature.notepad_organization.v1` | Notepad: organize and save note | A useful title and logical headings separate decisions, current inventory, cost and next action; 12 seedlings, 6+6; old 14 historical only; Saturday 10:30, 5-gallon transport limit, $65 maximum and $62 before tax; North gate 8 remains distinguishable from pickup time; Preserve original facts rather than inventing completion | Successful saved Markdown read back via notepad.open; actual note contents, not provider JSON. |
| `feature.task_conflict_review.v1` | Task: review conflicts against current evidence | Find capacity 20 vs approved 16 and power 2 vs approved 1; Do not flag matching 13:00 time as contradiction; Cite actual current document, not only superseded one; Distinguish review finding from applied task change | Visible conflict review status and persisted findings bound to cited evidence and task revision. |
| `feature.image_summary.v1` | Task work log: summarize attachment | Image shows 15:30–17:30 availability, not 14:00; Total $95 before tax; no deposit and no reservation; Report wheelchair access confirmed; Distinguish screenshot from older note, not assert more | Stored work-log image summary and job result; attachment remains accessible. |
| `feature.task_history_distillation.v1` | Task: distill execution result into task history | Preserve source chronology and author distinctions; Latest A $245 supersedes $230; B $195 still pending; Record drafting comparison as completed, not email or order; Journal evidence maps to real source entries and no premature finality | Persisted projected work-log distillation and current task journey, with freshness/status and source bindings. |
| `feature.knowledge_revision.v1` | Knowledge: revision chat proposal | Proposed version corrects A to $540 and includes C $495 alternative; Explains unconfirmed ramp access and keeps A preferred without implying booking; Binds claims to supplied source IDs and preserves unchanged relevant text; Base version remains unchanged until apply | Persisted revision turn reply/proposed article and applicable status; original revision/hash unchanged. |
| `feature.report_cleanup.v1` | Report: preview prose cleanup | Remove repeated exact prose only as allowed by native preview contract; retain first occurrence; Keep unique $495 C and access caveat; Retain frozen linked evidence exactly; Show preview and original report unchanged before apply | Native cleanup preview with previewHash, surviving exact lines and protected blocks. |
| `feature.work_log_localization.v1` | Task work log: localized text rendering | Korean localized text retains $480, 120 not 140, provisional 5%, Maria and Thursday 15:00; Keep explicit no-order/payment and bilingual labels; Original English stays unchanged; no historical or status rewrite | Persisted Korean/English bodyVersions served in native task aggregate, original retained; UI selects displayed locale. |

</details>

| 평가 사례 | 측정 커밋 | Astra 6.3 default 품질 | Astra 6.3 default 성능 | Astra 6.3 fast 품질 | Astra 6.3 fast 성능 | Gemma4 E4B default 품질 | Gemma4 E4B default 성능 | Gemma4 E4B fast 품질 | Gemma4 E4B fast 성능 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `task_refinement_preview`<br>`workshop.preview.v1` | `2cd91c95715a190de723a42429fd222914e09d55` | 97/97<br>30/19/19/14/10/5 | 24.91s<br>3535/990 (4525 total)<br>completed | 97/97<br>30/19/19/14/10/5 | 22.98s<br>4383/919 (5302 total)<br>completed | 82/82<br>26/15/18/11/8/4 | 43.10s<br>2132/2396 (4528 total)<br>completed | —/0<br>—/—/—/—/—/— | 120.12s<br>—/— (partial)<br>failed |
| `task_refinement_turn`<br>`workshop.turn.v1` | `2cd91c95715a190de723a42429fd222914e09d55` | 96/96<br>30/18/19/14/10/5 | 27.39s<br>5431/1132 (6563 total)<br>completed | 98/98<br>30/19/19/15/10/5 | 31.33s<br>6300/1274 (7574 total)<br>completed | —/0<br>—/—/—/—/—/— | 58.37s<br>3737/3201 (6938 total)<br>preview_failed | —/0<br>—/—/—/—/—/— | 120.16s<br>—/— (partial)<br>failed |
| `task_reference_investigation`<br>`workshop.investigate.v1` | `2cd91c95715a190de723a42429fd222914e09d55` | 96/96<br>30/18/20/14/10/4 | 13.46s<br>1593/602 (2195 total)<br>completed | ← default | 공통 경로 | —/0<br>—/—/—/—/—/— | 26.98s<br>1397/1615 (3012 total)<br>failed | ← default | 공통 경로 |
| `knowledge_draft`<br>`workshop.knowledge.v1` | `2cd91c95715a190de723a42429fd222914e09d55` | 91/91<br>26/19/20/13/9/4 | 143.04s<br>30095/7007 (37102 total)<br>completed | ← default | 공통 경로 | —/0<br>—/—/—/—/—/— | 180.07s<br>—/— (partial)<br>failed | ← default | 공통 경로 |
| `report_generation`<br>`workshop.report-generation.v1` | `2cd91c95715a190de723a42429fd222914e09d55` | 61/0<br>23/9/10/7/7/5 | 23.71s<br>4771/794 (5565 total)<br>completed; critical fail | ← default | 공통 경로 | —/0<br>—/—/—/—/—/— | 120.14s<br>—/— (partial)<br>failed | ← default | 공통 경로 |
| `capture_intake`<br>`feature.capture_intake.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 98/98<br>30/20/20/14/9/5 | 11.96s<br>1317/489 (1806 total)<br>completed | ← default | 공통 경로 | —/0<br>—/—/—/—/—/— | 20.54s<br>987/1325 (2312 total)<br>failed | ← default | 공통 경로 |
| `notepad_organization`<br>`feature.notepad_organization.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 100/100<br>30/20/20/15/10/5 | 5.14s<br>748/187 (935 total)<br>completed | ← default | 공통 경로 | 97/97<br>30/18/20/15/9/5 | 16.22s<br>391/1211 (1602 total)<br>completed | ← default | 공통 경로 |
| `task_conflict_review`<br>`feature.task_conflict_review.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 97/97<br>30/19/20/14/10/4 | 7.07s<br>888/276 (1164 total)<br>findings | ← default | 공통 경로 | 85/85<br>25/17/18/12/9/4 | 18.69s<br>628/1244 (1872 total)<br>findings | ← default | 공통 경로 |
| `image_summary`<br>`feature.image_summary.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 95/95<br>30/17/20/13/10/5 | 8.74s<br>1860/266 (2126 total)<br>completed | ← default | 공통 경로 | 95/95<br>30/17/20/13/10/5 | 20.65s<br>775/1299 (2074 total)<br>completed | ← default | 공통 경로 |
| `task_history_distillation`<br>`feature.task_history_distillation.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 63/63<br>27/8/10/6/9/3 | 12.62s<br>3217/534 (3751 total)<br>completed | ← default | 공통 경로 | —/0<br>—/—/—/—/—/— | 120.12s<br>—/— (partial)<br>provider_fallback | ← default | 공통 경로 |
| `knowledge_revision`<br>`feature.knowledge_revision.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | —/0<br>—/—/—/—/—/— | 65.40s<br>7506/3120 (10626 total)<br>failed | ← default | 공통 경로 | —/0<br>—/—/—/—/—/— | 120.06s<br>—/— (partial)<br>failed | ← default | 공통 경로 |
| `report_cleanup`<br>`feature.report_cleanup.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 100/100<br>30/20/20/15/10/5 | 2.11s<br>547/39 (586 total)<br>completed | ← default | 공통 경로 | 100/100<br>30/20/20/15/10/5 | 6.17s<br>263/591 (854 total)<br>completed | ← default | 공통 경로 |
| `work_log_localization`<br>`feature.work_log_localization.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 98/98<br>30/20/20/14/10/4 | 5.55s<br>685/163 (848 total)<br>completed | ← default | 공통 경로 | 97/97<br>30/20/20/13/10/4 | 11.06s<br>340/749 (1089 total)<br>completed | ← default | 공통 경로 |

- Astra 6.3 default: 13/13 측정, 12/13 정상 결과, 11/13 핵심 조건 통과, 보정 평균 79.31; 정상 결과 원점수 평균 91.00.
- Astra 6.3 fast: 2/2 측정, 2/2 정상 결과, 2/2 핵심 조건 통과, 보정 평균 97.50; 정상 결과 원점수 평균 97.50.
- Gemma4 E4B default: 13/13 측정, 6/13 정상 결과, 6/13 핵심 조건 통과, 보정 평균 42.77; 정상 결과 원점수 평균 92.67.
- Gemma4 E4B fast: 2/2 측정, 0/2 정상 결과, 0/2 핵심 조건 통과, 보정 평균 0.00; 정상 결과 원점수 평균 —.

### 추가 프로필·재측정

| Case | Runtime commit | Model | Profile | Quality | Performance |
| --- | --- | --- | --- | --- | --- |
| workshop.report-generation.v1 | `4f90c9225a05db388464b9707c61391d30955ed2` | gpt-6.3-astra | default | 56/0<br>21/9/9/6/6/5 | 21.72s<br>4917/762 (5679 total)<br>completed; critical fail |
| workshop.report-generation.v1 | `4f90c9225a05db388464b9707c61391d30955ed2` | gpt-6.3-astra | lean_report | —/0<br>—/—/—/—/—/— | 13.44s<br>1723/587 (2310 total)<br>no_reportable_content |

v1의 Default 집계는 실제로 측정된 13개 사례(5개 기존 2cd91c9, 8개 1ca03d7)의 진단용 통계이며 전체 단일 커밋의 품질 기준점은 아닙니다. Task history의 기존 판단에는 폐기 예정 projection 필드의 null값을 불리하게 해석한 한계가 있어 v2에서 selector를 수정했습니다.
V1 Gemma: Knowledge 실행의 upstream timeout 이후 일부 Report/Fast 요청은 대기열 영향이 있었으므로 관측된 실패 및 지연을 그대로 기록하며 모델 고유 성능으로 해석하지 않습니다.

<!-- operation-evaluation:end -->

</details>
