# LLM Wiki

[English](README.md) | **한국어**

LLM Wiki는 로컬 중심 데스크톱 작업 공간입니다. 생각을 기록하고 태스크로 다듬고, 작업 맥락을 이어가다가 준비된 결과를 휴대 가능한 Markdown으로 발행합니다.

![다른 태스크가 채워진 워크벤치와 도시락 요청 이미지가 첨부된 캡처](docs/features/images/tour-lunch-capture.ko.jpg)

[현재 인터페이스와 화면 캡처](docs/features/visual-guide.ko.md) · [전체 기능 안내](docs/features/README.ko.md) · [제품 원칙](docs/product-spirit.ko.md)

## 스크린샷 한 장에서 주간보고까지

**팀 워크숍 도시락 30개 준비**를 예로 듭니다.
화면은 예시 태스크·Vault 문서·AI 결과를 실제 앱 UI에 표시한 것입니다.

1. **캡처.** 워크벤치에 도시락 요청 스크린샷과 짧은 메모를 붙여넣고 Capture로 저장합니다.
2. **자동 정리와 AI 다듬기.** Capture가 읽기 쉽게 정리되면 AI에게 수량, 두 차례 배송 시간, 식단 요청을 완료 기준에 추가해 달라고 합니다. 제안을 검토하고 작업을 시작합니다.

   ![완료 기준, 다듬기 대화와 작업 시작 버튼이 있는 태스크 초안](docs/features/images/tour-lunch-refine.ko.jpg)
3. **작업 기록.** 행사 담당자가 확인한 배송 일정과 스크린샷을 작업 로그에 직접 남깁니다. 세션에서 Codex로 업체 견적 두 건을 비교하면 같은 태스크에 실행 로그가 연결됩니다. 주문은 하지 않습니다.

   ![직접 기록한 배송 확인과 스크린샷이 있는 작업 로그](docs/features/images/tour-lunch-work.ko.jpg)
4. **태스크 완료.** 검토 탭에 확정된 배송 시간을 적고 태스크를 완료합니다.
5. **Knowledge 아카이빙.** 검토 탭에서 완료 태스크를 바탕으로 비공개 Knowledge 초안을 생성합니다. 어떤 결정을 했는지, Codex가 무엇을 확인했는지, 무엇이 아직 확인되지 않았는지 검토하고 다음 행사에 참고할 글을 발행합니다. **Vault 검색 → 폴더**에서 완료 태스크와 연결된 발행 문서를 엽니다.

   ![배송 결정과 견적 비교 기록, 식단 요청에 대한 추가 근거를 묻는 AI 대화가 담긴 Knowledge 검토 화면](docs/features/images/tour-lunch-archive.ko.jpg)

   ![Vault에서 발행한 도시락 주문 체크리스트를 연 화면](docs/features/images/tour-lunch-vault.ko.jpg)
6. **보고서 생성과 수정.** 보고서에서 완료 태스크를 선택해 주간보고 초안을 만듭니다. 섹션을 직접 수정하거나 AI 정리 제안을 확인한 뒤 저장하고, 최근 보고서에서 다시 엽니다. 비공개 초안은 `Reports/Drafts/`에 저장되며 Knowledge 검색에는 포함되지 않습니다.

   ![생성한 초안을 열고 섹션을 수정하는 보고서 화면](docs/features/images/tour-lunch-edit.ko.jpg)

<details>
<summary>자동 정리, Codex 실행 로그, 작업 완료, 보고서 생성 화면 더 보기</summary>

| 단계 | 앱 화면 |
| --- | --- |
| 원본을 보존하면서 Capture가 정리됩니다. | ![워크벤치에 표시된 자동 정리 결과](docs/features/images/tour-lunch-distill.ko.jpg) |
| Codex 실행 결과가 작업 기록에 남습니다. | ![태스크 작업 로그의 Codex 실행 결과](docs/features/images/tour-lunch-codex.ko.jpg) |
| 완료 전에 최종 근거를 적습니다. | ![최종 근거를 입력한 태스크 검토 화면](docs/features/images/tour-lunch-complete.ko.jpg) |
| 완료 태스크를 골라 주간보고 초안을 생성합니다. | ![보고서 작성 조건과 생성한 초안](docs/features/images/tour-lunch-report.ko.jpg) |

</details>

## 화면별 기능

| 사이드바 | 할 수 있는 일 |
| --- | --- |
| **워크벤치** | 생각을 기록하거나 태스크를 등록합니다. 태스크를 열어 다듬기, 작업 기록, 세션 관리, 완료 검토를 진행합니다. |
| **나침반** | 목표를 설정하고 완료된 태스크 전체를 봅니다. |
| **Vault 검색** | 키워드나 의미로 검색하고, 폴더나 MOC에서 Markdown을 읽습니다. 외부 웹 링크는 시스템 기본 브라우저에서 열립니다. |
| **메모장** | Enter로 메모를 저장하고 커서 위치에 스크린샷을 붙여넣습니다. 최근 메모를 날짜순으로 찾고 수정합니다. |
| **보고서** | 태스크를 고르고 기간과 톤을 지정한 뒤 초안을 검토합니다. |
| **AI 설정** | Vault, AI 제공업체와 모델, 권한 범위를 지정한 채팅 연결을 관리합니다. |

한국어와 영어를 지원합니다. 창이 좁아지면 동일한 탐색 메뉴를 아이콘으로 표시합니다.

## 데스크톱 앱 실행

Node.js 22, 안정 버전 Rust, [Tauri 사전 조건](https://v2.tauri.app/start/prerequisites/)이 필요합니다. 개발 환경에서 실행하려면:

```sh
npm ci
npm run build:desktop
npm run tauri -- dev
```

최초 실행에서는 흰색 소개 화면을 마치거나 건너뛴 뒤 Markdown Vault 폴더를 선택합니다. 개발 실행에서 기존 폴더를 지정하려면 `LLM_WIKI_VAULT`를 설정합니다. **AI 설정**에서 OpenAI 호환 엔드포인트와 모델을 지정하세요. Vault 검색과 수동 작업은 로컬에서 할 수 있고, AI 기능을 쓸 때는 필요한 자료를 설정한 제공업체로 보냅니다.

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

<!-- operation-evaluation:start -->

## AI 기능 평가 매트릭스 (v1)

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
