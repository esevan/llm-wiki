window.fixtureErrors=[];window.addEventListener('error',event=>window.fixtureErrors.push(event.message));window.addEventListener('unhandledrejection',event=>window.fixtureErrors.push(String(event.reason)));
import {flushSync} from 'react-dom';
import panelConfirmation from './lunch-confirmation.png?inline';
const runtime=import.meta.glob('../../../frontend/public/runtime/*.js',{query:'?raw',import:'default',eager:true});
import english from '../../../frontend/public/i18n/en.json';
import korean from '../../../frontend/public/i18n/ko.json';
// Full App and shared styles, with disposable in-memory review data only.
import { createRoot } from 'react-dom/client';
import { App } from '../../../frontend/src/app/App';
import { fixtureWorkspace } from '../../../frontend/src/features/workbench/referencePreviewFixtures';
import type { TaskAggregate } from '../../../frontend/src/types/taskWorkbench';
import '../../../frontend/src/theme/tokens.css';
import '../../../frontend/src/theme/legacy-components.css';
import '../../../frontend/src/theme/refresh.css';
import '../../../frontend/src/theme/conflict-review.css';
const params=new URLSearchParams(location.search);
const en = params.get('lang') === 'en';
const tour=params.get('tour')??'';
document.documentElement.lang = en ? 'en' : 'ko';
const task: TaskAggregate = {id:'layout-review',kind:'task',title:'오프라인 검색에서 정확한 출처 열기',state:'completed',taskRevision:1,detail:'네트워크 없이 저장된 문서와 정확한 버전을 확인합니다.',outcome:'원문과 검색 결과를 대조합니다.',workLog:[],checklist:[],decisions:[],readinessEntries:[],completion:{id:'completed-review',evidence:'임시 문서로 보관된 원문을 확인했습니다.'}};
if(en) Object.assign(task,{title:'Open exact sources offline',detail:'Compare locally saved documents and exact versions without a network connection.',outcome:'Compare the source and search result.'});
const label=(enText:string,koText:string)=>en?enText:koText;
task.workLog=[{id:'demo-log',body:label('Compared the stored source and exact version with the search result. The check used synthetic documents only.','검색 결과와 저장된 출처·정확한 버전을 대조했습니다. 합성 문서만 사용해 확인했습니다.'),createdAt:'2026-10-21T10:00:00Z'}];
task.checklist=[{id:'demo-check',body:label('Open the exact saved source without a network connection','네트워크 없이 정확한 저장 원문 열기'),checked:true}];
const source = {type:'task_distillation',id:'claim',revision:'1',locator:'claims/result',quote:'보관된 문서와 정확한 버전을 확인했습니다.'};
const applicability = {summary:'네트워크 없이 자료를 확인할 때 활용합니다.',representativeQuestions:['보관된 원문이 맞는지 어떻게 확인할까요?'],helpsWith:['로컬 원문 확인'],conditions:['로컬에 해당 버전이 있어야 합니다.'],exclusions:['원격 동기화는 포함하지 않습니다.']};
const bodyMarkdown = '# 오프라인에서 원문 확인하기\n\n'+('검색 결과에 문서 식별자와 버전을 함께 남깁니다. 저장된 원문과 버전을 비교하고, 일치하는 원문이 없으면 확인이 필요하다고 알립니다.\n\n'.repeat(25));
let version = {revision:1,derivationKind:'generated',articleType:'guide',title:task.title,bodyMarkdown,contentHash:'layout-content',generationSnapshotHash:'layout-snapshot',freshness:'current',storedFreshness:'current',qualityState:'valid',modelStatus:'enhanced',modelError:'',createdAt:'2026-10-21T10:00:00Z',applicability,result:{article:{type:'guide',title:task.title,finalOutcomes:[{topicKey:'source',statement:'보관된 문서와 정확한 버전을 확인했습니다.',claimIds:['claim']}],bodyMarkdown,applicability:{...applicability,sourceRefs:[source]},claimBindings:[{claimId:'claim',statement:source.quote,epistemicState:'verified',sourceRefs:[source]}],assumptionBindings:[]},ideas:[],qualityFindings:[]}};
const workspace = fixtureWorkspace(2);
Object.assign(workspace.preview!.current!.fields,{title:task.title,description:task.detail,goal:task.outcome,completionCriteria:['네트워크를 끈 상태에서 원문을 열 수 있다.','같은 제목의 문서도 정확한 버전으로 구별한다.']});
// Localize authored fixture content as well as product chrome.
source.quote=label('The stored document and its exact version were checked.','보관된 문서와 정확한 버전을 확인했습니다.');
Object.assign(applicability,{summary:label('Use when reviewing saved evidence offline.','오프라인에서 저장된 근거를 검토할 때 활용합니다.'),representativeQuestions:[label('How can I verify the saved version?','저장된 버전은 어떻게 확인하나요?')],helpsWith:[label('Local source review','로컬 출처 검토')],conditions:[label('The exact source is saved locally.','정확한 원문이 로컬에 저장되어 있어야 합니다.')],exclusions:[label('Remote synchronization is outside this scope.','원격 동기화는 범위 밖입니다.')]});
version.bodyMarkdown='# '+label('Verify saved sources offline','오프라인에서 저장된 출처 확인')+'\n\n'+source.quote+'\n\n'+label('Compare the document identifier and version before reusing the result. Remote synchronization is outside this check.','결과를 재사용하기 전에 문서 식별자와 버전을 대조합니다. 원격 동기화는 이번 확인 범위 밖입니다.');
Object.assign(version.result.article,{bodyMarkdown:version.bodyMarkdown,applicability:{...applicability,sourceRefs:[source]},finalOutcomes:[{topicKey:'source',statement:source.quote,claimIds:['claim']}],claimBindings:[{claimId:'claim',statement:source.quote,epistemicState:'verified',sourceRefs:[source]}]});
Object.assign(workspace.preview!.current!.fields,{background:label('Saved sources must stay traceable offline.','저장된 출처를 오프라인에서도 추적할 수 있어야 합니다.'),scope:label('Local search and exact source review','로컬 검색과 정확한 출처 검토'),nonGoals:label('Remote synchronization','원격 동기화'),constraints:[label('Keep the document identifier and version.','문서 식별자와 버전을 유지합니다.')],completionCriteria:[label('Open the saved source offline.','저장된 원문을 오프라인에서 엽니다.'),label('Distinguish different versions with the same title.','같은 제목의 서로 다른 버전을 구별합니다.')],initialApproach:[label('Compare a synthetic source and search result.','합성 출처와 검색 결과를 대조합니다.')],assumptions:[]});
for(const ref of workspace.preview!.current!.references){ref.title=label('Saved source policy','저장된 출처 정책');ref.excerpt=source.quote;}
let proposed: typeof version.result | undefined;
const turns:Array<Record<string,unknown>>=[];
const replyText=()=>label('I preserved the exact quote and clarified the offline scope. Review the proposal before applying it.','정확한 인용을 보존하고 오프라인 범위를 명확히 했습니다. 제안을 검토한 뒤 적용하세요.');
const demoPath='Knowledge/Offline sources.md';
const demoNotes=[{id:'memo-one',title:label('December rollout checklist','12월 배포 체크리스트'),createdDate:'2026-12-16'},{id:'memo-two',title:label('Review notes','검토 메모'),createdDate:'2026-12-15'}];
const demoVault={folders:['Knowledge','Knowledge/Notes'],notes:[{path:demoPath,title:label('Offline source review','오프라인 출처 검토'),isMoc:false,modifiedAt:null,managed:false,readable:true}]};
// README tour: all records and provider results are synthetic.
const lunchResult=label('Confirmed: 15 lunches at noon and 15 at 12:30.','도시락 30개 확정: 12시와 12시 30분에 각각 15개.');
const lunchGuide=label('Event lunch ordering checklist','행사 도시락 주문 체크리스트');
const lunchCompletion=label(
  lunchResult+' The organizer approved the split. Codex reported that only quote B covers both times. No order was placed.',
  lunchResult+' 행사 담당자가 분할 배송을 승인했습니다. Codex 견적 비교에서는 B안만 두 차례 배송이 가능했습니다. 실제 주문은 하지 않았습니다.');

