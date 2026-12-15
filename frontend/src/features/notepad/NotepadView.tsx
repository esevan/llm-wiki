import {useEffect,useRef,useState,useSyncExternalStore,type ClipboardEvent,type KeyboardEvent} from 'react';
import {InputImagePreview} from '../workbench/InputImageAttachment';
import {clipboardImages,isInputImage,readInputImage} from '../workbench/useInputImage';
import type {InputImage} from '../../types/taskWorkbench';
import './notepad.css';

const copy={
  en:{title:'Notepad',new:'New note',recent:'Recent notes',loadMore:'Load older notes',loading:'Loading notes…',unknownDate:'Unknown date',search:'Search notes',noNotes:'No notes yet',noMatches:'No matching notes',titleField:'Note title',edit:'Edit note',save:'Save',optionalTitle:'Title (optional)',editHelp:'Enter to save · Shift+Enter for a new line · Paste screenshots at the cursor',listError:'Could not load notes.',openError:'Could not open this note.',conflict:'The saved note changed. Replace it with your edits?',unavailable:'The saved note is no longer available. Your draft is still here.',overwrite:'Overwrite with my edits',reload:'Reload saved version',prompt:'Write anything…',help:'Enter to organize with AI and save · Shift+Enter for a new line · Paste screenshots where you want them',saved:'Saved to Knowledge',error:'Could not save. Your note is still here.',imageError:'Could not add screenshots. Use PNG, JPEG, GIF, or WebP, up to 10 MB each and 20 MB total (8 images max).',raw:'Save without AI',organizing:'Organizing…',aiHint:'Sends this note and its screenshots to your configured AI provider.',aiError:'AI could not organize this note. Your text and screenshots are still here.'},
  ko:{title:'메모장',new:'새 메모',recent:'최근 메모',loadMore:'이전 메모 더 보기',loading:'메모 불러오는 중…',unknownDate:'날짜 없음',search:'메모 검색',noNotes:'저장된 메모가 없어요.',noMatches:'일치하는 메모가 없어요.',titleField:'메모 제목',edit:'메모 편집',save:'저장',optionalTitle:'제목 (선택)',editHelp:'Enter로 저장 · Shift+Enter로 줄바꿈 · 커서 위치에 스크린샷 붙여넣기',listError:'메모 목록을 불러오지 못했어요.',openError:'이 메모를 열지 못했어요.',conflict:'저장된 원본이 바뀌었어요. 내 수정으로 덮어쓸까요?',unavailable:'저장된 원본을 열 수 없어요. 작성 중인 메모는 그대로 있어요.',overwrite:'내 수정으로 덮어쓰기',reload:'저장된 버전 다시 열기',prompt:'아무거나 적어 보세요…',help:'Enter로 AI 정리 후 저장 · Shift+Enter로 줄바꿈 · 원하는 위치에 스크린샷 붙여넣기',saved:'Knowledge에 저장했어요.',error:'저장하지 못했어요. 메모는 그대로 남아 있어요.',imageError:'스크린샷을 추가하지 못했어요. PNG, JPEG, GIF, WebP를 장당 10MB, 전체 20MB 이내로 최대 8장까지 넣을 수 있어요.',raw:'AI 없이 저장',organizing:'정리 중…',aiHint:'메모와 스크린샷을 설정된 AI 제공업체에 보냅니다.',aiError:'AI로 정리하지 못했어요. 메모와 스크린샷은 그대로 남아 있어요.'},
};
const currentLocale=():keyof typeof copy=>document.documentElement.lang.startsWith('ko')?'ko':'en';
const marker=(id:number)=>`[[screenshot:${id}]]`;
function subscribe(onChange:()=>void){
  const observer=new MutationObserver(onChange);
  observer.observe(document.documentElement,{attributes:true,attributeFilter:['lang']});
  return ()=>observer.disconnect();
}

type Screenshot={id:number;size:number;image?:InputImage};
type NoteSummary={id:string;title:string};
type ListedNote=NoteSummary&{createdDate?:string|null};
type SavedNote=NoteSummary&{text:string;hash:string};
type Text=typeof copy.en;
type SavedResult={title?:string;hash?:string;text?:string};

