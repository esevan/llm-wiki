import {useCallback,useEffect,useLayoutEffect,useRef,useState,useSyncExternalStore} from 'react';
import {createPortal} from 'react-dom';
import {useModalInteraction} from '../workbench/useModalInteraction';
import {SearchView,type VaultBrowseTab} from '../search/SearchView';
import {VaultMarkdown} from '../search/VaultMarkdown';
import {vaultClient,type VaultDocument,type VaultNote} from '../search/vaultClient';
import {useVaultText} from '../search/vaultText';
import {AIContent} from '../../components/AIContent';
import {wikiClient,type WikiDraft,type WikiGraph,type WikiSession,type WikiTurn,type WikiProgress,type WikiSearchScope,type WikiOpenTarget,type WikiScreenContext,type WikiAttachment,type WikiTaskChoice} from './wikiClient';
import './wiki.css';

type Mode='ask'|'add';
const copy = {
 ko:{chat:'AI 대화',search:'검색',moc:'MOC',folders:'폴더',history:'대화 기록',newChat:'+ 새 대화',empty:'Wiki와 대화해 보세요',hint:'이전 결정이나 기록을 질문하고 새로 발견한 지식을 연결하세요.',placeholder:'Wiki에 질문하거나 생각을 남겨보세요…',add:'+ 지식 추가',ask:'내 Wiki에서 검색',send:'보내기',busy:'질문을 분석하고 Wiki에서 근거를 찾는 중…',loading:'대화 불러오는 중…',refs:'참조 문서',graph:'지식 그래프',near:'현재 답변의 문서 관계',expand:'확대 보기',collapse:'축소',cited:'인용 문서',neighbor:'연결 문서',edge:'실제 연결',selected:'선택한 문서',close:'닫기',open:'원문 읽기',original:'원문 · 읽기 전용',changed:'원문이 갱신되었습니다. 아래 인용은 답변 당시 기록입니다.',query:'검색 키워드',nothing:'참조 문서가 여기에 표시됩니다.',proposal:'신규 지식 · 저장 전 미리보기',links:'연결할 기존 문서',noLinks:'연결할 문서 없이 새 지식으로 추가',preserve:'새 Markdown 문서 생성 · 기존 원문 수정 없음',edit:'내용 수정',save:'Wiki에 추가',saved:'Wiki에 추가됨',saving:'저장 중…',indexWarning:'문서는 저장됐지만 검색 인덱스 갱신에 실패했습니다. AI 설정에서 다시 인덱싱하세요.',retry:'다시 시도',error:'요청을 완료하지 못했습니다.',unavailable:'문서를 읽을 수 없습니다.',newTitle:'새 대화',pending:'추가 예정',citation:'답변 당시 인용',showGraph:'그래프 / 참조 문서',hideGraph:'대화로 돌아가기',noHistory:'아직 대화가 없습니다.',reasoning:'질문 분석 및 답변 준비',searching:'Vault 의미 검색 중',reading:'원문 읽는 중',image:'이미지 확인 중',found:'문서 발견',returning:'근거를 바탕으로 답변 생성',finalizing:'인용 확인 중',activity:'작업 이력 조회 중',activityFound:'개 활동 조회',event:'작업 기록',modified:'파일 수정',created:'파일 생성',declaredDate:'문서 날짜',searchScope:'검색 범위',wikiScope:'Wiki 검색',taskScope:'Task 검색',taskSearching:'태스크 검색 중',copyAnswer:'답변 복사',copied:'복사됨',copyFailed:'복사 실패'},
 en:{chat:'AI chat',search:'Search',moc:'MOC',folders:'Folders',history:'History',newChat:'+ New chat',empty:'Talk to your Wiki',hint:'Ask about past decisions and add new discoveries as connected notes.',placeholder:'Ask your Wiki or add a thought…',add:'+ Add knowledge',ask:'Search my Wiki',send:'Send',busy:'Analyzing the question and retrieving Wiki evidence…',loading:'Loading conversations…',refs:'References',graph:'Knowledge graph',near:'Document links for this answer',expand:'Expand graph',collapse:'Collapse',cited:'Cited',neighbor:'Connected',edge:'Actual link',selected:'Selected document',close:'Close',open:'Read source',original:'Original · read only',changed:'The source changed. The quotation below is the recorded citation from this answer.',query:'Search keywords',nothing:'Referenced documents will appear here.',proposal:'New knowledge · preview',links:'Related documents',noLinks:'Add independently without related documents',preserve:'Create one Markdown note · never modify originals',edit:'Edit content',save:'Add to Wiki',saved:'Added to Wiki',saving:'Saving…',indexWarning:'Note saved, but indexing failed. Re-index in AI setup.',retry:'Retry',error:'The request failed.',unavailable:'Could not read the source.',newTitle:'New chat',pending:'Proposed',citation:'Recorded quotation',showGraph:'Graph / sources',hideGraph:'Back to chat',noHistory:'No conversations yet.',reasoning:'Analyzing the question',searching:'Searching the Vault',reading:'Reading the source',image:'Inspecting the image',found:'documents found',returning:'Synthesizing the evidence',finalizing:'Validating citations',activity:'Retrieving work activity',activityFound:'activity records retrieved',event:'Work activity',modified:'File modified',created:'File created',declaredDate:'Document date',searchScope:'Search scope',wikiScope:'Wiki search',taskScope:'Task search',taskSearching:'Searching tasks',copyAnswer:'Copy answer',copied:'Copied',copyFailed:'Copy failed'},
} as const;
type Text=typeof copy.ko|typeof copy.en;
const subscribe=(changed:()=>void)=>{const observer=new MutationObserver(changed);observer.observe(document.documentElement,{attributes:true,attributeFilter:['lang']});return()=>observer.disconnect();};
function useCopy(){return copy[useSyncExternalStore<'ko'|'en'>(subscribe,()=>globalThis.document.documentElement.lang.startsWith('ko')?'ko':'en',()=> 'en')];}