if(tour){
  const title=label('Arrange 30 lunch boxes for a team workshop','팀 워크숍 도시락 30개 준비');
  const detail=label('Confirm quantity, delivery times, and dietary needs with the organizer.','행사 담당자와 수량, 배송 시간, 식단 요청을 확인합니다.');
  const outcome=label('Confirm both deliveries before placing the order.','주문 전에 두 차례 배송을 모두 확정합니다.');
  const criteria=[label('Confirm all 30 meals and both delivery times.','총 30개 수량과 두 차례 배송 시간을 확인합니다.'),label('Record dietary requests and organizer approval.','식단 요청과 행사 담당자 승인을 기록합니다.')];
  Object.assign(task,{title,detail,outcome,completion:{id:'completed-review',evidence:lunchCompletion}});
  task.checklist=criteria.map((body,i)=>({id:'lunch-check-'+i,body,checked:true}));
  Object.assign(workspace.preview!.current!.fields,{title,description:detail,goal:outcome,background:label('The team workshop has 30 attendees eating in two groups.','팀 워크숍 참석자 30명이 두 조로 나눠 식사합니다.'),scope:label('Lunch order and delivery','도시락 주문과 배송'),nonGoals:label('Venue and room setup','장소 예약과 행사장 준비'),constraints:[label('Total: 30 lunches. Confirm dietary needs.','도시락 총 30개. 식단 요청 확인.')],completionCriteria:criteria,initialApproach:[label('Confirm the meal schedule, then compare delivery options.','식사 시간을 확인한 뒤 배송 옵션을 비교합니다.')],assumptions:[]});
  for(const ref of workspace.preview!.current!.references){ref.title=label('Workshop lunch request','워크숍 도시락 요청');ref.excerpt=label('30 attendees; check the meal schedule with the organizer.','참석자 30명. 식사 시간은 행사 담당자에게 확인.');}
  const organizerSource = {
    type:'task_work_log',id:'demo-log',revision:'sample-log-hash',locator:'record',
    quote:label('The organizer confirmed two lunch breaks: noon and 12:30. Attached the confirmation.','행사 담당자가 12시와 12시 30분 두 차례 점심 시간을 확인했습니다. 확인 화면을 첨부했습니다.')
  };
  const quoteSource = {
    type:'run_final_report',id:'demo-run',revision:'1',locator:'final_report',
    quote:label('Quote B supports both times. Quote A only offers noon delivery. No order was placed.','B안은 두 차례 배송이 가능하고 A안은 12시 한 차례만 가능합니다. 주문은 하지 않았습니다.')
  };
  const scope = {
    summary:label('Use this when arranging one meal order for groups on different schedules.','한 번의 식사 주문에서 조마다 식사 시간이 다를 때 참고할 수 있습니다.'),
    representativeQuestions:[label('What should I confirm before comparing split-delivery quotes?','분할 배송 견적을 비교하기 전에 무엇을 확인해야 하나요?')],
    helpsWith:[label('Confirming quantities and times for each delivery','배송 회차별 수량과 시간 정리')],
    conditions:[label('The organizer can confirm each group’s schedule.','행사 담당자가 조별 식사 시간을 확정할 수 있어야 합니다.')],
    exclusions:[label('Order placement and actual delivery','실제 주문 및 배송')],
    sourceRefs:[organizerSource,quoteSource],
  };
  // Match the current KnowledgeDraft contract: a first-person account, not
  // a generic checklist. Bind only recorded decisions and reported results.
  const guide=label(
    '## Why I checked the schedule first\n\nI was arranging lunch for 30 people at a team workshop. The organizer approved 15 lunches at noon and 15 at 12:30. I saved the confirmation in the task log so the quantities and times would stay together.\n\n## What the quotes showed\n\nI asked Codex to compare two quotes without ordering. The run reported that quote A could deliver only at noon and quote B could cover both slots. That made B the only workable option on timing. I finished confirming the plan; I did not place an order.\n\n## What I’d reuse\n\nNext time I’d confirm the headcount, dietary requests, and quantities per slot before asking for quotes. Otherwise, a vendor can cover all 30 meals on paper and still miss half the schedule.',
    '## 식사 시간을 먼저 확인한 이유\n\n팀 워크숍 도시락 30개를 준비했다. 행사 담당자가 12시와 12시 30분에 각각 15개씩 받는 안을 승인했다. 수량과 시간이 따로 흩어지지 않도록 확인 화면을 작업 로그에 남겼다.\n\n## 견적을 비교해 보니\n\nCodex에 주문 없이 두 견적을 비교해 달라고 했다. 실행 로그에는 A안은 12시에만, B안은 두 시간 모두 배송할 수 있다고 나왔다. 시간 조건을 충족한 건 B안뿐이었다. 이번에는 배송 계획을 확정하는 데까지 진행했고, 실제 주문은 하지 않았다.\n\n## 다음 행사에 가져갈 것\n\n다음에는 견적을 받기 전에 전체 인원과 식단 요청, 회차별 시간과 수량부터 정리하겠다. 업체가 30개를 준비할 수 있다고 해서 두 조의 식사 시간을 다 맞출 수 있는 건 아니었다.');
  Object.assign(version,{title:lunchGuide,bodyMarkdown:guide,articleType:'concept',applicability:scope,createdAt:'2026-12-18T15:34:00Z'});
  Object.assign(version.result.article,{type:'concept',title:lunchGuide,bodyMarkdown:guide,applicability:scope,
    finalOutcomes:[{topicKey:'delivery-split',statement:lunchResult,claimIds:['delivery-schedule']}],
    claimBindings:[
      {claimId:'delivery-schedule',statement:lunchResult,epistemicState:'reported',sourceRefs:[organizerSource]},
      {claimId:'quote-comparison',statement:quoteSource.quote,epistemicState:'reported',sourceRefs:[quoteSource]},
    ]});

}
const notePath=tour?'Knowledge/Event lunch ordering.md':demoPath;