function MemoEditor({active,memo,t,onSaved,onReload}:{active:boolean;memo?:SavedNote;t:Text;onSaved:(note?:SavedNote)=>void;onReload?:(id:string)=>void}){
  const [draft,setDraft]=useState(memo?.text??'');
  const [editTitle,setEditTitle]=useState(memo?.title??'');
  const [baseline,setBaseline]=useState(memo);

  const [images,setImages]=useState<Screenshot[]>([]);
  const [savedTitle,setSavedTitle]=useState('');
  const [message,setMessage]=useState<'saved'|'error'|'imageError'|'aiError'|'conflict'|'unavailable'|null>(null);
  const [conflictHash,setConflictHash]=useState<string|null>(null);
  const [saving,setSaving]=useState<'raw'|'ai'|null>(null);
  const field=useRef<HTMLTextAreaElement>(null);
  const operation=useRef<{key:string;id:string}|undefined>(undefined);
  const currentDraft=useRef(memo?.text??'');
  const currentImages=useRef<Screenshot[]>([]);
  const sequence=useRef(0);
  const pending=useRef(false);
  const composing=useRef(false);
  useEffect(()=>{if(active&&document.activeElement?.getAttribute("role")!=="tab")field.current?.focus();},[active]);
  const used=images.filter(image=>draft.includes(marker(image.id)));
  const canSave=Boolean(draft.trim())&&(!baseline||Boolean(editTitle.trim())&&(draft!==baseline.text||editTitle.trim()!==baseline.title))&&!used.some(image=>!image.image);
  function edit(text:string){
    currentDraft.current=text;
    setDraft(text);
  }
  function updateImages(next:Screenshot[]){
    currentImages.current=next;
    setImages(next);
  }

  function paste(event:ClipboardEvent<HTMLTextAreaElement>){
    const files=clipboardImages(event.clipboardData);
    if(!files.length)return;
    event.preventDefault();
    if(pending.current||composing.current)return;
    const field=event.currentTarget;
    const before=field.value.slice(0,field.selectionStart),after=field.value.slice(field.selectionEnd);
    const retained=currentImages.current.filter(image=>(before+after).includes(marker(image.id)));
    if(retained.length+files.length>8||
      retained.reduce((size,image)=>size+image.size,0)+files.reduce((size,file)=>size+file.size,0)>20*1024*1024||
      files.some(file=>!isInputImage(file))){
      setMessage('imageError');return;
    }
    const added=files.map(file=>{
      do { sequence.current++; } while(field.value.includes(marker(sequence.current)));
      return {id:sequence.current,size:file.size};
    });
    const insertion=added.map(image=>marker(image.id)).join(' ');
    updateImages([...retained,...added]);
    // Update the native selection synchronously, including when consecutive pastes precede file reads.
    field.setRangeText(insertion,field.selectionStart,field.selectionEnd,'end');
    edit(field.value);
    setMessage(null);
    added.forEach(({id},index)=>{
      void readInputImage(files[index]).then(image=>{
        updateImages(currentImages.current.map(entry=>entry.id===id?{...entry,image}:entry));
      }).catch(()=>{
        if(!currentImages.current.some(entry=>entry.id===id))return;
        updateImages(currentImages.current.filter(entry=>entry.id!==id));
        edit(currentDraft.current.replaceAll(marker(id),''));
        setMessage('imageError');
      });
    });
  }

  async function save(organize:boolean,confirmedHash?:string){
    const text=currentDraft.current;
    const included=currentImages.current.filter(image=>text.includes(marker(image.id)));
    if(pending.current||!canSave||!text.trim()||included.some(entry=>!entry.image))return;
    const attachments=included.map(({id,image})=>({id,...image!}));
    pending.current=true;
    setSaving(organize?'ai':'raw');
    setMessage(null);
    try{
      const expectedHash=confirmedHash??baseline?.hash;
      const key=JSON.stringify([text,organize,included.map(({id})=>id),expectedHash,editTitle]);
      if(operation.current?.key!==key)operation.current={key,id:crypto.randomUUID()};
      const result=await window.llmWikiApplication.request({path:'/notepad/save',method:'POST',
        body:JSON.stringify({operationId:operation.current.id,text,...(attachments.length?{attachments,locale:currentLocale()}:{}),...(organize?{organize:true,locale:currentLocale()}:{}),...(baseline?{edit:{id:baseline.id,expectedHash,title:editTitle.trim()}}:editTitle.trim()?{title:editTitle.trim()}:{})})});
      if(!result.ok){
        const failure=await result.json<{detail?:string;currentHash?:string}>().catch(()=>null);
        if(baseline&&failure?.detail==='note_changed'){
          const hash=failure.currentHash;
          if(typeof hash==='string'&&/^[a-f0-9]{64}$/.test(hash)){
            setConflictHash(hash);
            setMessage('conflict');
          }else{
            setConflictHash(null);
            setMessage('unavailable');
          }
          return;
        }
        throw new Error('note_save_failed');
      }
      const saved=await result.json<SavedResult>().catch(():SavedResult=>({}));
      if(baseline){
        if(typeof saved.hash!=='string'||typeof saved.text!=='string'||typeof saved.title!=='string')throw new Error('note_save_invalid');
        const updated={id:baseline.id,title:saved.title,text:saved.text,hash:saved.hash};
        setBaseline(updated);
        setEditTitle(updated.title);
        edit(updated.text);
        onSaved(updated);
      }else{
        edit('');
        setEditTitle('');
        onSaved();
      }
      updateImages([]);
      operation.current=undefined;
      setSavedTitle(typeof saved.title==='string'?saved.title:'');
      setMessage('saved');
    }catch{
      setMessage(organize?'aiError':'error');
    }finally{
      pending.current=false;
      setSaving(null);
    }
  }

  function enter(event:KeyboardEvent<HTMLInputElement|HTMLTextAreaElement>){
    if(event.key!=='Enter'||event.shiftKey||event.altKey||event.ctrlKey||event.metaKey||
      composing.current||event.nativeEvent.isComposing||event.keyCode===229)return;
    event.preventDefault();
    if(!event.repeat)void save(!baseline);
  }

  return <div className="quick-notepad-editor" role="tabpanel" id={`notepad-panel-${memo?.id??'new'}`}
    aria-labelledby={`notepad-tab-${memo?.id??'new'}`} hidden={!active}
    onKeyDown={event=>{
      if((event.metaKey||event.ctrlKey)&&event.key.toLowerCase()==='s'){
        event.preventDefault();if(!event.repeat&&!composing.current)void save(!baseline);
      }
    }}>
    <input className="quick-notepad-title" data-control="notepad-edit-title" aria-label={t.titleField}
      placeholder={baseline?t.titleField:t.optionalTitle} value={editTitle} maxLength={120} readOnly={saving!==null}
      onChange={event=>{setEditTitle(event.target.value);setMessage(null);}}
      onCompositionStart={()=>{composing.current=true;}} onCompositionEnd={()=>{composing.current=false;}}
      onBlur={()=>{composing.current=false;}} onKeyDown={enter} />
    <textarea data-control={baseline?'notepad-edit-body':'notepad-input'} ref={field} aria-label={baseline?t.edit:t.title}
      aria-describedby={`notepad-help-${memo?.id??'new'}${baseline?'':' notepad-ai-hint'}`} value={draft} placeholder={t.prompt} rows={7} readOnly={saving!==null}
      onChange={event=>{if(!pending.current){edit(event.target.value);setMessage(null);}}}
      onCompositionStart={()=>{composing.current=true;}}
      onCompositionEnd={()=>{composing.current=false;}}
      onBlur={()=>{composing.current=false;}}
      onPaste={paste} onKeyDown={enter} />
    <p id={`notepad-help-${memo?.id??'new'}`}>{baseline?t.editHelp:t.help}</p>
    {used.length>0&&<div className="quick-notepad-images">{used.map(({id,image})=>image&&
      <InputImagePreview key={id} image={{...image,name:marker(id)}} />)}</div>}
    <div className="quick-notepad-save-actions">
      <button type="button" data-control="notepad-edit-save" className="quick-notepad-action"
        disabled={!canSave||saving!==null} onClick={()=>void save(!baseline)}>{t.save}</button>
      {!baseline&&<button type="button" data-control="notepad-save-raw" className="quick-notepad-action"
        disabled={!canSave||saving!==null} onClick={()=>void save(false)}>{t.raw}</button>}
    </div>
    {!baseline&&<small id="notepad-ai-hint">{t.aiHint}</small>}
    <p role={message&&message!=='saved'?'alert':'status'}>{message?t[message]:saving==='ai'?t.organizing:''}{message==='saved'&&savedTitle?` · ${savedTitle}`:''}</p>
    {baseline&&message==='conflict'&&conflictHash&&<div className="quick-notepad-conflict-actions">
      <button type="button" data-control="notepad-reload" onClick={()=>{if(!pending.current)onReload?.(baseline.id);}}>{t.reload}</button>
      <button type="button" data-control="notepad-overwrite" onClick={()=>void save(false,conflictHash)}>{t.overwrite}</button>
    </div>}
  </div>;
}

