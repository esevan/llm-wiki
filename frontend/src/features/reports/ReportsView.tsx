import { useEffect, useRef, useState, useSyncExternalStore, type FormEvent, type ReactNode } from 'react';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import { SystemBrowserLink } from '../../components/SystemBrowserLink';
import { reportClient, ReportClientError, type Block, type Report, type ReportSection, type CleanupPreview, type Task } from '../../services/reportClient';
import { validateReportRequest } from '../../services/reportRequestValidation';
import './reports.css';

type Locale = 'en' | 'ko';
type Range = 'week' | 'month' | 'custom';
type Tone = { name: string; prompt: string };
type TaskBlock = Extract<Block,{type:'task'}>;
type Preset = 'toc'|'summary'|'takeaway'|'tldr';
type Dates = {startDate:string;endDate:string};
type GenerationOperation = {signature:string; value:string; reportId?:string; terminal?:boolean};
const builtInTones: Tone[] = [
  {name: 'Brief executive update', prompt: 'Lead with outcomes. Use short, direct statements and highlight decisions.'},
  {name: 'Technical progress', prompt: 'Describe verified progress and its technical implications clearly. Keep necessary context.'},
];
const i18n = {
  en: {
    title:'Reports',tag:'WIKI WORKSPACE', intro:'Create a brief from selected tasks. Review the draft before sharing it.',
    audience:'Recipient', audienceHint:'e.g. Team lead', tone:'Tone', toneHint:'e.g. Concise and focused on decisions',
    saveTone:'Save tone', nameTone:'Template name', deleteTone:'Delete custom template', template:'Use a tone template', language:'Report language',
    period:'Reporting period', week:'One week', month:'One month', custom:'Custom', from:'Start date', to:'End date',
    tasks:'Select tasks', taskHint:'Search task titles', choose:'All active states', in_progress:'In progress', refining:'Refining', completed:'Completed',
    noTasks:'No matching tasks.', loading:'Loading…', more:'Show more', report:'Report', decision:'Decision', emphasis:'Emphasis (optional)',
    layout:'Adjust layout', addSection:'Add a section', toc:'Table of contents', summary:'Executive summary', takeaway:'Key takeaways', tldr:'TL;DR', blank:'Custom section',
    tocHelp:'Use “Bulleted list”, “Numbered list”, or “Single line”. Other wording uses bullets. The contents always follow the actual report sections.',
    sectionTitle:'Section title', instructions:'Generation instructions', scoped:'Limit to selected tasks (optional)', allScope:'Use all selected tasks', emptyScope:'No tasks remain in this section’s scope.', up:'Move up', down:'Move down', remove:'Remove',
    generate:'Generate and save to Wiki', savedHere:'Saves an unsent Markdown draft in Reports/. The configured Wiki’s sharing rules apply.',
    history:'Recent reports', historySearch:'Search by title or recipient', noReports:'Your generated drafts will appear here.',
    open:'Open report', reuse:'Reuse settings', newReport:'New report', preview:'Report draft', review:'Review note', missing:'No supported content; omitted.', partial:'Unsupported material was omitted.', invalidSection:'An invalid part of this section was omitted.', unknownSection:'An unexpected section was omitted.', emptySection:'No verified content for this section.',
    sources:'Grounding records', noCopy:'No confirmed content to save.', copy:'Copy report', copied:'Copied', retry:'Retry saving without regenerating', retryGeneration:'Retry generation', retrySave:'Retry saving',
    conflict:'The Wiki file is missing or changed externally. It was not overwritten.', error:'Could not complete the report.', generating:'Generating…', phases:{compression:'Compressing long source records…',tasks:'Writing and verifying tasks…',extras:'Writing additional sections…',polish:'Connecting the verified sections…'}, stageNotes:{compression_incomplete:'Some long source text could not be compressed reliably and was not used.',no_collected_evidence:'No usable records were collected for this task.',no_progress_evidence_type:'No work log or completion record was available in the collected evidence.',no_progress_evidence_period:'The collected work logs or completion records fall outside the selected period or have no usable date.',draft_no_claims:'The draft did not propose a reportable claim from the available records.',local_check_no_claims:'None of the proposed statements passed the source, quote, scope or date checks.',verifier_disabled:'The verification agent was disabled by the profile; statements without verification were omitted.',extra_selector_disabled:'The additional section agent was disabled by the profile.',polish_disabled:'The final presentation agent was disabled by the profile.',compact_quote_report:'Exact source quotations were restored from request-scoped IDs.',batch_report:'Task and additional sections were generated together.',batch_report_fallback:'The batch response was incomplete or invalid; the report used the per-task workflow.',writer_grounded_report:'The report uses source-bound statements prepared by the writer; a separate verification agent was not used.',verifier_no_claims:'Evidence verification did not confirm any proposed statement.',extra_no_scoped_claims:'No verified task statements were available in this section’s scope.',extra_no_selected_claims:'The additional section did not select any valid verified statement.',task_draft_failed:'This task section could not be drafted.',task_verification_failed:'This task section could not be verified.',extra_draft_failed:'This additional section could not be drafted.',polish_skipped:'The final presentation pass was skipped.'}, saving:'Saving draft…', queued:'Queued for generation', saved:'Saved to Wiki', failed:'Generation failed', interrupted:'Generation interrupted',
    draftStage:'Draft generation', verificationStage:'Evidence verification', failureReasons:{response_envelope:'The model response could not be read.', missing_content:'The model did not return report content.', oversized_content:'The model response was too large.', content_schema:'The model output was not in the expected format.', section_contract:'The draft contained invalid sections or claim references.', unknown_claim_id:'The verifier referred to a claim outside the allowed evidence.'},
    invalid:'Enter a recipient and tone, select tasks, and check the dates and section instructions.',
    missingTask:'A selected task is unavailable. Refresh the selection and remove unavailable tasks.',
    context:'The report is over the model context limit. Use fewer tasks or shorter instructions.', cancelled:'Generation cancelled.', cancel:'Cancel generation',
    previousTasks:'Tasks from the previous report', previousSettings:'Use previous intent and emphasis',
    previousRange:'Previous custom dates', useDates:'Use these dates', dismissDates:'Keep current dates',
    layoutInvalid:'Enter a title and instructions for this section, or remove it.', settingsLoaded:'Previous settings and selected tasks restored. Review or edit before generating.',
    saveEdits:'Save my edits', copyFallback:'Save a separate copy instead', stale:'That cleanup is no longer current. Preview a new one or save your edits.',
    replaceUnavailable:'This Wiki location does not support safe replacement. Your edits are still here.',
    saveFailed:'Could not save to Wiki. Your edits are still here.', cleanupFailed:'Could not complete AI cleanup. Your edits are still here.',
    savedPeriod:'Saved reporting period', unavailable:'Current status unavailable', copyFailed:'Could not copy the report.', unconfirmed:'Decision item needs confirmation.', layoutChanged:'Custom layout applied.',
    recover:'Edit last saved snapshot as a copy', snapshotOnly:'This is the last snapshot saved by LLM Wiki, not the current Wiki file. You can save a separate copy. AI cleanup and replacing the original are not available.',
    edit:'Edit sections', discard:'Leave edit mode', editSafe:'Save your edits directly, or review AI cleanup before applying it. External changes will not be overwritten.',
    saveCopy:'Save revised copy', removeSection:'Delete section', restore:'Undo delete', cleanup:'Preview AI cleanup', applyCleanup:'Use cleanup', dismissCleanup:'Dismiss', aiDiff:'Suggested changes', unchanged:'No changes suggested', editBefore:'Before', editAfter:'After',
  },
  ko: {
    title:'보고서', tag:'WIKI WORKSPACE', intro:'선택한 태스크로 보고서를 만들고, 공유하기 전에 초안을 검토하세요.',
    audience:'수신자', audienceHint:'예: 팀장', tone:'톤', toneHint:'예: 짧고 명확하게, 결정 사항 중심',
    saveTone:'톤 저장', nameTone:'템플릿 이름', deleteTone:'커스텀 템플릿 삭제', template:'톤 템플릿 선택', language:'보고서 언어',
    period:'보고 기간', week:'일주일', month:'한 달', custom:'직접 지정', from:'시작일', to:'종료일',
    tasks:'태스크 선택', taskHint:'태스크 제목 검색', choose:'모든 상태', in_progress:'진행 중', refining:'정제 중', completed:'완료',
    noTasks:'검색에 맞는 태스크가 없어요.', loading:'불러오는 중…', more:'더 보기', report:'보고', decision:'결정', emphasis:'강조 메시지 (선택)',
    layout:'레이아웃 조정', addSection:'섹션 추가', toc:'목차', summary:'경영진 요약', takeaway:'핵심 요점', tldr:'한 줄 요약', blank:'직접 만들기',
    tocHelp:'“글머리표 목록”, “번호 목록”, “한 줄” 중에서 선택하세요. 다른 문구는 글머리표 목록으로 표시하며, 실제 보고서의 제목과 순서를 따릅니다.',
    sectionTitle:'섹션 제목', instructions:'생성 지시어', scoped:'사용할 태스크 제한 (선택)', allScope:'선택한 태스크 모두 사용', emptyScope:'이 섹션의 범위에 남은 태스크가 없어요.', up:'위로 이동', down:'아래로 이동', remove:'제거',
    generate:'생성 및 Wiki 저장', savedHere:'Reports/에 발송하지 않은 Markdown 초안을 저장합니다. Wiki의 기존 공유 권한이 적용됩니다.',
    history:'최근 보고서', historySearch:'제목 또는 수신자 검색', noReports:'생성한 초안은 여기에 표시됩니다.',
    open:'보고서 열기', reuse:'작성 조건 재사용', newReport:'새 보고서', preview:'보고서 초안', review:'검토 메모', missing:'확인된 본문 근거가 없어 생략했어요.', partial:'확인되지 않은 내용을 생략했어요.', invalidSection:'응답 형식이 맞지 않는 부분은 생략했어요.', unknownSection:'요청하지 않은 섹션은 생략했어요.', emptySection:'이 섹션에 검증된 본문이 없어요.',
    sources:'근거 기록', noCopy:'저장할 수 있는 확인된 내용이 없어요.', copy:'보고서 복사', copied:'복사했어요', retry:'재생성 없이 저장 재시도', retryGeneration:'생성 재시도', retrySave:'저장 재시도',
    conflict:'Wiki 파일이 없거나 외부에서 수정됐어요. 덮어쓰지 않았어요.', error:'보고서를 만들거나 불러오지 못했어요.', generating:'보고서 생성 중…', phases:{compression:'긴 근거 기록을 압축하는 중…',tasks:'태스크 작성 및 검증 중…',extras:'추가 섹션 작성 중…',polish:'검증된 섹션을 연결하는 중…'}, stageNotes:{compression_incomplete:'긴 근거 기록 중 압축 결과를 확인하지 못한 부분은 사용하지 않았어요.',no_collected_evidence:'이 태스크에서 사용할 수 있는 기록을 수집하지 못했어요.',no_progress_evidence_type:'수집된 근거에 작업 로그나 완료 기록이 없어요.',no_progress_evidence_period:'수집된 작업 로그나 완료 기록이 선택한 기간 밖에 있거나 날짜를 확인할 수 없어요.',draft_no_claims:'수집한 기록에서 보고서에 넣을 문장을 초안이 제안하지 않았어요.',local_check_no_claims:'제안한 문장 중 출처·인용·범위·기간 검사를 통과한 문장이 없어요.',verifier_disabled:'프로필에서 검증 Agent를 비활성화하여 별도 검증을 거치지 않은 문장을 제외했어요.',extra_selector_disabled:'프로필에서 추가 섹션 Agent를 비활성화했어요.',polish_disabled:'프로필에서 마지막 표현 정리 Agent를 비활성화했어요.',compact_quote_report:'요청 범위의 인용 ID에서 정확한 근거를 복원했어요.',batch_report:'태스크와 추가 섹션을 한 번에 작성했어요.',batch_report_fallback:'일괄 응답이 불완전하거나 잘못되어 태스크별 작성 방식으로 전환했어요.',writer_grounded_report:'작성 Agent가 출처를 인용한 문장으로 구성했으며 별도 검증 Agent는 사용하지 않았어요.',verifier_no_claims:'별도 근거 검증에서 확인된 문장이 없어요.',extra_no_scoped_claims:'이 추가 섹션의 범위에 검증된 태스크 문장이 없어요.',extra_no_selected_claims:'이 추가 섹션에 쓸 유효한 검증 문장을 선택하지 않았어요.',task_draft_failed:'이 태스크 섹션을 작성하지 못했어요.',task_verification_failed:'이 태스크 섹션을 검증하지 못했어요.',extra_draft_failed:'이 추가 섹션을 작성하지 못했어요.',polish_skipped:'마지막 표현 정리 단계는 건너뛰었어요.'}, saving:'초안 저장 중…', queued:'생성 대기 중', saved:'Wiki에 저장됨', failed:'보고서 생성 실패', interrupted:'보고서 생성 중단됨',
    draftStage:'초안 생성', verificationStage:'근거 검증', failureReasons:{response_envelope:'모델 응답을 읽을 수 없었어요.', missing_content:'모델이 보고서 내용을 반환하지 않았어요.', oversized_content:'모델 응답이 너무 길었어요.', content_schema:'모델 출력이 보고서 형식과 맞지 않았어요.', section_contract:'초안에 유효하지 않은 섹션이나 주장 참조가 있었어요.', unknown_claim_id:'검증 모델이 확인 대상이 아닌 주장을 참조했어요.'},
    invalid:'수신자·톤·태스크를 입력하고 날짜와 섹션 지시어를 확인하세요.',
    missingTask:'선택한 태스크를 불러올 수 없어요. 목록을 확인하고 해당 태스크를 빼 주세요.',
    context:'모델의 입력 한도를 넘었어요. 태스크 수나 지시어를 줄여 주세요.', cancelled:'생성을 취소했어요.', cancel:'생성 취소',
    previousTasks:'이전 보고서의 태스크', previousSettings:'이전 작성 의도와 강조 메시지 가져오기',
    previousRange:'이전 직접 지정 기간', useDates:'이 날짜 사용', dismissDates:'현재 날짜 유지',
    layoutInvalid:'이 섹션의 제목과 생성 지시어를 채우거나 섹션을 제거하세요.', settingsLoaded:'이전 작성 조건과 선택한 태스크를 불러왔어요. 생성 전에 검토하거나 수정할 수 있어요.',
    saveEdits:'내 수정 저장', copyFallback:'별도 사본으로 저장', stale:'현재 편집본과 정리 제안이 달라요. 다시 미리 보거나 내 수정본을 저장하세요.',
    replaceUnavailable:'이 Wiki 위치에서는 안전하게 교체할 수 없어요. 편집 내용은 그대로 남아 있어요.',
    saveFailed:'Wiki에 저장하지 못했어요. 편집 내용은 그대로 남아 있어요.', cleanupFailed:'AI 정리를 완료하지 못했어요. 편집 내용은 그대로 남아 있어요.',
    savedPeriod:'저장된 보고 기간', unavailable:'현재 상태 확인 안 됨', copyFailed:'보고서를 복사하지 못했어요.', unconfirmed:'결정 항목을 확인해야 해요.', layoutChanged:'조정한 레이아웃이 적용돼요.',
    recover:'마지막 저장본을 사본으로 편집', snapshotOnly:'현재 Wiki 파일이 아니라 LLM Wiki가 마지막으로 저장한 내용입니다. 별도 사본만 저장할 수 있고, AI 정리나 원본 덮어쓰기는 지원하지 않아요.',
    edit:'섹션 편집', discard:'편집 끝내기', editSafe:'내 수정본을 바로 저장하거나 AI 정리 결과를 검토한 뒤 적용할 수 있어요. 외부에서 바뀐 파일은 덮어쓰지 않아요.',
    saveCopy:'수정본 사본 저장', removeSection:'섹션 삭제', restore:'삭제 되돌리기', cleanup:'AI 정리 미리보기', applyCleanup:'정리 적용', dismissCleanup:'닫기', aiDiff:'AI가 제안한 변경', unchanged:'변경 제안 없음', editBefore:'이전', editAfter:'이후',
  },
} as const;
const presetInstructions={
  en:{toc:'Bulleted list',summary:'Select up to three claims covering results and decision requests.',takeaway:'Select the two most useful facts.',tldr:'Select one key claim for a one-line takeaway.'},
  ko:{toc:'글머리표 목록',summary:'성과와 결정 요청을 최대 세 항목으로 고르세요.',takeaway:'독자가 기억할 핵심 사실 두 가지를 고르세요.',tldr:'가장 중요한 사실 한 줄을 고르세요.'},
} as const;
function subscribe(onChange: () => void) {
  const observer = new MutationObserver(onChange);
  observer.observe(document.documentElement, { attributes:true, attributeFilter:['lang'] });
  return () => observer.disconnect();
}
const language = ():Locale => document.documentElement.lang.startsWith('ko') ? 'ko' : 'en';
const localDate = (date:Date) => [date.getFullYear(),String(date.getMonth()+1).padStart(2,'0'),String(date.getDate()).padStart(2,'0')].join('-');
const dateRange = (days:number) => {
  const end=new Date();
  const start=new Date(end);
  start.setDate(end.getDate()-days+1);
  return {startDate:localDate(start),endDate:localDate(end)};
};
const reportInFlight = (r:Report|null) => r && ['queued','generating','save_pending'].includes(r.stage);
// The history projection carries the stored report stage and queue status
// separately; combine them without fetching every draft's body.
function historyStage(report:Report):string {
  if(report.stage==='queued'){
    if(report.jobStatus==='running')return 'generating';
    if(report.jobStatus==='failed')return 'generation_failed';
    if(report.jobStatus==='cancelled')return 'cancelled';
  }
  if(report.stage==='save_pending'){
    if(report.jobStatus==='failed')return 'save_failed';
    if(report.jobStatus==='cancelled')return 'cancelled';
  }
  return report.stage;
}
const generationFailed = (report:Report) => ['generation_failed','generation_interrupted'].includes(report.stage);
function stageLabel(stage:string,text:(typeof i18n)[Locale],phase?:Report['generationPhase']):string|undefined {
  switch(stage){
    case 'queued':return text.queued;
    case 'generating':return phase&&Object.hasOwn(text.phases,phase)?text.phases[phase]:text.generating;
    case 'save_pending':return text.saving;
    case 'saved':return text.saved;
    case 'save_failed':return text.saveFailed;
    case 'generation_failed':return text.failed;
    case 'generation_interrupted':return text.interrupted;
    case 'cancelled':return text.cancelled;
    case 'external_conflict':return text.conflict;
    case 'no_reportable_content':return text.noCopy;
  }
}