const shotCanvas=Object.assign(document.createElement('canvas'),{width:640,height:245});
const ctx=shotCanvas.getContext('2d')!;
function drawLunchAttachment(confirmed:boolean){
  ctx.fillStyle='#f6f7fb';ctx.fillRect(0,0,640,245);
  ctx.fillStyle='#fff';ctx.fillRect(16,16,608,213);
  ctx.font='bold 23px sans-serif';ctx.fillStyle='#1f2937';
  ctx.fillText(confirmed?label('Organizer | Delivery confirmed','행사 담당자 | 배송 일정 확인'):label('Workshop chat | Lunch request','워크숍 채팅 | 도시락 요청'),35,58);
  ctx.font='18px sans-serif';
  ctx.fillText(confirmed?label('Group A: 15 meals at 12:00','A조: 12시 도시락 15개'):label('30 lunch boxes for Friday, please.','금요일 도시락 30개 부탁해요.'),35,102);
  ctx.fillText(confirmed?label('Group B: 15 meals at 12:30','B조: 12시 30분 도시락 15개'):label('Can you arrange delivery for lunch?','점심 식사 시간에 맞춰 배송 가능한가요?'),35,138);
  ctx.fillStyle='#16644b';ctx.fillText(confirmed?label('Split delivery approved','두 차례 배송 승인'):label('Please check dietary requests.','식단 요청도 확인해 주세요.'),35,183);
}
const lunchImage=(confirmed:boolean)=>{if(!tour)return '';drawLunchAttachment(confirmed);return shotCanvas.toDataURL('image/png');}; const shotUrl=lunchImage(false); const confirmationUrl=tour==='panel'?panelConfirmation:lunchImage(true);
const note=(path:string,title:string)=>({path,title,isMoc:false,modifiedAt:null,managed:false,readable:true});
const tourNotes=[
  note(notePath,lunchGuide),
  note('Knowledge/Catering contacts.md',label('Catering contacts','도시락 업체 연락처')),
  note('Knowledge/Dietary requests.md',label('Dietary request intake','식단 요청 접수')),
  note('Knowledge/Notes/Review checklist.md',label('Review checklist','검토 체크리스트')),
  note('Projects/Workshop agenda.md',label('Workshop agenda','워크숍 일정')),
  note('Projects/Guest list.md',label('Guest list','참석자 명단')),
  note('Runbooks/Room setup.md',label('Room setup','행사장 준비')),
  note('Runbooks/Delivery handoff.md',label('Delivery handoff','배송 인수 절차')),
  note('Decisions/Lunch timing.md',label('Lunch schedule decision','점심 일정 결정')),
  note('Decisions/Event budget.md',label('Event budget','행사 예산')),
];
const extraTasks=[
  ['in_progress','Confirm room layout','행사장 배치 확인'],
  ['in_progress','Prepare name badges','이름표 준비'],
  ['completed','Send calendar invitations','일정 초대 보내기'],
  ['completed','Check dietary requests','식단 요청 확인'],
  ['on_hold','Choose afternoon snacks','오후 간식 고르기'],
].map(([state,english,korean],i)=>({...task,id:'sample-'+i,state,title:label(english,korean)}));
const raw=label('Arrange 30 lunch boxes for Friday’s workshop. See the request screenshot.','금요일 워크숍 도시락 30개 준비. 요청 화면 참고.');
const organized={kind:'capture',id:'workshop-capture',text:raw,captureDistillation:{
  captureId:'workshop-capture',sourceRevision:'r1',sourceNumber:1,currentRevision:1,contextRevision:0,eligible:true,
  source:{text:raw,images:[]},
  display:{title:task.title,content:task.detail,context:'',explicitRequests:[],locale:en?'en':'ko',revision:1,placeholder:false},
  distillation:{jobId:'demo-capture',logicalOperationId:'demo-capture',status:'completed',executionOutcome:'succeeded',applicationDisposition:'applied',retryAllowed:false,attempt:1,sourceRevision:'r1'}
}};
const logSnapshot={...task.workLog[0],createdAt:'2026-12-18T14:45:00Z',body:label('The organizer confirmed two lunch breaks: noon and 12:30. Attached the confirmation.','행사 담당자가 12시와 12시 30분 두 차례 점심 시간을 확인했습니다. 확인 화면을 첨부했습니다.'),
  attachment:{name:'delivery-confirmation.png',mediaType:'image/png',data:confirmationUrl.split(',')[1]}};
