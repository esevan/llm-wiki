import {useEffect,useRef,useState,useSyncExternalStore,type KeyboardEvent} from 'react';
import './notepad.css';

const copy={
  en:{title:'Notepad',prompt:'Write anything…',help:'Enter to save to Knowledge · Shift+Enter for a new line',saved:'Saved to Knowledge',error:'Could not save. Your note is still here.'},
  ko:{title:'메모장',prompt:'아무거나 적어 보세요…',help:'Enter로 Knowledge에 저장 · Shift+Enter로 줄바꿈',saved:'Knowledge에 저장했어요.',error:'저장하지 못했어요. 메모는 그대로 남아 있어요.'},
};
const currentLocale=():keyof typeof copy=>document.documentElement.lang.startsWith('ko')?'ko':'en';
function subscribe(onChange:()=>void){
  const observer=new MutationObserver(onChange);
  observer.observe(document.documentElement,{attributes:true,attributeFilter:['lang']});
  return ()=>observer.disconnect();
}

export function NotepadView({active}:{active:boolean}){
  const t=copy[useSyncExternalStore(subscribe,currentLocale,():keyof typeof copy=> 'en')];
  const [draft,setDraft]=useState('');
  const [savedTitle,setSavedTitle]=useState('');
  const [message,setMessage]=useState<'saved'|'error'|null>(null);
  const field=useRef<HTMLTextAreaElement>(null);
  const operation=useRef<{text:string;id:string}|undefined>(undefined);
  const pending=useRef(false);
  const composing=useRef(false);
  useEffect(()=>{if(active)field.current?.focus();},[active]);

  async function save(event:KeyboardEvent<HTMLTextAreaElement>){
    if(event.key!=='Enter'||event.shiftKey||event.altKey||event.ctrlKey||event.metaKey||
      composing.current||event.nativeEvent.isComposing||event.keyCode===229)return;
    event.preventDefault();
    const text=event.currentTarget.value;
    if(event.repeat||pending.current||!text.trim())return;
    pending.current=true;
    setMessage(null);
    try{
      if(operation.current?.text!==text)operation.current={text,id:crypto.randomUUID()};
      const result=await window.llmWikiApplication.request({path:'/notepad/save',method:'POST',
        body:JSON.stringify({operationId:operation.current.id,text})});
      if(!result.ok)throw new Error('note_save_failed');
      setDraft(current=>current===text?'':current);
      operation.current=undefined;
      const saved=await result.json<{title?:string}>().catch(()=>({title:undefined}));
      setSavedTitle(typeof saved?.title==='string'?saved.title:'');
      setMessage('saved');
    }catch{
      setMessage('error');
    }finally{
      pending.current=false;
    }
  }

  return <section id="notepad" className={active?'quick-notepad active':'quick-notepad'} hidden={!active} aria-label={t.title}>
    <h1>{t.title}</h1>
    <textarea data-control="notepad-input" ref={field} aria-label={t.title} aria-describedby="quick-notepad-help"
      value={draft} placeholder={t.prompt} rows={7}
      onChange={event=>{setDraft(event.target.value);setMessage(null);}}
      onCompositionStart={()=>{composing.current=true;}}
      onCompositionEnd={()=>{composing.current=false;}}
      onBlur={()=>{composing.current=false;}}
      onKeyDown={event=>void save(event)} />
    <p id="quick-notepad-help">{t.help}</p>
    <p role={message==='error'?'alert':'status'}>{message?t[message]:''}{message==='saved'&&savedTitle?` · ${savedTitle}`:''}</p>
  </section>;
}