const id = () => crypto.randomUUID();
function rememberGeneration(recent:GenerationOperation|null,result:Report) {
  if(recent?.reportId===result.reportId&&['generation_failed','generation_interrupted','cancelled','saved','no_reportable_content'].includes(result.stage))recent.terminal=true;
}
const toneStorage = 'llmWiki.report.tones.v1';
function customTones():Tone[] {
  try {
    const value:unknown=JSON.parse(localStorage.getItem(toneStorage)??'[]');
    return Array.isArray(value) ? value.filter((entry):entry is Tone=>typeof entry?.name==='string'&&typeof entry?.prompt==='string').slice(0,30):[];
  } catch { return []; }
}
function ToggleGroup<T extends string>({items,value,set, label}:{
  items:readonly (readonly [T,string])[];value:T;set:(value:T)=>void;label:string;
}) {
  return <div className="report-toggles" role="group" aria-label={label}>{items.map(([key,text])=>
    <button data-control={`report-toggle-${key}`} key={key} type="button" aria-pressed={key===value} onClick={()=>set(key)}>{text}</button>)}</div>;
}

function ReviewNote({note,text,omitted=false}:{note:NonNullable<Report['reviewNotes']>[number];text:(typeof i18n)[Locale];omitted?:boolean}) {
  const reason=Object.hasOwn(text.stageNotes,note.code)?text.stageNotes[note.code as keyof typeof text.stageNotes]:note.code==='decision_confirmation_needed'?text.unconfirmed:note.code==='no_supported_content'?text.missing:
    note.code==='invalid_section_omitted'?text.invalidSection:note.code==='unknown_section_omitted'?text.unknownSection:text.partial;
  return <aside className={omitted?'report-review report-omitted':'report-review'}><strong>{omitted?`${note.title} · ${text.review}`:text.review}</strong><span>{reason}</span></aside>;
}
function ReviewNotesOnly({report,text}:{report:Report;text:(typeof i18n)[Locale]}) {
  return <>{report.reviewNotes?.filter(note=>!report.sections?.some(section=>section.id===note.blockId))
    .map((note,index)=><ReviewNote key={`${note.blockId}-${index}`} note={note} text={text} omitted={!!note.blockId}/>)}</>;
}
function TocPreview({report,sectionId}:{report:Report;sectionId:string}) {
  const block=report.request?.blocks.find((b):b is Extract<Block,{type:'toc'}>=>b.id===sectionId&&b.type==='toc');
  const style=block?.instruction?.trim().replace(/\s+/g,' ').toLowerCase().replace(/[.!?。！？]+$/u,'').trimEnd();
  const sections=report.sections?.filter(section=>!section.toc)??[];
  if(['single line','one line','compact','한 줄','한줄'].includes(style??''))return <p>{sections.map(section=>section.title).join(' · ')}</p>;
  const items=sections.map(section=><li key={section.id}>{section.title}</li>);
  return ['numbered list','numbered','ordered list','번호 목록','번호 매기기'].includes(style??'')?<ol>{items}</ol>:<ul>{items}</ul>;
}
function SectionReview({report, text}:{report:Report;text:(typeof i18n)[Locale]}) {
  const sections=report.sections??[];
  const notes=report.reviewNotes??[];
  const shell=generationFailed(report)||report.stage==='no_reportable_content';
  let taskNumber=0;
  const ordered=(report.request?.blocks??[]).flatMap(block=>{
    if(block.type==='task')taskNumber++;
    const section=sections.find(item=>item.id===block.id);
    const relevant=notes.filter(note=>note.blockId===block.id);
    if(!section&&!shell&&!relevant.length)return [];
    const title=section?.title||relevant.find(note=>note.title)?.title||
      (block.type==='task'?`${report.request?.locale==='ko'?'태스크':'Task'} ${taskNumber}`:block.title);
    return [{id:block.id,title,section,notes:relevant}];
  });
  for(const section of sections)if(!ordered.some(item=>item.id===section.id)){
    ordered.push({id:section.id,title:section.title,section,notes:notes.filter(note=>note.blockId===section.id)});
  }
  for(const note of notes)if(note.blockId&&!ordered.some(item=>item.id===note.blockId)){
    ordered.push({id:note.blockId,title:note.title,section:undefined,notes:notes.filter(item=>item.blockId===note.blockId)});
  }
  const general=notes.filter(note=>!note.blockId);
  if(!ordered.length&&!general.length)return null;
  return <div className="report-paper">
    {general.map((note,i)=><ReviewNote key={i} note={note} text={text}/>)}
    {ordered.map(({id,title,section,notes:adjacent})=><article key={id}>
      <div><h3>{title}</h3>
        {section ? section.toc ? <TocPreview report={report} sectionId={id}/> :
          <ReactMarkdown remarkPlugins={[remarkGfm]} components={{ a: SystemBrowserLink }}>{section.body}</ReactMarkdown> :
          <aside className="report-review report-omitted">{text.emptySection}</aside>}
        {section&&!!report.evidence?.some(e=>e.blockId===id) && <details data-control="report-sources" className="report-evidence"><summary>{text.sources}</summary>
          {report.evidence.filter(e=>e.blockId===id).map(e=><div key={e.claimId}><code>{e.locator}</code><blockquote>{e.quote}</blockquote></div>)}
        </details>}
      </div>
      {!!adjacent.length&&<div>{adjacent.map((note,i)=><ReviewNote key={i} note={note} text={text}/>)}</div>}
    </article>)}
  </div>;
}


