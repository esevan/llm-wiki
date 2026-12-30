import { useState } from "react";
import { KnowledgeMarkdown } from "../../components/KnowledgeMarkdown";
import { useTaskWorkbenchText } from "./taskWorkbenchText";

type Props = {
  body: string;
  displayBody?: string;
  kind: "worklog" | "comment";
  busy: boolean;
  editable: boolean;
  allowEmpty?: boolean;
  renderBody?: boolean;
  dateTime?: string;
  timestamp?: string;
  onChange: (expectedBody:string, body:string|null) => Promise<void>;
};

export function WorkLogText({body,displayBody=body,kind,busy,editable,allowEmpty=false,renderBody=true,dateTime,timestamp,onChange}:Props) {
  const t=useTaskWorkbenchText();
  const ko=document.documentElement.lang.startsWith("ko");
  const [edit,setEdit]=useState<{original:string;value:string}|null>(null);
  const [confirm,setConfirm]=useState<string|null>(null);
  const [feedback,setFeedback]=useState("");
  const prefix="task-"+kind;
  const description=kind==="comment"?(ko?"댓글":"comment"):(ko?"작업로그":"work log");
  async function copy(){
    try{await navigator.clipboard.writeText(body);setFeedback(ko?"복사됨":"Copied");}
    catch{setFeedback(ko?"복사하지 못했습니다.":"Could not copy.");}
  }
  async function mutate(expected:string,next:string|null){
    setFeedback("");
    try{await onChange(expected,next);setEdit(null);setConfirm(null);}
    catch(e){setFeedback(String(e instanceof Error?e.message:e));}
  }
  return <div className="work-log-text">
    <div className="work-log-text-actions">
      {dateTime&&<time dateTime={dateTime}>{timestamp}</time>}
      <button type="button" data-control={prefix+"-copy"} onClick={()=>void copy()} aria-label={(ko?"복사: ":"Copy ")+description}>{ko?"복사":"Copy"}</button>
      {editable&&<><button type="button" data-control={prefix+"-edit"} onClick={()=>{setEdit({original:body,value:body});setConfirm(null);setFeedback("");}} disabled={busy||!!edit} aria-label={(ko?"수정: ":"Edit ")+description}>{t.edit}</button>
      <button type="button" data-control={prefix+"-delete"} onClick={()=>{setConfirm(body);setEdit(null);setFeedback("");}} disabled={busy||confirm!==null||!!edit} aria-label={(ko?"삭제: ":"Delete ")+description}>{t.delete}</button></>}
    </div>
    {edit?<div className="work-log-text-editor">
      <textarea data-control={prefix+"-edit-text"} aria-label={(ko?"원본 Markdown 수정: ":"Edit raw Markdown: ")+description} value={edit.value} onChange={e=>setEdit({...edit,value:e.target.value})} disabled={busy} rows={4}/>
      <div className="work-log-text-actions">
        <button type="button" data-control={prefix+"-edit-save"} disabled={busy||(!allowEmpty&&!edit.value.trim())||edit.original===edit.value} onClick={()=>void mutate(edit.original,edit.value)}>{t.saveChanges}</button>
        <button type="button" data-control={prefix+"-edit-cancel"} disabled={busy} onClick={()=>setEdit(null)}>{t.cancel}</button>
      </div>
    </div>:renderBody&&displayBody&&<KnowledgeMarkdown fragment>{displayBody}</KnowledgeMarkdown>}
    {confirm!==null&&<div className="work-log-text-confirm" role="group" aria-label={ko?"삭제 확인":"Confirm deletion"}>
      <p>{kind==="comment"?(ko?"이 댓글을 삭제할까요?":"Delete this comment?"):(ko?"첨부 파일과 댓글을 포함해 이 작업로그를 삭제할까요?":"Delete this work log with its attachments and comments?")}</p>
      <div className="work-log-text-actions">
        <button type="button" data-control={prefix+"-delete-confirm"} disabled={busy} onClick={()=>void mutate(confirm,null)}>{t.delete}</button>
        <button type="button" data-control={prefix+"-delete-cancel"} disabled={busy} onClick={()=>setConfirm(null)}>{t.cancel}</button>
      </div>
    </div>}
    {feedback&&<small className="work-log-text-feedback" role="status">{feedback}</small>}
  </div>;
}
