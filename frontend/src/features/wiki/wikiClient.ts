export interface WikiTaskChoice {id:string;title:string;state?:string}
export interface WikiScreenContext {view:string; taskId?:string; taskTitle?:string; taskIds?:string[]}
export interface WikiAttachment {name:string;mediaType:string;data:string}
export interface WikiWorkLog {taskId:string;taskTitle:string;taskRevision:number;body:string;savedEntryId?:string}
export interface WikiSearchScope { wiki:boolean; tasks:boolean }
export interface WikiReference { id:string; path:string; title:string; revision:string; quote?:string; kind?:"document"|"activity"; dates?:{modifiedAt?:string|null;fileCreatedAt?:string|null;declared?:Record<string,string>;eventAt?:string};activity?:{kind:string;eventAt:string;taskId?:string;text:string}|null; images?:{id:string;target:string;alt:string}[] }
export interface WikiGraph { nodes:{path:string;title:string}[]; edges:{from:string;to:string}[] }
export interface WikiDraft { title:string; body:string; links:WikiReference[] }
export interface WikiResult { screenContext?:WikiScreenContext|null; answer:string; citations:WikiReference[]; queries:string[]; draft:WikiDraft|null; graph:WikiGraph;workLog?:WikiWorkLog|null;attachments?:WikiAttachment[] }
export interface WikiTurn { id:string; user:string; createdAt:string; result:WikiResult; savedPath:string|null; notificationId?:string }
export interface WikiOpenTarget {sessionId:string;turnId:string}
export interface WikiSession { id:string; title:string; updatedAt:string }
export interface WikiProgress {stage:"agent"|"tool_call"|"tool_result"|"final";tool?:string;summary?:{documents?:number;events?:number;total?:number};images?:number;ok?:boolean;round?:number}
async function request<T>(path:string,body?:unknown,onProgress?:(event:WikiProgress)=>void):Promise<T>{
  const response=await window.llmWikiApplication.request({path,...(onProgress?{onProgress:(event:unknown)=>onProgress(event as WikiProgress)}:{}),...(body!==undefined?{method:'POST',body:JSON.stringify(body),headers:{'x-llm-wiki-locale':document.documentElement.lang.startsWith('ko')?'ko':'en'}}:{})});
  if(!response.ok){
    let detail='Wiki request failed';
    try { detail=(await response.json<{detail?:string}>()).detail||detail; } catch { /* transport error */ }
    throw new Error(detail);
  }
  return response.json<T>();
}
export const wikiClient={
  sessions:()=>request<{sessions:WikiSession[]}>('/wiki/chats'),
  turns:(sessionId:string)=>request<{turns:WikiTurn[];selectedTasks?:WikiTaskChoice[]}>('/wiki/chats?sessionId='+encodeURIComponent(sessionId)),
  tasks:(query:string)=>request<{tasks:WikiTaskChoice[]}>('/wiki/tasks?q='+encodeURIComponent(query)),
  saveSelection:(sessionId:string,taskIds:string[])=>request<{selectedTasks:WikiTaskChoice[]}>('/wiki/selection',{sessionId,taskIds}),
  turn:(sessionId:string,turnId:string,message:string,mode:'ask'|'add',onProgress?:(event:WikiProgress)=>void,scope:WikiSearchScope={wiki:true,tasks:true},screenContext?:WikiScreenContext,attachments:WikiAttachment[]=[])=>request<WikiTurn>('/wiki/turn',{sessionId,turnId,message,mode,scope,...(screenContext?{screenContext}:{}),...(attachments.length?{attachments}:{})},onProgress),
  saveWorkLog:(turnId:string)=>request<{workLog:WikiWorkLog}>('/wiki/log/save',{turnId}),
  readNotification:(id:string)=>request<unknown>('/notifications/'+encodeURIComponent(id)+'/read',{}),
  save:(turnId:string,draft:WikiDraft)=>request<{path:string;result:WikiResult;indexed:boolean}>('/wiki/save',{turnId,title:draft.title,body:draft.body}),
};