function ReportEditor({report,text,onSaved,onClose}:{report:Report;text:(typeof i18n)[Locale];onSaved:(r:Report)=>void;onClose:()=>void}) {
  const [edits,setEdits]=useState(()=>report.sections?.map(section=>({...section,deleted:false}))??[]);
  const [suggestion,setSuggestion]=useState<CleanupPreview|null>(null);
  const [busy,setBusy]=useState(false);
  const [error,setError]=useState('');
  const recovering=report.stage==='external_conflict'&&!!report.copyBaseHash;
  const [needsCopy,setNeedsCopy]=useState(recovering);
  const [saveSource,setSaveSource]=useState<'manual'|'preview'>('manual');
  const pending=useRef(false);
  const attempt=useRef<{signature:string;value:string}|null>(null);
  const sections=edits.filter(s=>!s.deleted).map(({id,title,body,toc})=>({id,title,body,toc}));
  const ready=sections.some(s=>!s.toc&&s.body.trim())&&sections.every(s=>s.title.trim()&&(s.toc||s.body.trim()));
  const change=(id:string,patch:Partial<ReportSection&{deleted:boolean}>)=>{
    setEdits(old=>old.map(s=>s.id===id?{...s,...patch}:s));
    setSuggestion(null);setError('');setSaveSource('manual');
  };
  async function preview(){
    if(recovering||!ready||!report.fileHash||pending.current)return;
    pending.current=true;setBusy(true);setSuggestion(null);setError('');setSaveSource('manual');
    try {
      const result=await reportClient.cleanup(report.reportId,report.fileHash,sections);
      if(!result.previewHash||result.sections.length!==sections.length||
        result.sections.some((row,i)=>row.id!==sections[i].id||row.title!==sections[i].title||row.toc!==sections[i].toc)) {
        setError('cleanup_failed');
      } else setSuggestion(result);
    } catch(e) {
      const code=e instanceof Error?e.message:'cleanup_failed';
      if(code==='external_conflict')setNeedsCopy(true);
      setError(code);
    } finally {pending.current=false;setBusy(false);}
  }
  async function save(source:'manual'|'preview', copy=false){
    if(recovering&&(!copy||source!=='manual'))return;
    const baseHash=copy?(report.fileHash??report.copyBaseHash):report.fileHash;
    if(!ready||!baseHash||pending.current||(source==='preview'&&!suggestion))return;
    pending.current=true;setBusy(true);setError('');setSaveSource(source);
    const payload=source==='preview'&&suggestion?suggestion.sections:sections;
    const previewHash=source==='preview'?suggestion?.previewHash:undefined;
    const signature=JSON.stringify({copy,payload,previewHash});
    const operationId=attempt.current?.signature===signature?attempt.current.value:id();
    attempt.current={signature,value:operationId};
    function failure(code:string) {
      if(code==='external_conflict'||code==='safe_replace_unavailable')setNeedsCopy(true);
      if(code==='stale_cleanup_preview'){setSuggestion(null);setSaveSource('manual');}
      setError(code);
    }
    try {
      const result=await (copy?reportClient.saveCopy:reportClient.applyEdit)(report.reportId,baseHash,payload,operationId,previewHash);
      if(result.stage==='saved')onSaved(result);
      else failure(result.stage);
    } catch(e) {failure(e instanceof Error?e.message:'save_failed');}
    finally {pending.current=false;setBusy(false);}
  }
  const changed=suggestion?.sections.filter(s=>s.body!==sections.find(previous=>previous.id===s.id)?.body)??[];
  const messages:Record<string,string>={external_conflict:text.conflict,safe_replace_unavailable:text.replaceUnavailable,
    stale_cleanup_preview:text.stale,save_failed:text.saveFailed,cleanup_failed:text.cleanupFailed};
  return <div className="report-editor">
    <p>{recovering?text.snapshotOnly:text.editSafe}</p>
    {edits.map(s=><section key={s.id}>
      {s.deleted?<div className="report-reader-actions"><s>{s.title}</s><button data-control="report-restore" type="button" disabled={busy} onClick={()=>change(s.id,{deleted:false})}>{text.restore}</button></div>:
        <>
          <label><span>{text.sectionTitle}</span><input data-control="report-edit-title" maxLength={160} disabled={busy} value={s.title} onChange={e=>change(s.id,{title:e.target.value})}/></label>
          {!s.toc&&<textarea data-control="report-edit-body" aria-label={s.title} rows={4} value={s.body} disabled={busy} onChange={e=>change(s.id,{body:e.target.value})}/>}
          <button data-control="report-delete-section" type="button" disabled={busy} onClick={()=>change(s.id,{deleted:true})}>{text.removeSection}</button>
        </>}
      {report.reviewNotes?.filter(note=>note.blockId===s.id).map((note,i)=><ReviewNote key={i} note={note} text={text}/>)}
    </section>)}
    <ReviewNotesOnly report={report} text={text}/>
    <div className="report-reader-actions">
      {!recovering&&<button data-control="report-cleanup-preview" type="button" disabled={busy||!ready} onClick={()=>void preview()}>{text.cleanup}</button>}
      {!recovering&&<button data-control="report-save-edits" type="button" disabled={busy||!ready} onClick={()=>void save('manual')}>{text.saveEdits}</button>}
      {needsCopy&&<button data-control="report-save-copy" type="button" disabled={busy||!ready} onClick={()=>void save(saveSource,true)}>{text.copyFallback}</button>}
      <button data-control="report-close-editor" type="button" disabled={busy} onClick={onClose}>{text.discard}</button>
    </div>
    {busy&&<p role="status">{text.loading}</p>}
    {error&&<p className="report-error" role="alert">{messages[error]??text.error}</p>}
    {suggestion&&<section aria-label={text.aiDiff}><h3>{text.aiDiff}</h3>
      {!changed.length&&<p>{text.unchanged}</p>}
      {changed.map(s=><div key={s.id} className="report-edit-diff"><strong>{s.title}</strong><div>
        <section><span>{text.editBefore}</span><pre>{sections.find(previous=>previous.id===s.id)?.body}</pre></section>
        <section><span>{text.editAfter}</span><pre>{s.body}</pre></section>
      </div></div>)}
      <div className="report-reader-actions">
        {!!changed.length&&<button data-control="report-apply-cleanup" type="button" disabled={busy} onClick={()=>void save('preview')}>{text.applyCleanup}</button>}
        <button data-control="report-dismiss-cleanup" type="button" disabled={busy} onClick={()=>{setSuggestion(null);setSaveSource('manual');}}>{text.dismissCleanup}</button>
      </div>
    </section>}
  </div>;
}