export function WikiView({active,popup=false,screenContext,expandRevision=0,onClosePopup,onExpandPopup}:{active:boolean;popup?:boolean;screenContext?:WikiScreenContext;expandRevision?:number;onClosePopup?:()=>void;onExpandPopup?:()=>void}){
  const host=useRef<HTMLDivElement>(null);
  const [surface]=useState(()=>document.createElement("div"));
  const trigger=useRef<HTMLElement|null>(null);
  const restoreFocus=useRef(false);
  useLayoutEffect(()=>{
    if(popup){
      trigger.current=document.activeElement instanceof HTMLElement?document.activeElement:null;
      surface.className="wiki-view wiki-side-panel";
      surface.id="wiki-ai-side-panel";
      surface.setAttribute("role","complementary");
      surface.setAttribute("aria-label","Wiki AI");
      // Only Task detail owns a dock. If the Task unmounts, park the
      // shared conversation in its hidden Wiki host until the shell closes it.
      const place=()=>{
        const parent=Array.from(document.querySelectorAll('[data-task-detail-modal="true"]')).at(-1)??host.current;
        if(parent&&surface.parentElement!==parent)parent.append(surface);
      };
      place();
      const observer=new MutationObserver(place);
      observer.observe(document.body,{childList:true});
      const focus=requestAnimationFrame(()=>surface.querySelector<HTMLElement>('textarea')?.focus({preventScroll:true}));
      return()=>{
        restoreFocus.current=surface.contains(document.activeElement);
        cancelAnimationFrame(focus);observer.disconnect();surface.remove();
      };
    }
    surface.className="wiki-chat-surface";
    surface.removeAttribute("role");surface.removeAttribute("aria-label");surface.removeAttribute("id");
    host.current?.append(surface);
    if(restoreFocus.current){
      const element=trigger.current;restoreFocus.current=false;trigger.current=null;
      requestAnimationFrame(()=>{
        const target=element?.isConnected&&!element.closest('[hidden],.view:not(.active),[inert]')?element:document.querySelector<HTMLElement>('[data-control="sidebar-view-search"]');
        target?.focus({preventScroll:true});
      });
    }
    return()=>surface.remove();
  },[popup,surface]);
  useEffect(()=>{if(expandRevision)setTab("chat");},[expandRevision]);
  const t=useCopy();
  const [tab,setTab]=useState<'chat'|VaultBrowseTab>('chat');
  useEffect(()=>{if(active&&popup)setTab(current=>current==='chat'?'search':current);},[active,popup]);
  const chooseTab=(value:'chat'|VaultBrowseTab)=>{if(value==='chat'&&popup){onExpandPopup?.();return;}setTab(value);};
  const [browseRevision,setBrowseRevision]=useState(0);
  const [target,setTarget]=useState<WikiOpenTarget|null>(null);
  const clearTarget=useCallback(()=>setTarget(null),[]);
  useEffect(()=>{
    const open=(event:Event)=>{
      const detail=(event as CustomEvent<WikiOpenTarget>).detail;
      if(typeof detail?.sessionId!=='string'||typeof detail?.turnId!=='string')return;
      setTab('chat');setTarget(detail);
    };
    window.addEventListener('llm-wiki:open-wiki-answer',open);
    return()=>window.removeEventListener('llm-wiki:open-wiki-answer',open);
  },[]);
  const tabs=['chat','search','moc','folders'] as const;
  return <section id="search" className={'view wiki-view'+(active?' active':'')} aria-label="Wiki">
    <header className="wiki-top">
      <div><div className="vault-eyebrow">YOUR CONNECTED NOTES</div><h1>Wiki</h1></div>
      <div role="tablist" className="vault-tabs wiki-tabs" aria-label="Wiki">
        {tabs.map((v,i)=><button key={v} id={'wiki-tab-'+v} role="tab" aria-selected={tab===v} tabIndex={tab===v?0:-1} data-control={'wiki-tab-'+v} onClick={()=>chooseTab(v)} onKeyDown={e=>{
          if(!['ArrowLeft','ArrowRight','Home','End'].includes(e.key))return;e.preventDefault();
          const next=e.key==='Home'?0:e.key==='End'?tabs.length-1:(i+(e.key==='ArrowRight'?1:tabs.length-1))%tabs.length;chooseTab(tabs[next]);document.getElementById('wiki-tab-'+tabs[next])?.focus();
        }}>{t[v]}</button>)}
      </div>
    </header>
    <div className="wiki-main">
      <div hidden={tab!=='chat'||popup} className="wiki-chat-host" ref={host}/>
      {createPortal(<div className="wiki-chat-surface-inner" onKeyDown={event=>{if(popup&&event.key==='Escape'&&!event.defaultPrevented&&!event.nativeEvent.isComposing){event.preventDefault();event.stopPropagation();if(!event.repeat)onClosePopup?.();}}}>
        {popup&&<header className="wiki-side-panel-head"><strong>✦ Wiki AI</strong><button data-control="wiki-popup-expand" onClick={onExpandPopup}>{globalThis.document.documentElement.lang.startsWith('ko')?'Wiki 탭에서 열기':'Open in Wiki'} ↗</button><button data-control="wiki-popup-close" aria-label={globalThis.document.documentElement.lang.startsWith('ko')?'AI 대화 닫기':'Close AI chat'} onClick={onClosePopup}>×</button></header>}
        <WikiChat active={popup||(active&&tab==='chat')} compact={popup} screenContext={screenContext} target={target} clearTarget={clearTarget} onKnowledgeSaved={()=>setBrowseRevision(v=>v+1)}/>
      </div>,surface)}
      <div hidden={tab==='chat'} className="wiki-browse-host"><SearchView active={active&&tab!=='chat'} wikiPanelOpen={popup} wikiTab={tab==='chat'?'search':tab} refreshRevision={browseRevision}/></div>
    </div>
  </section>;
}