const codexLog: TaskAggregate['workLog'][number]={id:'demo-codex-log',body:label('Compare lunch delivery options with Codex','Codex로 도시락 배송 옵션 비교'),createdAt:'2026-12-18T15:00:00Z',
  distillation:{projectionRevision:1,freshness:'current',result:{
    claims:[
      {id:'compared-quotes',statement:label('Compared two catering quotes.','업체 견적 두 건을 비교했습니다.'),kind:'performed',actor:'ai',epistemicState:'performed',status:'current',sources:[]},
      {id:'compatible-times',statement:label('Quote B can deliver at both requested times.','B안은 요청한 두 시간에 배송이 가능합니다.'),kind:'outcome',actor:'ai',epistemicState:'observed',status:'current',sources:[]}
    ],warnings:[],workLogView:{sections:[{kind:'performed',claimIds:['compared-quotes']},{kind:'outcome',claimIds:['compatible-times']}]}
  }},
  execution:{runId:'demo-run',sessionId:'demo-session',provider:'codex',model:'Codex',status:'succeeded',syncState:'synced',
    instruction:label('Compare two quotes and flag delivery-time conflicts. Do not place an order.','견적 두 건을 비교하고 배송 시간 충돌을 알려주세요. 주문하지는 마세요.'),
    reportExcerpt:label('Quote B supports both times. Quote A only offers noon delivery. No order was placed.','B안은 두 차례 배송이 가능하고 A안은 12시 한 차례만 가능합니다. 주문은 하지 않았습니다.'),
    evidence:[],artifacts:[],limitations:[]}};
if(tour){
  task.workLog=tour==='work'||tour==='panel'?[logSnapshot]:[logSnapshot,codexLog];
  if(tour==='log-markdown'){task.workLog=[{...logSnapshot,attachment:undefined,body:label('## Delivery confirmed\n\n- **12:00:** 15 lunches\n- **12:30:** 15 lunches\n\nBoth time slots approved.','## 배송 일정 확인\n\n- **12:00:** 도시락 15개\n- **12:30:** 도시락 15개\n\n두 회차 모두 승인받았다.'),comments:[{id:'delivery-comment',body:label('**Next:** compare the quotes.','**다음:** 업체 견적 비교하기.'),createdAt:'2026-12-18T15:00:00Z'}]}];}

  if(['refine','work','codex','complete','panel','compact-board','log-markdown'].includes(tour)){
    task.state=tour==='refine'?'task':'in_progress';
    task.completion=undefined;
  }
}
const reportTitle=label('Weekly update: workshop lunch','주간 업무 보고: 워크숍 도시락');
const reportSections=[
  {id:'offline',title:label('Lunch arrangement','도시락 준비 결과'),body:lunchResult,toc:false},
  {id:'next',title:label('Scope','확인 범위'),body:label('Afternoon snacks are a separate order.','오후 간식은 별도 주문입니다.'),toc:false}
];
const reportPath='Reports/Drafts/261218 Weekly update.md';
const report={reportId:'lunch-report',title:reportTitle,stage:'saved',audience:label('Workshop organizer','워크숍 담당자'),createdAt:'2026-12-18T16:00:00Z',
  relativePath:reportPath,fileHash:'synthetic-report',sections:reportSections,
  markdown:'# '+reportTitle+'\n\n'+reportSections.map(x=>'## '+x.title+'\n\n'+x.body).join('\n\n')};