export function ReportsView({active,requestedReportId,clearRequestedReport}:{active:boolean;requestedReportId?:string;clearRequestedReport?:()=>void}) {
  const ui=useSyncExternalStore(subscribe,language,()=> 'en' as Locale);
  const text=i18n[ui];
  const [locale,setLocale]=useState<Locale>(()=>language());
  const firstOpen=useRef(true);
  useEffect(()=>{if(active&&firstOpen.current){firstOpen.current=false;setLocale(language());}},[active]);
  const [audience,setAudience]=useState('');
  const [tone,setTone]=useState(builtInTones[0].prompt);
  const [tones,setTones]=useState<Tone[]>(customTones);
  const [toneName,setToneName]=useState('');
  const [template,setTemplate]=useState('');
  const [mode,setMode]=useState<Range>('week');
  const [dates,setDates]=useState(()=>dateRange(7));
  const [previousDates,setPreviousDates]=useState<Dates|null>(null);
  const [previous,setPrevious]=useState<Map<string,{block:TaskBlock;title?:string}>>(()=>new Map());
  const [reused,setReused]=useState(false);
  const [query,setQuery]=useState('');
  const [state,setState]=useState('');
  const [tasks,setTasks]=useState<Task[]>([]);
  const [known,setKnown]=useState<Record<string,Task>>({});
  const [next,setNext]=useState<number|null>(null);
  const [taskLoading,setTaskLoading]=useState(false);
  const [blocks,setBlocks]=useState<Block[]>([]);
  const [layout,setLayout]=useState(false);
  const [layoutReordered,setLayoutReordered]=useState(false);
  const [preset,setPreset]=useState('');
  const blockPresets=useRef(new Map<string,Preset>());
  const [historyQuery,setHistoryQuery]=useState('');
  const [history,setHistory]=useState<Report[]>([]);
  const [current,setCurrent]=useState<Report|null>(null);
  const [error,setError]=useState('');
  const [busy,setBusy]=useState(false);
  const [copied,setCopied]=useState(false);
  const [editing,setEditing]=useState(false);
  const [historyTick,setHistoryTick]=useState(0);
  const [missingTaskId,setMissingTaskId]=useState<string|null>(null);
  const revision=useRef(0);
  const taskRevision=useRef(0);
  const pollingRevision=useRef(0);
  const [pollingTick,setPollingTick]=useState(0);
  const creating=useRef(false);
  const operation=useRef<GenerationOperation|null>(null);
  const retryOperations=useRef(new Map<string,string>());
  const [retried,setRetried]=useState<ReadonlySet<string>>(new Set());
  const choices=blocks.filter((b):b is TaskBlock=>b.type==='task');
  const invalidBlocks=blocks.filter(b=>b.type!=='task'&&(!b.title.trim()||(b.type==='extra'&&!b.instruction.trim()))).map(b=>b.id);
  const currentDates=mode==='custom'?dates:dateRange(mode==='week'?7:30);
  const layoutChanged=layoutReordered||blocks.some(b=>b.type!=='task');
  useEffect(()=>{
    if (!active) return;
    let disposed=false;
    const generation=++taskRevision.current;
    const invalidate=()=>{if(taskRevision.current===generation)taskRevision.current++;};
    const timeout=window.setTimeout(()=>{
      setTaskLoading(true);
      void reportClient.tasks(query,state,0).then(data=>{
        if (!disposed&&generation===taskRevision.current) {setTasks(data.tasks);setNext(data.nextOffset);setKnown(old=>({...old,...Object.fromEntries(data.tasks.map(task=>[task.id,task]))}));}
      }).catch(e=>{if(!disposed&&generation===taskRevision.current)setError(String(e.message));}).finally(()=>{if(!disposed&&generation===taskRevision.current)setTaskLoading(false);});
    },150);
    return()=>{disposed=true;invalidate();window.clearTimeout(timeout);};
  },[active,query,state]);
  useEffect(()=>{
    if(!active) return;
    let disposed=false;
    let watching=false;
    let timer:number|undefined;
    const refresh=async()=>{
      try {
        const {reports}=await reportClient.list(historyQuery);
        if(disposed)return;
        const updated=reports.map(r=>({...r,stage:historyStage(r)}));
        setHistory(updated);
        watching=updated.some(reportInFlight);
      }catch(e){
        if(!disposed&&!watching)setError(e instanceof Error?e.message:'unknown');
      }
      if(!disposed&&watching)timer=window.setTimeout(()=>void refresh(),700);
    };
    timer=window.setTimeout(()=>void refresh(),120);
    return()=>{disposed=true;window.clearTimeout(timer);};
  },[active,historyTick,historyQuery]);
  useEffect(()=>{
    if(!active||!requestedReportId||editing||busy) return;
    let disposed=false;const version=++revision.current;
    void reportClient.status(requestedReportId).then(value=>{
      if(!disposed&&version===revision.current){setCurrent(value);rememberGeneration(operation.current,value);setError('');setCopied(false);clearRequestedReport?.();}
    }).catch(e=>{if(!disposed&&version===revision.current){setError(String(e.message));clearRequestedReport?.();}});
    return()=>{disposed=true;};
  },[active,requestedReportId,editing,busy,clearRequestedReport]);
  const diagnostic=current?.stage==='generation_failed'?current.failureDiagnostic:null;
  const failureDetail=diagnostic&&Object.hasOwn(text.failureReasons,diagnostic.reason)
    ? `${diagnostic.stage==='verification'?text.verificationStage:text.draftStage}: ${text.failureReasons[diagnostic.reason]}` : null;
  const reportId=current?.reportId;
  const inFlight=Boolean(reportInFlight(current));
  useEffect(()=>{
    if(!active||!inFlight||!reportId||busy) return;
    let disposed=false;
    const epoch=pollingRevision.current;
    let timer:number|undefined;
    let pending=false;
    let terminal=false;
    const poll=async()=>{
      if(pending||terminal||disposed||epoch!==pollingRevision.current)return;
      window.clearTimeout(timer);
      pending=true;
      try {
        const result=await reportClient.status(reportId);
        if(disposed||epoch!==pollingRevision.current||result.reportId!==reportId)return;
        setCurrent(existing=>existing?.reportId===result.reportId&&reportInFlight(existing)?result:existing);
        if(!reportInFlight(result)){terminal=true;rememberGeneration(operation.current,result);setHistoryTick(v=>v+1);return;}
      } catch(e) {
        if(!disposed&&epoch===pollingRevision.current)setError(e instanceof Error?e.message:'unknown');
      } finally {pending=false;}
      if(!disposed&&epoch===pollingRevision.current)timer=window.setTimeout(()=>void poll(),700);
    };
    const resume=()=>{if(document.visibilityState!=='hidden')void poll();};
    document.addEventListener('visibilitychange',resume);
    void poll();
    return()=>{disposed=true;window.clearTimeout(timer);document.removeEventListener('visibilitychange',resume);};
  },[active,inFlight,reportId,busy,pollingTick]);

  function taskFilters(update:()=>void) {
    taskRevision.current++;setTasks([]);setNext(null);setTaskLoading(true);update();
  }
  function loadMore(){
    if(next===null||taskLoading)return;
    const generation=taskRevision.current,offset=next;
    setNext(null);setTaskLoading(true);
    void reportClient.tasks(query,state,offset).then(data=>{
      if(generation!==taskRevision.current)return;
      setTasks(old=>[...new Map([...old,...data.tasks].map(task=>[task.id,task])).values()]);
      setNext(data.nextOffset);setKnown(old=>({...old,...Object.fromEntries(data.tasks.map(task=>[task.id,task]))}));
    }).catch(e=>{
      if(generation!==taskRevision.current)return;
      setNext(offset);setError(e instanceof Error?e.message:'unknown');
    }).finally(()=>{if(generation===taskRevision.current)setTaskLoading(false);});
  }
  function setRange(range:Range){
    setMode(range);setPreviousDates(null);
    if(range!=='custom')setDates(dateRange(range==='week'?7:30));
  }
  function toggleTask(taskId:string){
    if(taskId===missingTaskId){setMissingTaskId(null);setError('');}
    setBlocks(old=>old.some(b=>b.type==='task'&&b.taskId===taskId)
      ? old.filter(b=>b.type!=='task'||b.taskId!==taskId).map(b=>b.type==='extra'&&b.taskIds?.includes(taskId)?{...b,taskIds:b.taskIds.filter(t=>t!==taskId)}:b)
      : old.filter(b=>b.type==='task').length>=12?old:[...old,{type:'task',id:id(),taskId,intent:'report',emphasis:''}]);
  }
  function replaceBlock(block:Block){setBlocks(old=>old.map(b=>b.id===block.id?block:b));}
  function move(index:number,offset:number){
    setLayoutReordered(true);
    setBlocks(old=>{
      if(!old[index+offset]) return old;
      const values=[...old];
      [values[index],values[index+offset]]=[values[index+offset],values[index]];
      return values;
    });
  }
  function changeOutputLocale(next:Locale){
    if(next===locale)return;
    const provenance=new Map(blockPresets.current);
    setBlocks(old=>old.map(block=>{
      const key=provenance.get(block.id);
      if(!key||block.type==='task')return block;
      const title=block.title===i18n[locale][key]?i18n[next][key]:block.title;
      if(block.type==='toc')return {...block,title,instruction:block.instruction===presetInstructions[locale].toc?presetInstructions[next].toc:block.instruction};
      if(key==='toc')return block;
      const instruction=block.instruction===presetInstructions[locale][key]?presetInstructions[next][key]:block.instruction;
      return {...block,title,instruction};
    }));
    setLocale(next);
  }
  function addSection(key:string){
    if(key==='toc') {
      if(!blocks.some(b=>b.type==='toc')) {
        const blockId=id();
        blockPresets.current.set(blockId,key);
        setBlocks(old=>[...old,{type:'toc',id:blockId,title:i18n[locale][key],instruction:presetInstructions[locale][key]}]);
      }
    } else if(key==='summary'||key==='takeaway'||key==='tldr'||key==='blank') {
      const blockId=id();
      if(key!=='blank')blockPresets.current.set(blockId,key);
      setBlocks(old=>[...old,{type:'extra',id:blockId,title:key==='blank'?'':i18n[locale][key],
        instruction:key==='blank'?'':presetInstructions[locale][key],taskIds:null}]);
    }
    setPreset('');
  }
  function updateTones(nextValue:Tone[]){
    try{localStorage.setItem(toneStorage,JSON.stringify(nextValue));setTones(nextValue);}
    catch{setError('storage');}
  }
  async function submit(event:FormEvent){
    event.preventDefault();
    if(creating.current||busy||inFlight||editing||previousDates)return;
    const {startDate,endDate}=currentDates;
    const input={audience:audience.trim(),tone:tone.trim(),locale,startDate,endDate,
      blocks:blocks.map(block=>block.type==='toc'?{...block,instruction:block.instruction?.trim()||undefined}:block),periodMode:mode};
    const signature=JSON.stringify(input);
    const operationId=operation.current?.signature===signature&&!operation.current.terminal?operation.current.value:id();
    if(!validateReportRequest({...input,operationId})) {
      if(invalidBlocks.length)setLayout(true);
      setError('invalid_input');return;
    }
    creating.current=true;const view=++revision.current;pollingRevision.current++;setBusy(true);setError('');setMissingTaskId(null);setCopied(false);
    operation.current={signature,value:operationId};
    setEditing(false);
    try{
      const report=await reportClient.generate({...input,operationId});
      if(operation.current?.value===operationId)operation.current.reportId=report.reportId;
      rememberGeneration(operation.current,report);
      if(view===revision.current)setCurrent(report);
      setHistoryTick(v=>v+1);
    }catch(e){
      if(e instanceof ReportClientError&&e.message==='missing_task')setMissingTaskId(e.taskId??null);
      setError(e instanceof Error?e.message:'unknown');
    }finally{creating.current=false;setBusy(false);}
  }
  async function open(reportId:string){
    if(busy||editing||creating.current)return;
    const version=++revision.current;setError('');setCopied(false);setEditing(false);
    try{const report=await reportClient.status(reportId);if(version===revision.current){setCurrent(report);rememberGeneration(operation.current,report);}}
    catch(e){if(version===revision.current)setError(e instanceof Error?e.message:'unknown');}
  }
  async function reportAction(reportId:string,action:'retry'|'cancel'){
    if(creating.current||busy)return;
    creating.current=true;pollingRevision.current++;
    const view=++revision.current;
    setBusy(true);setError('');
    try {
      const report=await reportClient[action](reportId);
      rememberGeneration(operation.current,report);
      if(view===revision.current&&report.reportId===reportId)setCurrent(report);
      setHistoryTick(v=>v+1);
    } catch(e) {
      if(view===revision.current)setError(e instanceof Error?e.message:'unknown');
    } finally {
      creating.current=false;setBusy(false);setPollingTick(v=>v+1);
    }
  }
  async function retryFromHistory(reportId:string,kind:'generation'|'save'){
    if(creating.current||busy||editing||inFlight||retried.has(reportId))return;
    creating.current=true;pollingRevision.current++;
    const view=++revision.current;
    setBusy(true);setError('');setCopied(false);setMissingTaskId(null);
    try {
      // The history row can be stale. Verify the durable state before
      // sending any paid generation request or attempting a saved draft.
      const fresh=await reportClient.status(reportId);
      if(fresh.reportId!==reportId)throw new Error('unknown');
      let next=fresh;
      if(kind==='generation'&&generationFailed(fresh)){
        if(!fresh.request)throw new Error('invalid_input');
        const operationId=retryOperations.current.get(reportId)??id();
        retryOperations.current.set(reportId,operationId);
        const input={...fresh.request,operationId};
        if(!validateReportRequest(input))throw new Error('invalid_input');
        next=await reportClient.generate(input);
        if(next.reportId!==operationId)throw new Error('unknown');
        setRetried(previous=>new Set([...previous,reportId]));
      }
      if(kind==='save'&&fresh.canRetrySave&&(fresh.stage==='save_failed'||(fresh.stage==='external_conflict'&&!fresh.copyBaseHash))){
        next=await reportClient.retry(reportId);
        if(next.reportId!==reportId)throw new Error('unknown');
      }
      if(view===revision.current)setCurrent(next);
    }catch(e){
      if(view===revision.current){
        if(e instanceof ReportClientError&&e.message==='missing_task')setMissingTaskId(e.taskId??null);
        setError(e instanceof Error?e.message:'unknown');
      }
    }finally{
      creating.current=false;setBusy(false);setHistoryTick(v=>v+1);setPollingTick(v=>v+1);
    }
  }
  function reuse(report:Report){
    const value=report.request;
    if(!value||creating.current||busy)return;
    setAudience(value.audience);setTone(value.tone);setTemplate('');setLocale(value.locale);setBlocks(value.blocks);
    // Only recognize intact built-in presets; preserve customized title and instructions.
    blockPresets.current.clear();
    for(const block of value.blocks){
      if(block.type==='task')continue;
      const keys = block.type==='toc' ? ['toc'] as const : ['summary','takeaway','tldr'] as const;
      const key=keys.find(p=>block.title===i18n[value.locale][p]&&block.instruction===presetInstructions[value.locale][p]);
      if(key)blockPresets.current.set(block.id,key);
    }
    setPrevious(new Map(value.blocks.filter((b):b is TaskBlock=>b.type==='task').map(block=>[
      block.taskId,{block,title:known[block.taskId]?.title??report.sections?.find(s=>s.id===block.id)?.title??report.reviewNotes?.find(n=>n.blockId===block.id)?.title},
    ])));
    if(value.periodMode==='custom')setPreviousDates({startDate:value.startDate,endDate:value.endDate});
    else {setPreviousDates(null);setRange(value.periodMode==='month'?'month':'week');}
    setError('');setMissingTaskId(null);setReused(true);setLayout(false);setLayoutReordered(false);operation.current=null;
    window.setTimeout(()=>document.getElementById('report-audience')?.focus(),0);
  }
  function taskOptions(b:TaskBlock):ReactNode{
    const prior=previous.get(b.taskId);
    return <div className="report-task-options">
      <ToggleGroup items={[[ 'report',text.report],['decision',text.decision]]} value={b.intent} label={known[b.taskId]?.title??previous.get(b.taskId)?.title??text.tasks}
        set={intent=>replaceBlock({...b,intent})}/>
      {prior&&<button data-control="report-use-previous-task-settings" type="button" onClick={()=>{
        const {intent,emphasis}=prior.block;replaceBlock({...b,intent,emphasis});
      }}>{text.previousSettings}</button>}
      <label><span>{text.emphasis}</span><input data-control="report-emphasis" maxLength={2000} value={b.emphasis} onChange={e=>replaceBlock({...b,emphasis:e.target.value})}/></label>
    </div>;
  }
  const missingTitle=missingTaskId?(known[missingTaskId]?.title??previous.get(missingTaskId)?.title??missingTaskId):undefined;
  const errors:Record<string,string>={invalid_input:text.invalid,missing_task:missingTitle?`${text.missingTask} (${missingTitle})`:text.missingTask,context_limit:text.context,external_conflict:text.conflict,clipboard:text.copyFailed,save_failed:text.saveFailed};
  return <section hidden={!active} className="report-view" aria-label={text.title}>
    <header className="report-header"><span>{text.tag}</span><h1>{text.title}</h1><p>{text.intro}</p></header>
    <div className="report-columns">
      <form className="report-composer" onSubmit={submit}>
        {reused&&<p className="report-meta" role="status">{text.settingsLoaded}</p>}
        <div className="report-fields">
          <label><span>{text.audience}</span><input data-control="report-recipient" id="report-audience" maxLength={160} required value={audience} placeholder={text.audienceHint} onChange={e=>setAudience(e.target.value)}/></label>
          <label><span>{text.language}</span><select data-control="report-language" value={locale} onChange={e=>changeOutputLocale(e.target.value as Locale)}><option value="en">English</option><option value="ko">한국어</option></select></label>
        </div>
        <label><span>{text.tone}</span><input data-control="report-tone" required maxLength={1000} value={tone} onChange={e=>{setTone(e.target.value);setTemplate('');}} placeholder={text.toneHint}/></label>
        <div className="report-tone">
          <select data-control="report-tone-template" aria-label={text.template} value={template} onChange={e=>{
            const selected=e.target.value;setTemplate(selected);const value=[...builtInTones,...tones].find(t=>t.name===selected);if(value)setTone(value.prompt);
          }}><option value="">{text.template}</option>{[...builtInTones,...tones].map((t,index)=><option key={t.name} value={t.name}>{ui==='ko'&&index<2?['간결한 임원 보고','기술 진행 공유'][index]:t.name}</option>)}</select>
          <details data-control="report-tone-tools"><summary>{text.saveTone}</summary><label><span>{text.nameTone}</span><input data-control="report-tone-name" maxLength={80} value={toneName} onChange={e=>setToneName(e.target.value)}/></label>
            <button data-control="report-tone-save" type="button" disabled={!toneName.trim()||!tone.trim()||builtInTones.some(t=>t.name===toneName.trim())}
              onClick={()=>{const name=toneName.trim();updateTones([{name,prompt:tone.trim()},...tones.filter(t=>t.name!==name)].slice(0,30));setTemplate(name);setToneName('');}}>{text.saveTone}</button>
            {tones.some(t=>t.name===template)&&<button data-control="report-tone-delete" type="button" onClick={()=>{updateTones(tones.filter(t=>t.name!==template));setTemplate('');}}>{text.deleteTone}</button>}
          </details>
        </div>
        <div className="report-control"><h2>{text.period}</h2>
          <ToggleGroup items={[[ 'week',text.week],['month',text.month],['custom',text.custom]]} value={mode} set={range=>{setPreviousDates(null);setRange(range);}} label={text.period}/>
          <p className="report-meta">{currentDates.startDate} → {currentDates.endDate}</p>
          {previousDates&&<aside className="report-reuse-range" aria-label={text.previousRange}>
            <p className="report-meta">{text.previousRange}: {previousDates.startDate} → {previousDates.endDate}</p>
            <div className="report-reader-actions">
              <button data-control="report-use-previous-dates" type="button" onClick={()=>{setMode('custom');setDates(previousDates);setPreviousDates(null);}}>{text.useDates}</button>
              <button data-control="report-dismiss-previous-dates" type="button" onClick={()=>setPreviousDates(null)}>{text.dismissDates}</button>
            </div>
          </aside>}
          {mode==='custom'&&<div className="report-fields">
            <label><span>{text.from}</span><input data-control="report-start" required type="date" value={dates.startDate} onChange={e=>setDates({...dates,startDate:e.target.value})}/></label>
            <label><span>{text.to}</span><input data-control="report-end" required type="date" min={dates.startDate} value={dates.endDate} onChange={e=>setDates({...dates,endDate:e.target.value})}/></label>
          </div>}
        </div>
        <div className="report-control"><h2>{text.tasks} <small>{choices.length}/12</small></h2>
          <div className="report-fields">
            <input data-control="report-task-query" aria-label={text.taskHint} placeholder={text.taskHint} value={query} onChange={e=>{const value=e.target.value;taskFilters(()=>setQuery(value));}}/>
            <select data-control="report-task-state" aria-label={text.choose} value={state} onChange={e=>{const value=e.target.value;taskFilters(()=>setState(value));}}>
              <option value="">{text.choose}</option><option value="in_progress">{text.in_progress}</option><option value="refining">{text.refining}</option><option value="completed">{text.completed}</option></select>
          </div>
          <div className="report-task-pool">
            {taskLoading&&<p role="status">{text.loading}</p>}
            {!taskLoading&&!tasks.length&&!choices.length&&!previous.size&&<p>{text.noTasks}</p>}
            {[...new Set([...previous.keys(),...choices.map(b=>b.taskId),...tasks.map(task=>task.id)])].map(taskId=>{
              const task=known[taskId],prior=previous.get(taskId);
              const value=choices.find(b=>b.taskId===taskId);
              return <div key={taskId} className="report-task">
                <label><input data-control="report-task-choose" type="checkbox" checked={!!value} disabled={!value&&choices.length>=12} onChange={()=>toggleTask(taskId)}/>
                  <strong>{task?.title??prior?.title??taskId}</strong><span>{taskId===missingTaskId?text.unavailable:prior?text.previousTasks:task?text[task.state]:text.unavailable}</span>
                </label>
                {value&&taskOptions(value)}
              </div>;
            })}
          </div>
          {next!==null&&<button data-control="report-tasks-more" type="button" disabled={taskLoading} onClick={loadMore}>{text.more}</button>}
        </div>
        <details data-control="report-layout" className="report-layout" open={layout} onToggle={e=>setLayout(e.currentTarget.open)}>
          <summary>{text.layout} {blocks.some(b=>b.type!=='task')&&<small>· {blocks.length}</small>}</summary>
          {layout&&<><ol>{blocks.map((b,index)=><li key={b.id}>
            <div className="report-layout-row"><strong>{b.type==='task'?(known[b.taskId]?.title??previous.get(b.taskId)?.title??b.taskId):(b.title||text.blank)}</strong>
              <button data-control="report-move-up" type="button" disabled={index===0} aria-label={text.up} onClick={()=>move(index,-1)}>↑</button>
              <button data-control="report-move-down" type="button" disabled={index===blocks.length-1} aria-label={text.down} onClick={()=>move(index,1)}>↓</button>
              <button data-control="report-remove-block" type="button" onClick={()=>b.type==='task'?toggleTask(b.taskId):setBlocks(old=>old.filter(item=>item.id!==b.id))}>{text.remove}</button>
            </div>
            {invalidBlocks.includes(b.id)&&error==='invalid_input'&&<p className="report-error">{text.layoutInvalid}</p>}
            {b.type==='task'?taskOptions(b):<details data-control="report-block-options">
              <summary>{text.sectionTitle} / {text.instructions}</summary>
              <label><span>{text.sectionTitle}</span><input data-control="report-block-title" maxLength={160} value={b.title} onChange={e=>replaceBlock({...b,title:e.target.value})}/></label>
              <label><span>{text.instructions}</span><textarea data-control="report-block-instruction" rows={2} maxLength={b.type==='toc'?1000:2000}
                value={b.instruction??''} onChange={e=>replaceBlock({...b,instruction:e.target.value})}/></label>
              {b.type==='toc'&&<p className="report-meta">{text.tocHelp}</p>}
              {b.type==='extra'&&(choices.length>1||b.taskIds!==null)&&<fieldset className="report-scopes"><legend>{text.scoped}</legend>{choices.map(task=><label key={task.id}>
                  <input data-control="report-block-task-scope" type="checkbox" checked={b.taskIds?.includes(task.taskId)??false} onChange={e=>{const changed=e.target.checked?[...(b.taskIds??[]),task.taskId]:(b.taskIds??[]).filter(t=>t!==task.taskId);replaceBlock({...b,taskIds:changed});}}/>
                  {known[task.taskId]?.title??previous.get(task.taskId)?.title??task.taskId}</label>)}
                  {b.taskIds?.length===0&&<p className="report-meta">{text.emptyScope}</p>}
                  {b.taskIds!==null&&<button data-control="report-block-reset-scope" type="button" onClick={()=>replaceBlock({...b,taskIds:null})}>{text.allScope}</button>}
                </fieldset>}
            </details>}
          </li>)}</ol>
          <select data-control="report-add-block" aria-label={text.addSection} value={preset} onChange={e=>{setPreset(e.target.value);addSection(e.target.value);}}>
            <option value="">{text.addSection}</option><option value="toc" disabled={blocks.some(b=>b.type==='toc')}>{text.toc}</option>
            <option value="summary">{text.summary}</option><option value="takeaway">{text.takeaway}</option><option value="tldr">{text.tldr}</option><option value="blank">{text.blank}</option>
          </select></>}
        </details>
        <footer><p>{text.savedHere}{layoutChanged&&<><br/>{text.layoutChanged}</>}</p><button data-control="report-generate" type="submit" className="report-primary" disabled={editing||busy||inFlight||!choices.length||!!previousDates}>{text.generate}</button></footer>
        {error&&<p className="report-error" role="alert">{errors[error]??text.error}</p>}
      </form>
      <div className="report-side">
        <section className="report-history" aria-label={text.history}>
          <h2>{text.history}</h2><input data-control="report-history-query" aria-label={text.historySearch} placeholder={text.historySearch} value={historyQuery} onChange={e=>setHistoryQuery(e.target.value)}/>
          {!history.length&&<p>{text.noReports}</p>}
          <ul>{history.map(r=><li key={r.reportId}>
            <button data-control="report-open" type="button" disabled={editing||busy} onClick={()=>void open(r.reportId)} aria-current={current?.reportId===r.reportId?'true':undefined}>
              <strong>{r.title||r.audience}</strong><span>{r.title?r.audience:r.createdAt}</span>
              {stageLabel(r.stage,text,r.generationPhase)&&<span>{stageLabel(r.stage,text,r.generationPhase)}</span>}
            </button>
            {generationFailed(r)&&!retried.has(r.reportId)&&<button data-control="report-history-retry-generation" data-entity-id={r.reportId}
              type="button" disabled={editing||busy||inFlight} onClick={()=>void retryFromHistory(r.reportId,'generation')}>{text.retryGeneration}</button>}
            {(r.stage==='save_failed'||(r.stage==='external_conflict'&&r.jobStatus==='failed'))&&<button data-control="report-history-retry-save" data-entity-id={r.reportId}
              type="button" disabled={editing||busy||inFlight} onClick={()=>void retryFromHistory(r.reportId,'save')}>{text.retrySave}</button>}
          </li>)}</ul>
        </section>
        {current&&<section className="report-reader" aria-label={text.preview} data-report-id={current.reportId} data-report-stage={current.stage}>
          <header><span>{text.preview}</span><h2>{current.title||current.audience}</h2>
            {current.request&&<p className="report-meta">{text.savedPeriod}: {current.request.startDate} → {current.request.endDate}</p>}
            {current.relativePath&&<code>{current.relativePath}</code>}
          </header>
          {(inFlight||current.stage==='saved')&&<p role="status">{stageLabel(current.stage,text,current.generationPhase)}</p>}
          {inFlight&&<button data-control="report-cancel" type="button" disabled={busy} onClick={()=>void reportAction(current.reportId,'cancel')}>{text.cancel}</button>}
          {current.stage==='no_reportable_content'&&<p role="status">{text.noCopy}</p>}
          {current.stage==='external_conflict'&&<p role="alert">{text.conflict}</p>}
          {['generation_failed','generation_interrupted','save_failed','cancelled'].includes(current.stage)&&
            <p role="alert">{stageLabel(current.stage,text,current.generationPhase)}{failureDetail&&<> <span>{failureDetail}</span></>}</p>}
          {current.canRetrySave&&<button data-control="report-retry-save" type="button" disabled={busy} onClick={()=>void reportAction(current.reportId,'retry')}>{text.retry}</button>}
          {editing ? <ReportEditor key={current.reportId} report={current} text={text}
            onSaved={copy=>{setCurrent(copy);setEditing(false);setHistoryTick(v=>v+1);}}
            onClose={()=>setEditing(false)}/> : current.stage==='external_conflict'?null:<SectionReview report={current} text={text}/>}
          <div className="report-reader-actions">
            {current.stage==='saved'&&current.fileHash&&!!current.sections?.length&&!editing&&<button data-control="report-edit" type="button" disabled={busy} onClick={()=>{revision.current++;setEditing(true);}}>{text.edit}</button>}
            {current.stage==='external_conflict'&&current.copyBaseHash&&!!current.sections?.length&&!editing&&
              <button data-control="report-recover-snapshot" type="button" disabled={busy} onClick={()=>{revision.current++;setEditing(true);}}>{text.recover}</button>}
            {current.markdown&&!editing&&<button data-control="report-copy" type="button" onClick={()=>{
              const view=revision.current;
              if(!navigator.clipboard){setError('clipboard');return;}
              void navigator.clipboard.writeText(current.markdown?.replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n\s*/,'')??'').then(()=>{if(view===revision.current)setCopied(true);}).catch(()=>{if(view===revision.current)setError('clipboard');});
            }}>{copied?text.copied:text.copy}</button>}
            {current.request&&!inFlight&&!editing&&<button data-control="report-reuse" type="button" onClick={()=>reuse(current)}>{text.reuse}</button>}
          </div>
        </section>}
      </div>
    </div>
  </section>;
}