function positions(graph:WikiGraph,cited:Set<string>,expanded:boolean){
  const sorted=[...graph.nodes].sort((a,b)=>Number(cited.has(b.path))-Number(cited.has(a.path))||a.path.localeCompare(b.path));
  const selected=sorted.slice(0,expanded?24:Math.max(12,cited.size));
  const used=selected.filter(n=>cited.has(n.path)),other=selected.filter(n=>!cited.has(n.path));
  const arrange=(list:typeof selected,rx:number,ry:number)=>list.map((n,i)=>{
    const angle=-Math.PI/2+(2*Math.PI*i)/Math.max(1,list.length);
    return {...n,x:240+rx*Math.cos(angle),y:140+ry*Math.sin(angle)};
  });
  return [...(used.length===1?[{...used[0],x:240,y:136}]:arrange(used,124,65)),...arrange(other,192,104)];
}
function KnowledgeGraph({graph,cited,selected,onSelect,text,expanded,onExpand,proposal}:{graph:WikiGraph;cited:Set<string>;selected:string|null;onSelect:(path:string)=>void;text:Text;expanded:boolean;onExpand:()=>void;proposal:WikiDraft|null}){
  // A proposal gets a distinct ephemeral node; saved Markdown is a real node.
  const paths=proposal?.links.map(link=>link.path)||[];
  const data=proposal?{nodes:[...graph.nodes,{path:'proposal',title:proposal.title}],edges:[...graph.edges,...paths.map(to=>({from:'proposal',to}))]}:graph;
  const nodes=positions(data,cited,expanded);
  const mapped=new Map(nodes.map(n=>[n.path,n]));
  return <section className={'wiki-graph'+(expanded?' expanded':'')} aria-label={text.graph}>
    <div className="wiki-graph-head"><div><strong>{text.graph}</strong><small>{text.near}</small></div><button data-control="wiki-graph-expand" type="button" onClick={onExpand}>{expanded?text.collapse:text.expand} ↗</button></div>
    {nodes.length?<svg viewBox="0 0 480 280" role="group" aria-label={text.graph}>
      {data.edges.map((edge,i)=>{
        const a=mapped.get(edge.from),b=mapped.get(edge.to);if(!a||!b)return null;
        const active=cited.has(edge.from)&&cited.has(edge.to),proposed=edge.from==='proposal';
        return <line key={i} x1={a.x} y1={a.y} x2={b.x} y2={b.y} className={active?'wiki-edge active':proposed?'wiki-edge proposed':'wiki-edge'}/>;
      })}
      {nodes.map(n=>{
        const lit=cited.has(n.path),proposalNode=n.path==='proposal',focused=selected===n.path;
        return <g data-control="wiki-graph-node" key={n.path} tabIndex={0} role="button" aria-label={(proposalNode?text.pending:lit?text.cited:text.neighbor)+': '+n.title} aria-pressed={focused} className={'wiki-node'+(lit?' lit':'')+(focused?' selected':'')+(proposalNode?' proposed':'')} transform={'translate('+n.x+' '+n.y+')'} onClick={()=>onSelect(n.path)} onKeyDown={e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();onSelect(n.path);}}}>
          <title>{n.title}</title><circle className="wiki-halo" r={lit||proposalNode?20:12}/><circle className="wiki-node-core" r={lit||proposalNode?8:4}/>
          {(lit||proposalNode)&&<path className="wiki-star" d="M 0 -12 L 3 -3 L 12 0 L 3 3 L 0 12 L -3 3 L -12 0 L -3 -3 Z"/>}
          <text y={lit||proposalNode?27:17} textAnchor="middle">{n.title.length>18?n.title.slice(0,17)+'…':n.title}</text>
        </g>;
      })}
    </svg>:<div className="wiki-graph-empty">{text.nothing}</div>}
    <div className="wiki-legend"><span>✦ {text.cited}</span><span>● {text.neighbor}</span><span>━ {text.edge}</span></div>
  </section>;
}
function CopyAnswer({answer,text}:{answer:string;text:Text}){
  const [status,setStatus]=useState<'idle'|'copied'|'failed'>('idle');
  useEffect(()=>{
    if(status==='idle')return;
    const timer=window.setTimeout(()=>setStatus('idle'),2500);
    return()=>window.clearTimeout(timer);
  },[status]);
  async function copy(){
    try{await navigator.clipboard.writeText(answer);setStatus('copied');}
    catch{setStatus('failed');}
  }
  return <button data-control="wiki-answer-copy" type="button" aria-label={text.copyAnswer} aria-live="polite" onClick={()=>void copy()}>{status==='copied'?text.copied:status==='failed'?text.copyFailed:text.copyAnswer}</button>;
}
function Proposal({turn,draft,text,busy,onSave,onRead}:{turn:WikiTurn;draft:WikiDraft;text:Text;busy:boolean;onSave:(draft:WikiDraft)=>void;onRead:(path:string)=>void}){
  const [editing,setEditing]=useState(false);
  const [value,setValue]=useState(draft);
  useEffect(()=>setValue(draft),[draft]);
  return <section className="wiki-proposal">
    <small>{turn.savedPath?text.saved:text.proposal}</small>
    {editing?<><input data-control="wiki-draft-title" aria-label="Title" value={value.title} maxLength={200} onChange={e=>setValue(v=>({...v,title:e.target.value}))}/><textarea data-control="wiki-draft-body" aria-label="Knowledge body" value={value.body} maxLength={20000} onChange={e=>setValue(v=>({...v,body:e.target.value}))}/></>:<><h3>{value.title}</h3><AIContent>{value.body}</AIContent></>}
    <strong>{text.links}</strong>
    <div className="wiki-chips">{value.links.length?value.links.map(link=><button data-control="wiki-proposal-link" key={link.path} type="button" onClick={()=>onRead(link.path)}>↗ {link.title}</button>):<span>{text.noLinks}</span>}</div>
    <div className="wiki-preserve">{turn.savedPath||text.preserve}</div>
    {!turn.savedPath&&<footer><button data-control="wiki-draft-edit" onClick={()=>setEditing(v=>!v)} disabled={busy}>{editing?text.close:text.edit}</button><button data-control="wiki-draft-save" className="wiki-primary" disabled={busy||!value.title.trim()||!value.body.trim()} onClick={()=>onSave(value)}>{busy?text.saving:text.save}</button></footer>}
  </section>;
}
type ImageAttachmentPreview={attachment:WikiAttachment;opener:HTMLButtonElement};
function WikiImagePreview({preview,close}:{preview:ImageAttachmentPreview;close:()=>void}){
  const panel=useRef<HTMLDivElement>(null),button=useRef<HTMLButtonElement>(null);
  const ko=document.documentElement.lang.startsWith('ko');
  useModalInteraction(panel,40,close);
  useEffect(()=>{button.current?.focus();return()=>{if(preview.opener.isConnected)preview.opener.focus({preventScroll:true});};},[preview]);
  return createPortal(<div className="wiki-image-overlay" onClick={close}><div className="wiki-image-dialog" ref={panel} role="dialog" aria-modal="true" aria-label={preview.attachment.name} onClick={event=>event.stopPropagation()}>
    <button type="button" ref={button} data-control="wiki-attachment-preview-close" className="wiki-image-close" aria-label={ko?'이미지 닫기':'Close image'} onClick={close}>×</button>
    <button type="button" className="wiki-image-full" data-control="wiki-attachment-preview-image" onClick={close} aria-label={ko?'이미지 닫기':'Close enlarged image'}><img src={`data:${preview.attachment.mediaType};base64,${preview.attachment.data}`} alt={preview.attachment.name}/></button>
  </div></div>,document.body);
}
function WikiMessageAttachments({attachments,onPreview}:{attachments:WikiAttachment[];onPreview:(v:ImageAttachmentPreview)=>void}){
  if(!attachments.length)return null;
  const ko=document.documentElement.lang.startsWith('ko');
  return <div className="wiki-message-attachments">{attachments.map((attachment,i)=>{
    const src=`data:${attachment.mediaType};base64,${attachment.data}`;
    return <div className="wiki-message-attachment" key={i}>
      {attachment.mediaType.startsWith('image/')&&<button type="button" data-control="wiki-attachment-preview" aria-label={(ko?'이미지 확대: ':'Enlarge image: ')+attachment.name} onClick={event=>onPreview({attachment,opener:event.currentTarget})}><img src={src} alt={attachment.name}/></button>}
      <a data-control="wiki-attachment-download" href={src} download={attachment.name} aria-label={(ko?'다운로드: ':'Download: ')+attachment.name} title={ko?'다운로드':'Download'}>{attachment.name} <span aria-hidden="true">↓</span></a>
    </div>;
  })}</div>;
}
// Draft edits are local to the composer. A keystroke must not rebuild the
// transcript, Markdown ASTs, citation handlers or the reference graph.
function WikiComposer({text,busy,loading,mode,scope,onModeChange,onScopeChange,onEdit,onSend,selectedTasks,onAddTask,onRemoveTask}:{
  text:Text;busy:boolean;loading:boolean;mode:Mode;scope:WikiSearchScope;
  onModeChange:(mode:Mode)=>void;onScopeChange:(scope:WikiSearchScope)=>void;
  onEdit:()=>void;onSend:(message:string,attachments:WikiAttachment[])=>Promise<boolean>;
  selectedTasks:WikiTaskChoice[];onAddTask:(task:WikiTaskChoice)=>void;onRemoveTask:(id:string)=>void;
}){
  // The browser owns the editable text and IME buffer. React only needs to
  // know whether Send is enabled; repeated characters need no render/commit.
  const messageInput=useRef<HTMLTextAreaElement>(null);
  const [hasText,setHasText]=useState(false);
  const [attachments,setAttachments]=useState<WikiAttachment[]>([]);
  const [attachmentError,setAttachmentError]=useState('');
  const [reading,setReading]=useState(false);
  const fileInput=useRef<HTMLInputElement>(null);
  const ko=globalThis.document.documentElement.lang.startsWith('ko');
  const [picker,setPicker]=useState(false),[query,setQuery]=useState(''),[choices,setChoices]=useState<WikiTaskChoice[]>([]),[pickerLoading,setPickerLoading]=useState(false),[pickerError,setPickerError]=useState('');
  useEffect(()=>{
    if(!picker)return;
    let cancelled=false;setPickerLoading(true);setPickerError('');
    const timer=window.setTimeout(()=>void wikiClient.tasks(query).then(r=>{if(!cancelled)setChoices(r.tasks??[]);}).catch(e=>{if(!cancelled)setPickerError(String(e));}).finally(()=>{if(!cancelled)setPickerLoading(false);}),query?180:0);
    return()=>{cancelled=true;window.clearTimeout(timer);};
  },[picker,query]);
  async function addFiles(files:File[]){
    if(reading||busy||!files.length)return;
    setReading(true);setAttachmentError('');
    try{
      if(files.length+attachments.length>3)throw new Error(ko?'파일은 최대 3개까지 첨부할 수 있어요.':'Attach up to three files.');
      const added=await Promise.all(files.map(async file=>{
        if(file.size>2*1024*1024)throw new Error(ko?'파일당 최대 2MB입니다.':'Maximum 2 MB per file.');
        const media=file.type||'text/plain';
        const buffer=await new Promise<ArrayBuffer>((resolve,reject)=>{const reader=new FileReader();reader.onload=()=>resolve(reader.result as ArrayBuffer);reader.onerror=()=>reject(reader.error);reader.readAsArrayBuffer(file);});
        const bytes=new Uint8Array(buffer);
        if(!['image/png','image/jpeg','image/webp','image/gif'].includes(media)){
          if(bytes.length>20000)throw new Error(ko?'텍스트 파일은 20KB 이하로 첨부하세요.':'Text files must be 20 KB or less.');
          let value:string;try{value=new TextDecoder('utf-8',{fatal:true}).decode(bytes);}catch{throw new Error(ko?'UTF-8 텍스트 또는 이미지 파일만 지원합니다.':'Only UTF-8 text or image files are supported.');}if(value.includes('\0'))throw new Error(ko?'UTF-8 텍스트 또는 이미지 파일만 지원합니다.':'Only UTF-8 text or image files are supported.');
        }
        let binary='';for(const byte of bytes)binary+=String.fromCharCode(byte);
        return {name:file.name,mediaType:['image/png','image/jpeg','image/webp','image/gif'].includes(media)?media:"text/plain",data:btoa(binary)};
      }));
      setAttachments(v=>[...v,...added]);onEdit();
    }catch(e){setAttachmentError(String(e instanceof Error?e.message:e));}finally{setReading(false);if(fileInput.current)fileInput.current.value='';}
  }
  const submitting=useRef(false);
  async function submit(){
    const message=messageInput.current?.value.trim()??'';
    if(busy||loading||reading||submitting.current||(!message&&!attachments.length))return;
    submitting.current=true;
    try{if(await onSend(message||(ko?'첨부파일을 살펴봐 줘.':'Review the attachments.'),attachments)){if(messageInput.current)messageInput.current.value='';setHasText(false);setAttachments([]);}}
    finally{submitting.current=false;}
  }
  return (
      <form className="wiki-composer" onDragOver={e=>{if(e.dataTransfer.types.includes("Files"))e.preventDefault();}} onDrop={e=>{if(e.dataTransfer.files.length){e.preventDefault();void addFiles(Array.from(e.dataTransfer.files));}}} onSubmit={e=>{e.preventDefault();void submit();}}>
        <div className="wiki-task-selection">
          <div className="wiki-task-chips" role="group" aria-label={ko?'선택한 Task':'Selected Tasks'}>
            {selectedTasks.map(task=><span className={'wiki-task-context'+(!scope.tasks?' muted':'')} key={task.id}><small title={task.title}>Task · {task.title}</small><button type="button" data-control="wiki-task-clear" aria-label={(ko?'Task 제거: ':'Remove Task: ')+task.title} onClick={()=>{onRemoveTask(task.id);onEdit();}} disabled={busy||loading}>×</button></span>)}
            <button type="button" className="wiki-task-picker-toggle" data-control="wiki-task-picker" aria-expanded={picker} disabled={busy||loading} onClick={()=>setPicker(v=>!v)}>{ko?'+ Task 선택':'+ Select Tasks'}{selectedTasks.length?` (${selectedTasks.length}/8)`:''}</button>
          </div>
          {!scope.tasks&&selectedTasks.length>0&&<small>{ko?'Task 검색이 꺼져 있어 이번 답변에는 포함하지 않습니다.':'Task search is off; selected Tasks are excluded from the answer.'}</small>}
          {picker&&<section className="wiki-task-picker" aria-label={ko?'Task 선택':'Choose Tasks'}>
            <input type="search" aria-label={ko?'Task 검색':'Find Tasks'} placeholder={ko?'Task 제목 검색…':'Search Task titles…'} value={query} onChange={e=>setQuery(e.target.value)}/>
            <div className="wiki-task-picker-list">{pickerLoading?<small role="status">{ko?'검색 중…':'Searching…'}</small>:pickerError?<small role="alert">{pickerError}</small>:choices.length?choices.map(task=>{const checked=selectedTasks.some(item=>item.id===task.id);return <label key={task.id}><input type="checkbox" checked={checked} disabled={!checked&&selectedTasks.length>=8} onChange={()=>{if(checked)onRemoveTask(task.id);else onAddTask(task);onEdit();}}/><span>{task.title}</span>{task.state&&<small>{task.state}</small>}</label>;}):<small>{ko?'Task 없음':'No Tasks'}</small>}</div>
            <button type="button" onClick={()=>setPicker(false)}>{ko?'완료':'Done'}</button>
          </section>}
        </div>
        {attachments.length>0&&<div className="wiki-attachments">{attachments.map((a,i)=><span key={i}>{a.mediaType.startsWith('image/')&&<img alt="" src={'data:'+a.mediaType+';base64,'+a.data}/>}{a.name}<button type="button" data-control="wiki-attachment-remove" disabled={busy} aria-label={(ko?'첨부 제거 ':'Remove ')+a.name} onClick={()=>{setAttachments(v=>v.filter((_,j)=>j!==i));onEdit();}}>×</button></span>)}</div>}
        {attachmentError&&<p role="alert">{attachmentError}</p>}
        <textarea onPaste={e=>{const files=Array.from(e.clipboardData.files);if(files.length){e.preventDefault();void addFiles(files);}}} data-control="wiki-input" aria-label={text.placeholder} placeholder={text.placeholder} ref={messageInput} defaultValue="" disabled={busy||loading} maxLength={20000} onChange={e=>{const next=!!e.currentTarget.value.trim();if(next!==hasText)setHasText(next);onEdit()}} onKeyDown={e=>{if(e.key==='Enter'&&!e.shiftKey&&!e.nativeEvent.isComposing&&e.keyCode!==229){e.preventDefault();void submit();}}}/>
        <div><input type="file" multiple hidden ref={fileInput} data-control="wiki-attachment-input" accept="image/png,image/jpeg,image/webp,image/gif,.txt,.md,.csv,.json,.log,.yaml,.yml,.xml,.html,.py,.js,.ts,.sql,.rs" onChange={e=>void addFiles(Array.from(e.target.files??[]))}/><button data-control="wiki-attachment-add" type="button" title={ko?'이미지 또는 UTF-8 파일 첨부':'Attach image or UTF-8 file'} aria-label={ko?'파일 첨부':'Attach file'} disabled={busy||reading} onClick={()=>fileInput.current?.click()}>＋</button><button data-control="wiki-mode" type="button" className={mode==='add'?'selected':''} aria-pressed={mode==='add'} onClick={()=>onModeChange(mode==='ask'?'add':'ask')} disabled={busy}>{text.add}</button><div role="group" aria-label={text.searchScope} className="wiki-search-scope"><button type="button" data-control="wiki-scope-wiki" className={scope.wiki?'selected':''} aria-pressed={scope.wiki} disabled={busy||loading||(scope.wiki&&!scope.tasks)} onClick={()=>{onScopeChange({...scope,wiki:!scope.wiki});onEdit();}}>{scope.wiki?'✓ ':''}{text.wikiScope}</button><button type="button" data-control="wiki-scope-tasks" className={scope.tasks?'selected':''} aria-pressed={scope.tasks} disabled={busy||loading||(scope.tasks&&!scope.wiki)} onClick={()=>{onScopeChange({...scope,tasks:!scope.tasks});onEdit();}}>{scope.tasks?'✓ ':''}{text.taskScope}</button></div><small/><button data-control="wiki-send" className="wiki-primary" type="submit" disabled={busy||loading||reading||(!hasText&&!attachments.length)} aria-label={text.send}>↑</button></div>
      </form>
  );
}
function WikiChat({active,target,clearTarget,onKnowledgeSaved,compact=false,screenContext}:{active:boolean;target:WikiOpenTarget|null;clearTarget:()=>void;onKnowledgeSaved:()=>void;compact?:boolean;screenContext?:WikiScreenContext}){
  const text=useCopy(),vaultText=useVaultText();
  const [sessions,setSessions]=useState<WikiSession[]>([]),[session,setSession]=useState<string>(()=>crypto.randomUUID());
  const [selectedTasks,setSelectedTasks]=useState<WikiTaskChoice[]>([]);
  const selections=useRef(new Map<string,WikiTaskChoice[]>());
  const selectionQueue=useRef<Promise<void>>(Promise.resolve());
  const selectionReady=useRef(false);
  const sessionRef=useRef(session);sessionRef.current=session;
  const screenRef=useRef(screenContext);screenRef.current=screenContext;
  const persistSelection=useCallback((id:string,next:WikiTaskChoice[])=>{
    selections.current.set(id,next);
    if(sessionRef.current===id)setSelectedTasks(next);
    if(!selectionReady.current)return;
    selectionQueue.current=selectionQueue.current.catch(()=>{}).then(async()=>{await wikiClient.saveSelection(id,next.map(task=>task.id));}).catch(e=>{if(sessionRef.current===id)setError(String(e));});
  },[]);
  const mergeTask=useCallback((items:WikiTaskChoice[],task?:WikiTaskChoice)=>{
    if(!task)return items;
    const existing=items.find(item=>item.id===task.id);
    if(existing)return existing.title===task.title?items:items.map(item=>item.id===task.id?{...item,title:task.title}:item);
    return items.length<8?[...items,task]:items;
  },[]);
  const activeTask=()=>{const context=screenRef.current;return context?.taskId?{id:context.taskId,title:context.taskTitle??context.taskId}:undefined;};
  useEffect(()=>{
    if(!screenContext?.taskId)return;
    const id=sessionRef.current,items=selections.current.get(id)??[];
    const next=mergeTask(items,{id:screenContext.taskId,title:screenContext.taskTitle??screenContext.taskId});
    if(next!==items)persistSelection(id,next);
  },[screenContext?.taskId,screenContext?.taskTitle,mergeTask,persistSelection]);
  const [turns,setTurns]=useState<WikiTurn[]>([]),[focus,setFocus]=useState<string|null>(null),[mode,setMode]=useState<Mode>('ask');
  const [scope,setScope]=useState<WikiSearchScope>({wiki:true,tasks:true});
  const [progress,setProgress]=useState<WikiProgress[]>([]);
  const [busy,setBusy]=useState(false),[loading,setLoading]=useState(false),[saving,setSaving]=useState<string|null>(null),[error,setError]=useState(''),[history,setHistory]=useState(false);
  const [selected,setSelected]=useState<string|null>(null),[document,setDocument]=useState<VaultDocument|null>(null),[docError,setDocError]=useState(false),[notes,setNotes]=useState<VaultNote[]>([]);
  const [expanded,setExpanded]=useState(false),[mobileGraph,setMobileGraph]=useState(false);
  useEffect(()=>{setMobileGraph(false);setExpanded(false);},[compact]);
  const [initialized,setInitialized]=useState(false);const retryId=useRef<string|null>(null);
  useEffect(()=>{retryId.current=null;},[screenContext?.view,selectedTasks]);
  const [composerVersion,setComposerVersion]=useState(0),[pendingMessage,setPendingMessage]=useState('');
  const [pendingAttachments,setPendingAttachments]=useState<WikiAttachment[]>([]),[imagePreview,setImagePreview]=useState<ImageAttachmentPreview|null>(null);
  const activeRef=useRef(active);activeRef.current=active;
  const [jumpTo,setJumpTo]=useState<string|null>(null);
  const viewport=useRef<HTMLDivElement>(null);const sourcePane=useRef<HTMLDivElement>(null);
  const current=turns.find(t=>t.id===focus)??turns.at(-1);
  const citations=current?.result.citations??[];const selectedCitation=citations.find(ref=>ref.path===selected);
  const cited=new Set(citations.map(c=>c.path));if(current?.savedPath)cited.add(current.savedPath);
  const graph=current?.result.graph??{nodes:[],edges:[]};
  const proposal=current?.savedPath?null:current?.result.draft??null;
  const activate=useCallback((turn:WikiTurn|null,path?:string)=>{
    setFocus(turn?.id??null);setSelected(path??(turn?.result.draft&&!turn.savedPath?'proposal':turn?.result.citations[0]?.path??null));
  },[]);
  const reloadSessions=useCallback(async()=>{const value=await wikiClient.sessions();const rows=value.sessions??[];setSessions(rows);return rows;},[]);
  const openSession=useCallback(async(id:string,turnId?:string,initial=false)=>{
    setLoading(true);setError('');setHistory(false);
    try{const result=await wikiClient.turns(id);const savedTurns=result.turns??[];const prior=selections.current.get(id)??result.selectedTasks??[];const pending=initial?(selections.current.get(sessionRef.current)??[]):[];let chosen=prior;for(const task of pending)chosen=mergeTask(chosen,task);if(initial)chosen=mergeTask(chosen,screenRef.current?.taskId?{id:screenRef.current.taskId,title:screenRef.current.taskTitle??screenRef.current.taskId}:undefined);selectionReady.current=true;sessionRef.current=id;setSession(id);selections.current.set(id,chosen);setSelectedTasks(chosen);if(chosen!==prior)persistSelection(id,chosen);setTurns(savedTurns);setComposerVersion(v=>v+1);retryId.current=null;activate(savedTurns.find(t=>t.id===turnId)??savedTurns.at(-1)??null);if(turnId)setJumpTo(turnId);}
    catch(e){setError(String(e));}finally{setLoading(false);}
  },[activate,mergeTask,persistSelection]);
  useEffect(()=>{if(!active||initialized)return;setInitialized(true);setLoading(true);void reloadSessions().then(s=>{if(s[0])return openSession(s[0].id,undefined,true);selectionReady.current=true;const id=sessionRef.current,items=selections.current.get(id)??[];if(items.length)persistSelection(id,items);}).catch(e=>{selectionReady.current=true;setError(String(e));}).finally(()=>setLoading(false));void vaultClient.browse().then(v=>setNotes(v.notes)).catch(()=>{});},[active,initialized,openSession,reloadSessions,persistSelection]);
  useEffect(()=>{
    if(!active||!initialized||busy||loading||saving||!target)return;
    setMobileGraph(false);setExpanded(false);
    const found=session===target.sessionId?turns.find(t=>t.id===target.turnId):undefined;
    if(found){activate(found);setJumpTo(found.id);}
    else void openSession(target.sessionId,target.turnId);
    clearTarget();
  },[active,initialized,busy,loading,saving,target,session,turns,activate,openSession,clearTarget]);
  useEffect(()=>{
    let cancelled=false;setDocument(null);setDocError(false);
    if(!selected||selected==='proposal'||selected.startsWith('activity:'))return;
    void vaultClient.read(selected).then(v=>{if(!cancelled)setDocument(v)}).catch(()=>{if(!cancelled)setDocError(true);});
    return()=>{cancelled=true;};
  },[selected]);
  useEffect(()=>{if(active)viewport.current?.scrollTo?.({top:viewport.current.scrollHeight,behavior:'instant'});},[active,turns.length,busy,progress.length]);
  useEffect(()=>{
    if(!active||!jumpTo)return;
    const element=Array.from(viewport.current?.querySelectorAll<HTMLElement>('[data-wiki-turn-id]')??[]).find(node=>node.dataset.wikiTurnId===jumpTo);
    element?.scrollIntoView?.({block:'start'});
    setJumpTo(null);
  },[active,jumpTo]);
  useEffect(()=>{
    if(!document||!selectedCitation?.quote)return;
    const elements=sourcePane.current?.querySelectorAll<HTMLElement>('.vault-markdown p,.vault-markdown li,.vault-markdown blockquote,.vault-markdown pre');
    for(const element of Array.from(elements??[]))element.classList.remove('wiki-quote-highlight');
    const matching=Array.from(elements??[]).find(el=>el.textContent?.includes(selectedCitation.quote!));
    if(matching){matching.classList.add('wiki-quote-highlight');matching.scrollIntoView?.({block:'nearest'});}
  },[document,selectedCitation]);
  function newChat(){const id=crypto.randomUUID(),task=activeTask();sessionRef.current=id;setSession(id);const next=task?[task]:[];selections.current.set(id,next);setSelectedTasks(next);if(next.length)persistSelection(id,next);setTurns([]);setComposerVersion(v=>v+1);setMode('ask');setError('');setHistory(false);retryId.current=null;activate(null);}
  async function send(message:string,attachments:WikiAttachment[]):Promise<boolean>{
    if(busy||loading||!message)return false;
    const id=retryId.current??crypto.randomUUID();
    setPendingMessage(message);setPendingAttachments(attachments);setBusy(true);setProgress([]);setError('');retryId.current=id;
    try{
      const turn=await wikiClient.turn(session,id,message,mode,event=>setProgress(v=>[...v,event]),scope,{view:screenContext?.view??'search',taskIds:selectedTasks.map(task=>task.id)},attachments);
      setTurns(prev=>[...prev.filter(t=>t.id!==turn.id),turn]);retryId.current=null;setMode('ask');activate(turn);
      void reloadSessions().catch(()=>{});
      if(turn.notificationId&&activeRef.current)await wikiClient.readNotification(turn.notificationId).catch(()=>{});
      window.dispatchEvent(new Event('llm-wiki:notifications-changed'));
      return true;
    }catch(e){setError(String(e));return false;}finally{setBusy(false);}
  }
  async function save(turn:WikiTurn,draft:WikiDraft){
    setSaving(turn.id);setError('');
    try{
      const result=await wikiClient.save(turn.id,draft);
      const updated={...turn,result:result.result,savedPath:result.path};
      setTurns(prev=>prev.map(t=>t.id===turn.id?updated:t));activate(updated,result.path);onKnowledgeSaved();if(!result.indexed)setError(text.indexWarning);
      void vaultClient.browse().then(v=>setNotes(v.notes)).catch(()=>{});
    }catch(e){setError(String(e));}finally{setSaving(null);}
  }
  async function saveLog(turn:WikiTurn){
    if(saving||busy)return;setSaving(turn.id);setError('');
    try{const r=await wikiClient.saveWorkLog(turn.id);setTurns(v=>v.map(item=>item.id===turn.id?{...item,result:{...item.result,workLog:r.workLog}}:item));window.dispatchEvent(new Event("llm-wiki:worklog-saved"));}
    catch(e){setError(String(e));}finally{setSaving(null);}
  }
  const describeProgress=(event:WikiProgress)=>{
    if(event.stage==='agent')return (event.round??0)>1?text.returning:text.reasoning;
    if(event.stage==='final')return text.finalizing;
    if(event.stage==='tool_result'&&event.tool==='search_wiki'&&event.summary?.documents!=null)return event.summary.documents+' '+text.found+(event.images?' · '+text.image+' ('+event.images+')':'');
    if(event.stage==='tool_result'&&(event.tool==='list_activity'||event.tool==='search_tasks')&&event.summary?.events!=null)return event.summary.events+' '+text.activityFound;
    if(event.stage==='tool_result')return null;
    if(event.tool==='propose_work_log')return globalThis.document.documentElement.lang.startsWith('ko')?'작업로그 초안 준비 중':'Preparing work log';
    return event.tool==='search_wiki'?text.searching:event.tool==='list_activity'?text.activity:event.tool==='search_tasks'?text.taskSearching:event.tool==='read_image'?text.image:text.reading;
  };
  const steps=progress.map(describeProgress).filter((s):s is string=>!!s);
  const title=sessions.find(s=>s.id===session)?.title??turns[0]?.user??text.newTitle;
  const read=(path:string)=>{setSelected(path);setMobileGraph(true);setExpanded(false);};
  return <><div className={'wiki-workspace'+(compact?' wiki-compact':'')+(mobileGraph?' wiki-show-context':'')+(expanded?' wiki-graph-expanded':'')}>
    <section className="wiki-conversation">
      <div className="wiki-conversation-head">
        <div className="wiki-title"><strong>{title}</strong><small>{text.chat}</small></div>
        <div className="wiki-actions"><button data-control="wiki-history" onClick={()=>setHistory(v=>!v)} aria-expanded={history} disabled={busy||loading||!!saving}>{text.history}</button><button data-control="wiki-new" onClick={newChat} disabled={busy||loading||!!saving}>{text.newChat}</button><button data-control="wiki-context-open" className="wiki-context-toggle" onClick={()=>setMobileGraph(true)}>{text.showGraph}</button></div>
        {history&&<div className="wiki-history" role="list">{sessions.length?sessions.map(s=><button data-control="wiki-history-open" key={s.id} onClick={()=>void openSession(s.id)}>{s.title}<small>{s.updatedAt.slice(0,10)}</small></button>):<p>{text.noHistory}</p>}</div>}
      </div>
      <div className="wiki-messages" ref={viewport}>
        {loading?<p role="status">{text.loading}</p>:!turns.length&&!busy&&<div className="wiki-empty"><span>✦</span><h2>{text.empty}</h2><p>{text.hint}</p></div>}
        {turns.map(turn=><article key={turn.id} data-wiki-turn-id={turn.id} className={'wiki-turn'+(current?.id===turn.id?' active':'')}>
          <div className="wiki-user">{turn.user}<WikiMessageAttachments attachments={turn.result.attachments??[]} onPreview={setImagePreview}/></div>
          <div className="wiki-answer-head"><strong>✦ Wiki AI</strong><div className="wiki-answer-actions"><CopyAnswer answer={turn.result.answer} text={text}/><button data-control="wiki-answer-select" aria-pressed={current?.id===turn.id} onClick={()=>activate(turn)}>{turn.result.citations.length} {text.refs} ↗</button></div></div>
          {turn.result.queries.length>0&&<details data-control="wiki-query-trace" className="wiki-query-trace"><summary>{text.query} · {turn.result.queries.length}</summary><div>{turn.result.queries.map(q=><span key={q}>{q}</span>)}</div></details>}
          <AIContent citationIds={turn.result.citations.map(c=>c.id)} onCitation={id=>{const c=turn.result.citations.find(c=>c.id===id);if(c){activate(turn,c.path);setMobileGraph(true);}}}>{turn.result.answer}</AIContent>
          {turn.result.citations.length>0&&<div className="wiki-citations"><small>{text.refs}</small><div className="wiki-chips">{turn.result.citations.map(c=><button data-control="wiki-citation-open" key={c.id} className={current?.id===turn.id&&selected===c.path?'selected':''} onClick={()=>{activate(turn,c.path);setMobileGraph(true);}}>{c.id} · {c.title}</button>)}</div></div>}
          {turn.result.workLog&&<section className="wiki-proposal"><small>{turn.result.workLog.savedEntryId?(globalThis.document.documentElement.lang.startsWith('ko')?'작업로그에 저장됨':'Saved to work log'):(globalThis.document.documentElement.lang.startsWith('ko')?'작업로그 · 저장 전 미리보기':'Work log · preview')}</small><h3>{turn.result.workLog.taskTitle}</h3><AIContent>{turn.result.workLog.body}</AIContent>{!turn.result.workLog.savedEntryId&&<footer><button className="wiki-primary" data-control="wiki-log-save" disabled={!!saving||busy} onClick={()=>void saveLog(turn)}>{globalThis.document.documentElement.lang.startsWith('ko')?'작업로그에 추가':'Add to work log'}</button></footer>}</section>}
          {turn.result.draft&&<Proposal turn={turn} draft={turn.result.draft} text={text} busy={!!saving||busy} onSave={d=>void save(turn,d)} onRead={path=>{activate(turn,path);setMobileGraph(true);}}/>}
        </article>)}
        {busy&&<div className="wiki-turn"><div className="wiki-user">{pendingMessage}<WikiMessageAttachments attachments={pendingAttachments} onPreview={setImagePreview}/></div><div role="status" className="wiki-busy">{steps.length?<ol className="wiki-progress-steps">{steps.map((step,i)=><li key={i} className={i===steps.length-1?"current":""}>{i===steps.length-1?"✦":"✓"} {step}</li>)}</ol>:<p>✦ {text.busy}</p>}</div></div>}
        {error&&<div className="wiki-error" role="alert"><strong>{text.error}</strong><p>{error}</p><button data-control="wiki-error-close" onClick={()=>setError('')}>{text.close}</button></div>}
      </div>
      <WikiComposer key={composerVersion} text={text} busy={busy} loading={loading} mode={mode} scope={scope}
        onModeChange={next=>{setMode(next);retryId.current=null;}}
        onScopeChange={setScope} onEdit={()=>{retryId.current=null;}} onSend={send} selectedTasks={selectedTasks} onAddTask={task=>{const items=selections.current.get(sessionRef.current)??[];const next=mergeTask(items,task);if(next!==items)persistSelection(sessionRef.current,next);}} onRemoveTask={id=>persistSelection(sessionRef.current,(selections.current.get(sessionRef.current)??[]).filter(task=>task.id!==id))}/>
    </section>
    <aside className="wiki-context">
      <button data-control="wiki-context-back" className="wiki-mobile-back" onClick={()=>setMobileGraph(false)}>{text.hideGraph}</button>
      <KnowledgeGraph graph={graph} cited={cited} selected={selected} onSelect={read} text={text} expanded={expanded} onExpand={()=>setExpanded(v=>!v)} proposal={proposal}/>
      {selected&&<section className="wiki-source" ref={sourcePane}>
        <header><strong>{selected==='proposal'?text.proposal:text.refs}</strong><button data-control="wiki-source-close" onClick={()=>{setSelected(null);setDocument(null);}} aria-label={text.close}>×</button></header>
        {selected==='proposal'&&proposal?<><h2>{proposal.title}</h2><AIContent>{proposal.body}</AIContent><div className="wiki-chips">{proposal.links.map(l=><button data-control="wiki-draft-link" key={l.path} onClick={()=>read(l.path)}>↗ {l.title}</button>)}</div></>:<>
          <small className="wiki-path">{selectedCitation?.kind==='activity'?selectedCitation.title:selected}</small>
          {selectedCitation?.activity?<div className="wiki-path">{text.event} · {selectedCitation.activity.kind} · {selectedCitation.activity.eventAt}</div>:selectedCitation?.dates&&<div className="wiki-path">{selectedCitation.dates.modifiedAt&&<div>{text.modified}: {selectedCitation.dates.modifiedAt}</div>}{selectedCitation.dates.fileCreatedAt&&<div>{text.created}: {selectedCitation.dates.fileCreatedAt}</div>}{Object.entries(selectedCitation.dates.declared??{}).map(([k,v])=><div key={k}>{text.declaredDate} ({k}): {v}</div>)}</div>}
          {selectedCitation?.quote&&<div className="wiki-quote"><small>{text.citation}</small><p>{selectedCitation.quote}</p></div>}
          {selectedCitation?.kind==='activity'?<AIContent>{selectedCitation.activity?.text??selectedCitation.quote??''}</AIContent>:docError?<p role="alert">{text.unavailable}</p>:document?<><small>{text.original}</small>
            {selectedCitation&&document.source_hash&&selectedCitation.revision!==document.source_hash&&<p className="wiki-warning">{text.changed}</p>}
            {selectedCitation?.images?.map(image=><VaultMarkdown key={image.id} path={selected} notes={notes} text={vaultText} onNavigate={read} markdown={'!['+image.alt.replaceAll('[','').replaceAll(']','')+']('+image.target+')'}/>)}
            <VaultMarkdown markdown={document.markdown} path={selected} notes={notes} onNavigate={read} text={vaultText}/>
          </>:<p role="status">{vaultText.loading}</p>}
        </>}
      </section>}
    </aside>
  </div>{imagePreview&&<WikiImagePreview preview={imagePreview} close={()=>setImagePreview(null)}/>}</>;
}