let archivePublished=false;
const lunchRevisionTurn = {
  id:'dietary-evidence',state:'needs_evidence',createdAt:'2026-12-18T15:35:00Z',
  userMessage:label('Can we say the dietary requests were confirmed too?','식단 요청도 확인했다고 적어도 될까?'),
  reply:{id:'dietary-evidence',baseRevision:version.revision,candidate:null,diagnostics:[],
    message:label('The organizer confirmed the delivery times and quantities. I’d leave dietary requests as a check for next time.','담당자 기록에서 확인된 건 배송 시간과 수량이에요. 식단은 다음 행사 때 확인할 항목으로 남기는 게 맞아요.'),
    missingEvidence:[label('A record of the dietary requests received','실제로 접수된 식단 요청 기록')]},
};
const lunchReviewNote={id:'lunch-review-note',knowledgeRevision:version.revision,contentHash:version.contentHash,createdAt:'2026-12-18T15:36:00Z',
  body:label('Keep the 15/15 split as an example, not a rule. The quotes cover timing only; no order was placed.','15개씩 나눈 건 이번 행사 예시로만 남깁니다. 견적은 배송 시간만 비교했고, 주문하지 않았습니다.')};
const wikiSession={id:'wiki-lunch-tour',title:label('Workshop lunch planning','워크숍 도시락 준비'),updatedAt:'2026-12-30T15:00:00Z'};
const selectionChoices=[{id:task.id,title:task.title},{id:extraTasks[0].id,title:extraTasks[0].title}];
const wikiCitation={id:'S1',path:notePath,title:lunchGuide,revision:'layout-content',quote:label('Confirm the delivery schedule before comparing quotes.','견적 비교 전에 배송 시간을 확인합니다.'),images:[]};
const wikiTurn={id:'wiki-lunch-turn',user:label('What should I do next?','다음 할 일 추천해줘.'),createdAt:wikiSession.updatedAt,savedPath:null,result:{answer:label('**Next:** compare the two catering quotes against the two approved delivery slots. [S1]\n\nI prepared the confirmation as a work-log entry for review.','**다음 할 일:** 승인된 두 배송 시간에 맞춰 업체 견적을 비교해. [S1]\n\n확인 내용은 작업로그 제안으로 준비했어.'),citations:[wikiCitation],queries:[label('delivery schedule','배송 일정')],draft:null,graph:{nodes:[{path:notePath,title:lunchGuide}],edges:[]},workLog:{taskId:task.id,taskTitle:task.title,taskRevision:task.taskRevision,body:label('I confirmed 15 lunches at noon and 15 at 12:30.','12시와 12시 30분에 도시락을 각각 15개씩 받기로 확인했다.')},attachments:params.has('files')?[{name:'delivery-confirmation.png',mediaType:'image/png',data:confirmationUrl.split(',')[1]},{name:'quote-notes.txt',mediaType:'text/plain',data:btoa('Compare both delivery times.')}]:[]}};
window.llmWikiApplication = {request: async ({path,method,body:requestBody}) => {
  const input=JSON.parse(requestBody??'{}');
  if(tour==='panel'&&path.startsWith('/wiki/')){
    const body=path==='/wiki/chats'?{sessions:[wikiSession]}:path.startsWith('/wiki/chats?')?{turns:[wikiTurn],selectedTasks:selectionChoices}:path.startsWith('/wiki/tasks?')?{tasks:selectionChoices}:path==='/wiki/selection'?{selectedTasks:selectionChoices.filter(t=>input.taskIds.includes(t.id))}:{};
    return {ok:true,status:200,json:async<T,>()=>body as T,text:async()=>JSON.stringify(body),body:null};
  }
  let mutation:unknown;
  if(path.endsWith('/revision-chat')&&method==='POST'){
    proposed={...version.result,article:{...version.result.article,bodyMarkdown:version.bodyMarkdown+'\n\n'+label('If the saved version is absent, request the missing evidence before reuse.','저장된 버전이 없으면 재사용 전에 누락된 근거를 요청합니다.')}};
    const reply={id:input.operationId,baseRevision:version.revision,message:replyText(),missingEvidence:[],candidate:proposed,qualityState:'valid',diagnostics:[]};
    turns.push({id:input.operationId,userMessage:input.message,reply,state:'proposed',createdAt:'2026-10-21T10:00:00Z'});mutation=reply;
  }else if(path.includes('/revision-chat/')&&path.endsWith('/apply')&&proposed){version={...version,revision:2,bodyMarkdown:proposed.article.bodyMarkdown,result:proposed,contentHash:'layout-content-2'};Object.assign(turns[0],{state:'applied',appliedRevision:2});mutation={draftRevision:2};}
  if(tour==='archive' && method==='POST'){
    if(path==='/knowledge/archive/prepare') mutation={proposalId:'lunch-archive',proposalVersion:1,proposalHash:'lunch-archive-hash',outcome:'ready',state:'review_needed',rationale:label('Publish the reusable ordering checklist.','재사용할 도시락 주문 체크리스트를 발행합니다.'),artifacts:[{documentId:'lunch-checklist',path:notePath,kind:'knowledge',bytes:version.bodyMarkdown}],mocPatches:[],referenceLinks:[]};
    if(path==='/knowledge/archive/publish'){
      archivePublished=true;
      mutation={state:'complete',operationId:'lunch-publication'};
    }
  }
  if(mutation!==undefined)return {ok:true,status:200,json:async <T,>()=>mutation as T,text:async()=>'',body:null};
  const body = path.startsWith('/notepad/notes?') ? {notes:demoNotes,nextCursor:null}
    : path.startsWith('/notepad/note?') ? {...demoNotes[0],text:label('Check rollout scope before release.','배포 전에 적용 범위를 확인합니다.'),hash:'synthetic-memo'}
    : path.startsWith('/reports/list') ? {reports:tour?[report]:[]}
    : tour && (path==='/reports/status'||path==='/reports/generate') ? report
    : path.startsWith('/reports/task-candidates') ? {tasks:tour?[task,...extraTasks].map(t=>({id:t.id,title:t.title,state:t.state,activityAt:'2026-12-18'})):[],nextOffset:null}
    : path==='/vault/browse' ? (tour?{folders:['Knowledge','Knowledge/Notes','Projects','Decisions','Runbooks'],notes:tourNotes}:demoVault)
    : path.startsWith('/knowledge?') ? {path:notePath,markdown:tour==='vault'?version.bodyMarkdown:label('# Offline source review\n\nCompare the saved document and its exact version.','# 오프라인 출처 검토\n\n저장된 문서와 정확한 버전을 대조합니다.'),canonical_locale:en?'en':'ko',served_locale:en?'en':'ko',translated:false,tasks:tour==='vault'?[{id:task.id,title:task.title,state:'completed'}]:undefined}
    : path.startsWith('/settings/locale') ? {locale:en?'en':'ko'} : path==='/i18n/en' ? english : path==='/i18n/ko' ? korean : path==='/provider/config' ? {base_url:'http://127.0.0.1:11434/v1',model:'local-demo',advanced_model:'local-review',api_key_configured:false,advanced_tasks:{},async_worker_count:2,request_timeout_seconds:180} : path==='/settings/vault' ? {path:'synthetic-vault'} : path==='/dashboard' ? {goals:[{title:en?'Keep decisions traceable':'결정의 근거를 보존하기'}],events:[]} : path==='/notifications' ? {notifications:[],unread_count:0} : path==='/jobs' ? {jobs:[{id:'demo-failed',task_kind:'embedding_refresh',entity_type:'vault',entity_id:'demo-vault',status:'failed',result_interface:'none',created_at:'2026-10-21T12:00:00Z',error:{message:en?'Synthetic indexing failure. Retry after checking the local source.':'합성 색인 실패입니다. 로컬 출처를 확인한 뒤 재시도하세요.'}}]} : path==='/transitions' ? {transitions:[]} : path.startsWith('/search?') ? {results:[{path:'knowledge/offline-search.md',title:en?'Verify sources offline':'오프라인 출처 확인',snippet:en?'Compare the saved document and its exact version.':'저장된 문서와 정확한 버전을 대조합니다.'}]} : path === '/workbench' ? {revision:1,activeShortcuts:[],refiningShortcuts:tour==='compact-board'?[{kind:'capture',id:'refining-capture',draftRevision:1}]:[],categories:[{id:'general',label:en?'General':'일반',items:tour?[...(['distill','compact-board'].includes(tour)?[organized]:[]),...(!['capture','distill'].includes(tour)?[task]:[]),...extraTasks,...(tour==='compact-board'?[{...task,id:'prep-task',state:'task',title:label('Confirm delivery contacts','배송 연락처 확정')},{...task,id:'prep-task-2',state:'task',title:label('Prepare materials','자료 준비')},{...task,id:'prep-task-3',state:'task',title:label('Review workshop budget','워크숍 예산 검토')},{kind:'capture',id:'refining-capture',text:label('Plan the agenda and session breaks','워크숍 일정과 휴식 시간 정리')},{kind:'capture',id:'inbox-2',text:label('Check parking guidance','주차 안내 확인')}]:[])]:[task,{...task,id:'active',state:'in_progress',title:en?'Verify offline source links':'오프라인 출처 링크 검증',completion:undefined},{...task,id:'held',state:'on_hold',title:en?'Review export format':'내보내기 형식 검토',completion:undefined}]}]}
    : path.endsWith('/knowledge') ? {taskId:task.id,pointers:{currentPrivateRevision:tour==='complete'?undefined:version.revision,...(archivePublished?{publishedRevision:version.revision,publicationDocumentId:'lunch-checklist',publicationContentHash:version.contentHash,publicationPath:notePath}:{})},versions:tour==='complete'?[]:[version],ideas:[],reviewNotes:tour==='archive'?[lunchReviewNote]:[]}
    : path.endsWith('/revision-chat') ? {baseRevision:version.revision,diagnostics:[],turns:tour==='archive'?[lunchRevisionTurn]:turns} : path.endsWith('/reference-workspace') ? workspace
    : path.endsWith('/refinement') ? {id:'layout-session',subjectKind:'task',subjectId:task.id,draftRevision:1,messages:[{id:'question',role:'user',body:tour?label('Add both delivery times and dietary requests to the checklist.','두 차례 배송 시간과 식단 요청을 체크리스트에 넣어줘.'):label('I want to verify exact sources offline.','인터넷이 끊겨도 검색 결과의 원문을 확인하고 싶어.')},{id:'answer',role:'assistant',body:tour?label('Added 30 meals, both times, and dietary requests.','완료 기준에 30개 수량, 두 차례 배송 시간, 식단 요청을 넣었습니다.'):label('I included document and version checks in the completion criteria.','정확한 문서와 버전 확인을 완료 기준에 넣었습니다.')}]}
    : path.endsWith('/lineage') ? {nodes:[],edges:[],unresolved:[]}
    : path.endsWith('/proposals') ? []
    : tour && path.includes('/work-sessions') ? {sessions:[]}
    : path.startsWith('/tasks/') ? task : {connections:[],sessions:[],items:[],jobs:[]};
  return {ok:true,status:200,json:async <T,>()=>body as T,text:async()=>'',body:null};
}};
flushSync(()=>createRoot(document.getElementById('root')!).render(<App />));
window.llmWikiFormatSystemTime=(value)=>value;
for(const name of ['foundation','jobs','workbench','conflicts','explore','work-tracking','manual','search-settings','solution-work','archive','transitions','completed-workspace']){const script=document.createElement('script');script.textContent=runtime['../../../frontend/public/runtime/'+name+'.js'] as string;document.body.append(script);}
setTimeout(()=>{const view=new URLSearchParams(location.search).get('view');if(view)document.querySelector<HTMLButtonElement>('[data-view="'+view+'"]')?.click();if(view==='ai-setup')setTimeout(()=>{const accentPreview=new URLSearchParams(location.search).get('accentPreview')==='1'; const target=accentPreview?document.querySelector('#provider-model')?.closest('fieldset'):document.querySelector('#provider-url');target?.scrollIntoView({block:'start'});window.scrollBy(0,-70)},250);if(view==='queue')document.querySelector<HTMLButtonElement>('#queue-toggle')?.click();if(view==='search')void(async()=>{(await waitFor('#vault-tab-folders')).click();if(tour==='vault'){const rows=()=>[...document.querySelectorAll<HTMLButtonElement>('[data-control=vault-folder-select]')];await waitFor('[data-control=vault-folder-select]');rows().find(x=>x.textContent?.startsWith('Knowledge'))?.click();await waitFor('[data-control=vault-note-open]');[...document.querySelectorAll<HTMLButtonElement>('[data-control=vault-note-open]')].find(x=>x.textContent?.includes(lunchGuide))?.click();}else{(await waitFor('[data-control=vault-folder-select]')).click();(await waitFor('[data-control=vault-note-open]')).click();}})().catch(e=>window.fixtureErrors.push(String(e)));if(view==='notepad')void waitFor('[data-control=notepad-open]').then(button=>button.click()).catch(e=>window.fixtureErrors.push(String(e)));},1000);