export function NotepadView({active}:{active:boolean}){
  const locale=useSyncExternalStore(subscribe,currentLocale,():keyof typeof copy=> 'en');
  const t=copy[locale];
  const [query,setQuery]=useState('');
  const [notes,setNotes]=useState<ListedNote[]>([]);
  const [nextCursor,setNextCursor]=useState<string|null>(null);
  const [paging,setPaging]=useState<'idle'|'loading'|'error'>('idle');
  const listViewport=useRef<HTMLDivElement>(null);
  const more=useRef<HTMLButtonElement>(null);
  const loadMore=useRef<()=>void>(()=>{});
  const [tabs,setTabs]=useState<(SavedNote&{generation:number})[]>([]);
  const [selected,setSelected]=useState('new');
  const [refresh,setRefresh]=useState(0);
  const [listState,setListState]=useState<'loading'|'ready'|'error'>('loading');
  const [openError,setOpenError]=useState(false);
  const openedRequest=useRef(0);
  useEffect(()=>{
    if(!active)return;
    let current=true,cursor:string|null=null,pending=false;
    if(listViewport.current)listViewport.current.scrollTop=0;
    async function load(append:boolean){
      if(!current||pending||(append&&!cursor))return;
      pending=true;
      if(append)setPaging('loading');
      const after=append?cursor:null;
      try{
        const response=await window.llmWikiApplication.request({path:`/notepad/notes?q=${encodeURIComponent(query)}${after?'&cursor='+encodeURIComponent(after):''}`,method:'GET'});
        if(!response.ok)throw new Error();
        const result=await response.json<{notes?:ListedNote[];nextCursor?:string|null}>();
        if(!current)return;
        const page=Array.isArray(result.notes)?result.notes:[];
        cursor=typeof result.nextCursor==='string'&&result.nextCursor&&result.nextCursor!==after?result.nextCursor:null;
        setNotes(previous=>{
          if(!append)return page;
          const ids=new Set(previous.map(note=>note.id));
          return [...previous,...page.filter(note=>!ids.has(note.id))];
        });
        setNextCursor(cursor);
        setPaging('idle');
        setListState('ready');
      }catch{
        if(current){
          if(append)setPaging('error');
          else {setNextCursor(null);setPaging('idle');setListState('error');}
        }
      }finally{
        pending=false;
      }
    }
    loadMore.current=()=>void load(true);
    const timer=setTimeout(()=>void load(false),query.trim()?160:0);
    return ()=>{current=false;clearTimeout(timer);loadMore.current=()=>{};};
  },[active,query,refresh]);

  useEffect(()=>{
    const root=listViewport.current,target=more.current;
    if(!active||listState!=='ready'||!nextCursor||paging!=='idle'||!root||!target||typeof IntersectionObserver==='undefined')return;
    const observer=new IntersectionObserver(entries=>{
      if(entries.some(entry=>entry.isIntersecting))loadMore.current();
    },{root,rootMargin:'0px 0px 48px 0px'});
    observer.observe(target);
    return ()=>observer.disconnect();
  },[active,listState,nextCursor,paging]);

  const dates=new Intl.DateTimeFormat(locale,{dateStyle:'medium',timeZone:'UTC'});
  const groups=new Map<string|null,ListedNote[]>();
  for(const note of notes){
    const key=note.createdDate??null;
    const group=groups.get(key);
    if(group)group.push(note);
    else groups.set(key,[note]);
  }
  function dateLabel(key:string|null){
    const day=key?new Date(`${key}T00:00:00Z`):null;
    return day&&!Number.isNaN(day.getTime())?dates.format(day):t.unknownDate;
  }

  function select(id:string){
    openedRequest.current++;
    setOpenError(false);
    setSelected(id);
  }
  async function open(id:string,reload=false){
    if(!reload&&tabs.some(tab=>tab.id===id)){select(id);return;}
    const request=++openedRequest.current;
    setOpenError(false);
    try{
      const response=await window.llmWikiApplication.request({path:`/notepad/note?id=${encodeURIComponent(id)}`,method:'GET'});
      if(!response.ok)throw new Error();
      const note=await response.json<SavedNote>();
      if(request!==openedRequest.current)return;
      if(note.id!==id||typeof note.title!=='string'||typeof note.text!=='string'||typeof note.hash!=='string')throw new Error();
      setTabs(current=>current.some(tab=>tab.id===id)?
        current.map(tab=>tab.id===id?{...note,generation:tab.generation+1}:tab):[...current,{...note,generation:0}]);
      setSelected(id);
    }catch{if(request===openedRequest.current)setOpenError(true);}
  }
  function saved(note?:SavedNote){
    if(note)setTabs(current=>current.map(tab=>tab.id===note.id?{...tab,...note}:tab));
    setListState('loading');
    setRefresh(value=>value+1);
  }
  const allTabs=[{id:'new',title:t.new},...tabs];
  function tabKeys(event:KeyboardEvent<HTMLDivElement>){
    const index=allTabs.findIndex(tab=>tab.id===selected);
    const target=event.key==='Home'?0:event.key==='End'?allTabs.length-1:
      event.key==='ArrowRight'?(index+1)%allTabs.length:event.key==='ArrowLeft'?(index+allTabs.length-1)%allTabs.length:-1;
    if(target<0)return;
    event.preventDefault();
    const id=allTabs[target].id;
    select(id);
    document.getElementById(`notepad-tab-${id}`)?.focus();
  }

  return <section id="notepad" className={active?'quick-notepad active':'quick-notepad'} hidden={!active} aria-label={t.title}>
    <h1>{t.title}</h1>
    <div className="quick-notepad-layout">
      <aside className="quick-notepad-library" aria-label={t.recent}>
        <input type="search" data-control="notepad-search" aria-label={t.search} placeholder={t.search} value={query}
          onChange={event=>{setQuery(event.target.value);setListState('loading');}} />
        <h2>{query.trim()?t.search:t.recent}</h2>
        <div ref={listViewport} className="quick-notepad-note-list" data-control="notepad-note-list"
          onScroll={event=>{
            const el=event.currentTarget;
            if(listState==='ready'&&paging==='idle'&&nextCursor&&el.scrollHeight-el.scrollTop-el.clientHeight<=48)loadMore.current();
          }}>
          {listState==='error'?<p role="alert">{t.listError}</p>:listState==='ready'&&!notes.length?
            <p>{query.trim()?t.noMatches:t.noNotes}</p>:listState==='ready'&&[...groups].map(([day,group])=>
              <section key={day??'unknown'} aria-labelledby={`notepad-date-${day??'unknown'}`}>
                <h3 id={`notepad-date-${day??'unknown'}`}>{dateLabel(day)}</h3>
                <ul>{group.map(note=><li key={note.id}><button type="button" data-control="notepad-open" data-entity-id={note.id} title={note.title}
                  aria-current={selected===note.id?'true':undefined} onClick={()=>void open(note.id)}>{note.title}</button></li>)}</ul>
              </section>)}
          {listState==='ready'&&paging==='error'&&<p role="alert">{t.listError}</p>}
          {listState==='ready'&&nextCursor&&<button type="button" ref={more} data-control="notepad-load-older" className="quick-notepad-action"
            disabled={paging==='loading'} onClick={()=>loadMore.current()}>{paging==='loading'?t.loading:t.loadMore}</button>}
        </div>
        {openError&&<p role="alert">{t.openError}</p>}
      </aside>
      <div className="quick-notepad-workspace">
        <div role="tablist" aria-label={t.title} className="quick-notepad-tabs" onKeyDown={tabKeys}>
          {allTabs.map(tab=><button type="button" data-control="notepad-tab" data-entity-id={tab.id} role="tab" key={tab.id}
            id={`notepad-tab-${tab.id}`} aria-controls={`notepad-panel-${tab.id}`} aria-selected={selected===tab.id}
            tabIndex={selected===tab.id?0:-1} title={tab.title} onClick={()=>select(tab.id)}>{tab.title}</button>)}
        </div>
        <MemoEditor active={active&&selected==='new'} t={t} onSaved={saved} />
        {tabs.map(tab=><MemoEditor key={`${tab.id}:${tab.generation}`} memo={tab} active={active&&selected===tab.id} t={t}
          onSaved={saved} onReload={id=>void open(id,true)} />)}
      </div>
    </div>
  </section>;
}
