export type Block =
  | {type:'task';id:string;taskId:string;intent:'report'|'decision';emphasis:string}
  | {type:'extra';id:string;title:string;instruction:string;taskIds:string[]|null}
  | {type:'toc';id:string;title:string;instruction?:string|null};
export interface Task {id:string;title:string;state:'in_progress'|'refining'|'completed';activityAt:string}
export interface ReportRequest {
  operationId:string;
  audience:string;
  tone:string;
  locale:'en'|'ko';
  startDate:string;
  endDate:string;
  periodMode:'week'|'month'|'custom';
  blocks:Block[];
}
export interface ReportSection {id:string;title:string;body:string;toc:boolean}
export interface CleanupPreview {sections:ReportSection[];previewHash:string}
export interface Report {
  reportId:string;
  title:string;
  audience:string;
  stage:string;
  jobStatus?:string;
  generationPhase?:'compression'|'tasks'|'extras'|'polish'|null;
  failureDiagnostic?:{
    stage:'draft'|'verification';
    reason:'response_envelope'|'missing_content'|'oversized_content'|'content_schema'|'section_contract'|'unknown_claim_id';
  }|null;
  createdAt:string;
  request?:ReportRequest|null;
  relativePath?:string|null;
  fileHash?:string|null;
  copyBaseHash?:string|null;
  canRetrySave?:boolean;
  sections?:ReportSection[]|null;
  reviewNotes?:{blockId:string;title:string;code:string}[]|null;
  evidence?:{blockId:string;claimId:string;sourceId:string;locator:string;quote:string}[]|null;
  markdown?:string|null;
}
export class ReportClientError extends Error {
  constructor(code:string,readonly taskId?:string) { super(code); }
}
async function post<T>(path:string,input:unknown):Promise<T> {
  const response=await window.llmWikiApplication.request({path,method:'POST',body:JSON.stringify(input)});
  const value=await response.json<T&{detail?:string;taskId?:string}>();
  if(!response.ok)throw new ReportClientError(value.detail??'unknown',value.taskId);
  return value;
}
export const reportClient={
  tasks:(query:string,state:string,offset:number)=>post<{tasks:Task[];nextOffset:number|null}>('/reports/task-candidates',{query,state,offset}),
  generate:(input:ReportRequest)=>post<Report>('/reports/generate',input),
  list:(query:string)=>post<{reports:Report[]}>('/reports/list',{query}),
  status:(reportId:string)=>post<Report>('/reports/status',{reportId}),
  retry:(reportId:string)=>post<Report>('/reports/retry-save',{reportId}),
  cancel:(reportId:string)=>post<Report>('/reports/cancel',{reportId}),
  cleanup:(reportId:string,baseHash:string,sections:ReportSection[])=>post<CleanupPreview>('/reports/cleanup-preview',{reportId,baseHash,sections}),
  applyEdit:(reportId:string,baseHash:string,sections:ReportSection[],operationId:string,previewHash?:string)=>post<Report>('/reports/apply-edit',{reportId,baseHash,sections,operationId,previewHash}),
  saveCopy:(reportId:string,baseHash:string,sections:ReportSection[],operationId:string,previewHash?:string)=>post<Report>('/reports/save-copy',{reportId,baseHash,sections,operationId,previewHash}),
};