async function waitFor(selector:string){for(let i=0;i<80;i++){const el=document.querySelector<HTMLElement>(selector);if(el)return el;await new Promise(r=>setTimeout(r,50));}throw Error('Capture target missing: '+selector);}
const mode=new URLSearchParams(location.search).get('view');
if (!tour && mode === 'workbench' && new URLSearchParams(location.search).get('accentPreview') === '1') {
  void waitFor('[data-control=task-entry-text]').then(element => {
    const text = label('Check that saved source links still open offline.', '저장한 출처 링크가 오프라인에서도 열리는지 확인.');
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')!.set!.call(element, text);
    element.dispatchEvent(new Event('input', { bubbles: true }));
  }).catch(error => window.fixtureErrors.push(String(error)));
}
if(!tour && ['task','preview','knowledge','knowledge-compare','knowledge-applied'].includes(mode??''))void(async()=>{
 (await waitFor('[data-control="workbench-completed-open"]')).click();
 (await waitFor('[data-control="task-detail-tab-'+(mode==='task'?'work':mode==='preview'?'details':'review')+'"]')).click();
 if(mode?.startsWith('knowledge')){
  const input=await waitFor('[data-control="knowledge-chat-input"]') as HTMLTextAreaElement;
  const message=label('Clarify what to do when the exact saved version is missing, preserving the source quote.','정확한 저장 버전이 없을 때 할 일을 명확히 하고 출처 인용은 보존해 주세요.');
  Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,'value')!.set!.call(input,message);input.dispatchEvent(new Event('input',{bubbles:true}));
  if(mode!=='knowledge'){
   await new Promise(r=>setTimeout(r,100));(await waitFor('[data-control="knowledge-chat-send"]')).click();
   const apply=await waitFor('[data-control="knowledge-chat-apply"]');
   if(mode==='knowledge-applied')apply.click();
  }
 }
 await new Promise(r=>setTimeout(r,200));
 window.workspaceDiagnostics={mode,taskDefinitions:document.querySelectorAll('.task-definition-read').length,previewChat:document.querySelector('.refinement-conversation')?.getBoundingClientRect().width,knowledgeChat:document.querySelector('.knowledge-revision-chat')?.getBoundingClientRect().width};
})().catch(e=>window.fixtureErrors.push(String(e)));

async function showTour(){
  const control=(name:string)=>waitFor('[data-control="'+name+'"]');
  const setText=(node:HTMLElement,value:string)=>{
    const proto=node instanceof HTMLTextAreaElement?HTMLTextAreaElement.prototype:HTMLInputElement.prototype;
    Object.getOwnPropertyDescriptor(proto,'value')!.set!.call(node,value);
    node.dispatchEvent(new Event('input',{bubbles:true}));
  };
  if(tour==='capture'){
    const input=await control('task-entry-text');setText(input,raw);
    const bytes=Uint8Array.from(atob(shotUrl.split(',')[1]),c=>c.charCodeAt(0));
    const data=new DataTransfer();data.items.add(new File([bytes],'lunch-request.png',{type:'image/png'}));
    await new Promise(r=>setTimeout(r,1100));
    setText(input,raw);input.dispatchEvent(new ClipboardEvent('paste',{clipboardData:data,bubbles:true,cancelable:true}));
  }

  if(tour==='compact-board'){
    await waitFor('.workbench-lane');
    await new Promise(r=>setTimeout(r,300));
    document.querySelector('.workbench-board')?.scrollIntoView({block:'start'});
    window.workspaceDiagnostics={mode:'compact-board',app:document.querySelector('.app')?.getBoundingClientRect().toJSON(),lanes:Array.from(document.querySelectorAll<HTMLElement>('.workbench-lane')).map(lane=>{const cards=lane.querySelector<HTMLElement>('.workbench-lane-cards')!;return {id:lane.dataset.lane,y:lane.getBoundingClientRect().y,visible:cards.clientWidth,scrollWidth:cards.scrollWidth,overflowX:getComputedStyle(cards).overflowX};})};
  }
  if(['refine','work','codex','complete','panel','log-markdown'].includes(tour)){
    const card=await waitFor('button[data-entity-id="layout-review"][data-control*="open"]');
    card.click();
    const tab=tour==='refine'?'details':tour==='complete'?'review':'work';
    (await control('task-detail-tab-'+tab)).click();
    if(tour==='complete')setText(await control('task-completion-evidence'),lunchCompletion);
    if(tour==='log-markdown'){await waitFor('[data-control=task-worklog-edit]');if(params.has('edit'))(await control('task-worklog-edit')).click();}
    if(tour==='panel'){(await control('task-wiki-chat')).click();await waitFor('#wiki-ai-side-panel');await waitFor('[data-control=wiki-task-clear]');if(params.has('picker'))(await control('wiki-task-picker')).click();if(params.has('files')){await waitFor('[data-control=wiki-attachment-download]');await new Promise(r=>setTimeout(r,250));document.querySelector<HTMLElement>('.wiki-messages')!.scrollTop=0;}const panel=await waitFor('#wiki-ai-side-panel');window.workspaceDiagnostics={mode:'panel',width:innerWidth,chat:panel.getBoundingClientRect().toJSON(),task:document.querySelector('.task-detail')?.getBoundingClientRect().toJSON(),chips:panel.querySelectorAll('[data-control=wiki-task-clear]').length,actualParent:panel.parentElement?.className,imageDiagnostics:Array.from(document.querySelectorAll<HTMLImageElement>('.wiki-message-attachment img,.work-log-image img')).map(img=>({loaded:img.complete,naturalWidth:img.naturalWidth,naturalHeight:img.naturalHeight,srcLength:img.src.length}))};}
    if(tour==='work'){const shot=await waitFor('.work-log-image');await new Promise(r=>setTimeout(r,180));shot.scrollIntoView({block:'center'});}
    if(tour==='codex'){const details=await waitFor('.work-log-execution');(details as HTMLDetailsElement).open=true;(await waitFor('.work-log-execution-summary')).scrollIntoView({block:'center'});}
  }
  if(tour==='archive'){
    (await control('workbench-completed-open')).click();
    (await control('task-detail-tab-review')).click();
    const publish=await control('knowledge-archive-prepare');
    publish.click();
    await waitFor('.knowledge-publication-state.is-complete');
    await control('knowledge-archive-organize');
    const article=await waitFor('.knowledge-article .knowledge-markdown');
    const reviewNote=await waitFor('.knowledge-review-notes li');
    if(!article.textContent?.includes(label('quote A','A안')) || reviewNote.textContent?.includes(lunchReviewNote.body)!==true) throw new Error('Missing grounded Knowledge review content');
    const reading=await waitFor('.knowledge-reading');
    const controls=await waitFor('.knowledge-controls');
    reading.scrollTop=0;
    controls.scrollTop=0;
    await waitFor('.knowledge-revision-turn');
    const detail=await waitFor('.task-detail');
    detail.scrollTop=0;
  }
  if(tour==='report'){
    await new Promise(r=>setTimeout(r,1200));
    const checkbox=await control('report-task-choose');checkbox.click();
    setText(await control('report-recipient'),report.audience);
    setText(await control('report-tone'),label('Brief, with the result first.','결과부터 간결하게.'));
    (await control('report-generate')).click();
  }
  if(tour==='edit'){
    (await control('report-open')).click();
    (await control('report-edit')).click();
    const field=await control('report-edit-body');
    setText(field,label('Lunch is confirmed: 15 at noon and 15 at 12:30. The organizer approved both times.','도시락 확정: 12시와 12시 30분에 각각 15개. 행사 담당자가 두 차례 배송을 승인했습니다.'));
    field.scrollIntoView({block:'center'});
  }
  await new Promise(r=>setTimeout(r,200));
  window.workspaceDiagnostics={...window.workspaceDiagnostics,tour,title:task.title,archivePublished,reviewArticle:!!document.querySelector('.knowledge-article .knowledge-markdown'),reviewNotes:document.querySelectorAll('.knowledge-review-notes li').length,media:!!document.querySelector('img[src^="data:image/png"]'),vaultSelected:document.querySelector('[data-control=vault-note-open][aria-current]')?.textContent,active:document.querySelector('.view.active')?.id};
}
if(tour && tour!=='distill')void showTour().catch(e=>window.fixtureErrors.push(String(e)));

if(tour==='distill') setTimeout(()=>document.querySelector('article[data-entity-id=workshop-capture]')?.scrollIntoView({block:'center'}),2100);
