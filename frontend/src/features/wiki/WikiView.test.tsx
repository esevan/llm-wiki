import {act,fireEvent,render,screen,waitFor,within} from '@testing-library/react';
import {beforeEach,expect,it,vi} from 'vitest';
import {WikiView} from './WikiView';
import type {WikiTurn} from './wikiClient';

const note={path:'policy.md',title:'Finance policy',readable:true,isMoc:false,managed:false,modifiedAt:1};
const citation={id:'S1',path:note.path,title:note.title,revision:'r1',quote:'Written approval required.',images:[]};
const chat=(id:string,user:string,add=false):WikiTurn=>({id,user,createdAt:'2026-12-30T15:00:00Z',savedPath:null,result:{answer:add?'I can propose a new note.':'Get written approval first [S1].',queries:['finance policy'],citations:[citation],graph:{nodes:[note,{path:'quote.md',title:'Quote'}],edges:[{from:'policy.md',to:'quote.md'}]},draft:add?{title:'Wait for approval',body:'I choose to wait.',links:[citation]}:null}});
beforeEach(()=>{document.documentElement.lang='en';});
it('keeps chat, cited graph, reader and explicit new-document approval in the real Wiki view',async()=>{
 const sent:WikiTurn[]=[];
 const request=vi.fn(async (input:{path:string;method?:string;body?:string})=>{
   let body:unknown={};
   if(input.path==='/wiki/chats')body={sessions:[]};
   else if(input.path.startsWith('/wiki/chats?'))body={turns:sent};
   else if(input.path==='/vault/browse')body={notes:[note,{...note,path:'quote.md',title:'Quote'}],folders:[]};
   else if(input.path.startsWith('/knowledge?'))body={path:note.path,markdown:'# Finance policy\n\nWritten approval required.',source_hash:'r1',canonical_locale:'original',served_locale:'original',translated:false};
   else if(input.path==='/wiki/turn'){const v=JSON.parse(input.body!);const t=chat(v.turnId,v.message,v.mode==='add');sent.push(t);body=t;}
   else if(input.path==='/wiki/save'){const v=JSON.parse(input.body!);const t=sent.find(x=>x.id===v.turnId)!;body={path:'Knowledge/Add-ons/Finance policy/Wait for approval.md',result:t.result,indexed:true};}
   return {ok:true,status:200,json:async()=>body};
 });
 window.llmWikiApplication={request} as unknown as typeof window.llmWikiApplication;
 render(<WikiView active/>);
 await screen.findByText('Talk to your Wiki');
 const input=screen.getByRole('textbox',{name:'Ask your Wiki or add a thought…'});
 fireEvent.change(input,{target:{value:'Can I book?'}});fireEvent.click(screen.getByRole('button',{name:'Send'}));
 await screen.findByText(/Get written approval first/);
 await waitFor(()=>expect(request).toHaveBeenCalledWith(expect.objectContaining({path:expect.stringContaining('/knowledge?path=policy.md')})));
 expect(screen.getByRole('button',{name:'Cited: Finance policy'})).toBeInTheDocument();
 fireEvent.click(screen.getByRole('button',{name:'Connected: Quote'}));
 await waitFor(()=>expect(request).toHaveBeenCalledWith(expect.objectContaining({path:expect.stringContaining('/knowledge?path=quote.md')})));
 fireEvent.click(screen.getByRole('button',{name:'+ Add knowledge'}));fireEvent.change(input,{target:{value:'Add my decision: wait.'}});fireEvent.click(screen.getByRole('button',{name:'Send'}));
 await screen.findAllByText('New knowledge · preview');
 expect(request).not.toHaveBeenCalledWith(expect.objectContaining({path:'/wiki/save'}));
 fireEvent.click(screen.getByRole('button',{name:'Add to Wiki'}));
 await screen.findAllByText('Knowledge/Add-ons/Finance policy/Wait for approval.md');
 expect(request).toHaveBeenCalledWith(expect.objectContaining({path:'/wiki/save',body:expect.stringContaining('Wait for approval')}));
 fireEvent.click(screen.getByRole('tab',{name:'Search'}));
 expect(screen.getByRole('tab',{name:'Search'})).toHaveAttribute('aria-selected','true');
 expect(screen.getByRole('textbox',{name:'Search vault'})).toBeInTheDocument();
 fireEvent.click(screen.getByRole('tab',{name:'AI chat'}));
 expect(screen.getByText(/Get written approval first/)).toBeInTheDocument();
 const first=screen.getAllByRole('button',{name:'1 References ↗'})[0];fireEvent.click(first);
 expect(first).toHaveAttribute('aria-pressed','true');
 expect(within(screen.getByRole('group',{name:'Knowledge graph'})).getByRole('button',{name:'Cited: Finance policy'})).toBeInTheDocument();
});
it('opens dated activity evidence without calling the Vault document reader',async()=>{
 const dated:WikiTurn={...chat('event-turn','What changed?'),result:{answer:'Released the sync pipeline [S1].',queries:['activity: 2026-12-24–2026-12-30'],graph:{nodes:[],edges:[]},draft:null,citations:[{id:'S1',path:'activity:work_log:log-1',title:'Sync pipeline',revision:'r1',quote:'Released the sync pipeline.',kind:'activity',activity:{kind:'work_log',eventAt:'2026-12-30T09:00:00-06:00',taskId:'task-1',text:'Released the sync pipeline. Verified delivery.'}}]}};
 const request=vi.fn(async(input:{path:string;method?:string;body?:string})=>({ok:true,status:200,json:async()=>input.path==='/wiki/chats'?{sessions:[]}:input.path==='/vault/browse'?{notes:[],folders:[]}:input.path==='/wiki/turn'?dated:{turns:[]}}));
 window.llmWikiApplication={request} as unknown as typeof window.llmWikiApplication;
 render(<WikiView active/>);
 await screen.findByText('Talk to your Wiki');
 fireEvent.change(screen.getByRole('textbox',{name:'Ask your Wiki or add a thought…'}),{target:{value:'What changed?'}});fireEvent.click(screen.getByRole('button',{name:'Send'}));
 await screen.findByText('Released the sync pipeline. Verified delivery.');
 expect(screen.getByText(/Work activity · work_log · 2026-12-30/)).toBeInTheDocument();
 expect(request).not.toHaveBeenCalledWith(expect.objectContaining({path:expect.stringContaining('/knowledge?path=activity')}));
});

it('sends the selected retrieval scopes, with at least one enabled',async()=>{
 const request=vi.fn(async(input:{path:string;method?:string;body?:string})=>({ok:true,status:200,json:async()=>input.path==='/wiki/chats'?{sessions:[]}:input.path==='/vault/browse'?{notes:[],folders:[]}:input.path==='/wiki/turn'?chat('scope-turn','Question'):{turns:[]}}));
 window.llmWikiApplication={request} as unknown as typeof window.llmWikiApplication;
 render(<WikiView active/>);await screen.findByText('Talk to your Wiki');
 const wiki=screen.getByRole('button',{name:/Wiki search/}),tasks=screen.getByRole('button',{name:/Task search/});
 expect(wiki).toHaveAttribute('aria-pressed','true');expect(tasks).toHaveAttribute('aria-pressed','true');
 fireEvent.click(wiki);expect(tasks).toBeDisabled();expect(wiki).toHaveAttribute('aria-pressed','false');
 fireEvent.change(screen.getByRole('textbox',{name:'Ask your Wiki or add a thought…'}),{target:{value:'Question'}});fireEvent.click(screen.getByRole('button',{name:'Send'}));
 await waitFor(()=>expect(request).toHaveBeenCalledWith(expect.objectContaining({path:'/wiki/turn',body:expect.stringContaining('"scope":{"wiki":false,"tasks":true}')})));
});

it('keeps a pending answer through both Wiki subtab and main navigation, then opens the exact notified turn',async()=>{
 let release!:(value:WikiTurn)=>void;
 const older=chat('older','Previous question');
 const answer={...chat('answer','Background question'),notificationId:'notice'};
 const latest=chat('latest','Later question');
 let saved=[older];
 const request=vi.fn(async(input:{path:string;method?:string;body?:string})=>{
   let body:unknown={};
   if(input.path==='/wiki/chats')body={sessions:[{id:'session',title:'Previous question',updatedAt:'2026-12-30'}]};
   else if(input.path.startsWith('/wiki/chats?'))body={turns:saved};
   else if(input.path==='/vault/browse')body={notes:[],folders:[]};
   else if(input.path==='/wiki/turn'){body=await new Promise<WikiTurn>(resolve=>{release=resolve;});saved=[older,answer];}
   return {ok:true,status:200,json:async()=>body};
 });
 window.llmWikiApplication={request} as unknown as typeof window.llmWikiApplication;
 const refresh=vi.fn();window.addEventListener('llm-wiki:notifications-changed',refresh);
 try {
   const view=render(<WikiView active/>);
   await screen.findByText('Previous question',{selector:'.wiki-user'});
   fireEvent.change(screen.getByRole('textbox',{name:'Ask your Wiki or add a thought…'}),{target:{value:'Background question'}});
   fireEvent.click(screen.getByRole('button',{name:'Send'}));
   fireEvent.click(screen.getByRole('tab',{name:'Search'}));
   view.rerender(<WikiView active={false}/>);
   await act(async()=>release(answer));
   expect(refresh).toHaveBeenCalledOnce();
   expect(request).not.toHaveBeenCalledWith(expect.objectContaining({path:'/notifications/notice/read'}));
   expect(document.querySelector('[data-wiki-turn-id="answer"]')).toBeInTheDocument();
   // Reopening an older notification must focus the exact answer, not latest.
   saved=[older,answer,latest];
   view.rerender(<WikiView active/>);
   act(()=>window.dispatchEvent(new CustomEvent('llm-wiki:open-wiki-answer',{detail:{sessionId:'other-session',turnId:'answer'}})));
   await waitFor(()=>expect(document.querySelector('[data-wiki-turn-id="answer"]')).toHaveClass('active'));
   await waitFor(()=>expect(document.querySelector('[data-wiki-turn-id="latest"]')).toBeInTheDocument());
   expect(screen.getByRole('tab',{name:'AI chat'})).toHaveAttribute('aria-selected','true');
   expect(document.querySelector('[data-wiki-turn-id="latest"]')).not.toHaveClass('active');
 }finally{window.removeEventListener('llm-wiki:notifications-changed',refresh);}
});
it('marks a completed answer read when the user is still in AI chat',async()=>{
 const answer={...chat('answer','Visible question'),notificationId:'notice'};
 const request=vi.fn(async(input:{path:string})=>({ok:true,status:200,json:async()=>input.path==='/wiki/chats'?{sessions:[]}:input.path==='/vault/browse'?{notes:[],folders:[]}:input.path==='/wiki/turn'?answer:{}}));
 window.llmWikiApplication={request} as unknown as typeof window.llmWikiApplication;
 render(<WikiView active/>);await screen.findByText('Talk to your Wiki');
 fireEvent.change(screen.getByRole('textbox',{name:'Ask your Wiki or add a thought…'}),{target:{value:'Visible question'}});
 fireEvent.click(screen.getByRole('button',{name:'Send'}));
 await waitFor(()=>expect(request).toHaveBeenCalledWith(expect.objectContaining({path:'/notifications/notice/read',method:'POST'})));
});

it('preserves a Korean draft across tabs and failed sends without resending during IME composition',async()=>{
 const requests:{turnId:string;message:string}[]=[];
 const request=vi.fn(async(input:{path:string;body?:string})=>{
   if(input.path==='/wiki/turn'){
     const data=JSON.parse(input.body!);requests.push(data);
     if(requests.length<3)return {ok:false,status:503,json:async()=>({detail:'Temporary failure'})};
     return {ok:true,status:200,json:async()=>chat(data.turnId,data.message)};
   }
   return {ok:true,status:200,json:async()=>input.path==='/wiki/chats'?{sessions:[]}:input.path==='/vault/browse'?{notes:[],folders:[]}:{}};
 });
 window.llmWikiApplication={request} as unknown as typeof window.llmWikiApplication;
 render(<WikiView active/>);await screen.findByText('Talk to your Wiki');
 const input=screen.getByRole('textbox',{name:'Ask your Wiki or add a thought…'});
 fireEvent.change(input,{target:{value:'한글 질문'}});
 fireEvent.keyDown(input,{key:'Enter',isComposing:true,keyCode:229});
 expect(requests).toHaveLength(0);
 fireEvent.click(screen.getByRole('tab',{name:'Search'}));
 fireEvent.click(screen.getByRole('tab',{name:'AI chat'}));
 expect(input).toHaveValue('한글 질문');
 fireEvent.keyDown(input,{key:'Enter'});
 await screen.findByText(/Temporary failure/);
 expect(input).toHaveValue('한글 질문');
 fireEvent.click(screen.getByRole('button',{name:'Send'}));
 await waitFor(()=>expect(requests).toHaveLength(2));
 await screen.findByText(/Temporary failure/);
 expect(requests[1].turnId).toBe(requests[0].turnId);
 fireEvent.change(input,{target:{value:'수정한 질문'}});
 fireEvent.click(screen.getByRole('button',{name:'Send'}));
 await screen.findByText('수정한 질문',{selector:'.wiki-user'});
 await waitFor(()=>expect(input).toHaveValue(''));
 expect(requests[2].turnId).not.toBe(requests[1].turnId);
 expect(requests[2].message).toBe('수정한 질문');
});

it('copies exactly the chosen answer Markdown and handles clipboard errors',async()=>{
 const first=chat('first','First question');
 first.result.answer='**First answer** [S1]\n\n```mermaid\nflowchart LR\n A --> B\n```';
 const second=chat('second','Second question');
 const request=vi.fn(async(input:{path:string})=>({ok:true,status:200,json:async()=>input.path==='/wiki/chats'?{sessions:[{id:'session',title:'First question',updatedAt:'2026-12-30'}]}:input.path.startsWith('/wiki/chats?')?{turns:[first,second]}:input.path==='/vault/browse'?{notes:[],folders:[]}:{} }));
 window.llmWikiApplication={request} as unknown as typeof window.llmWikiApplication;
 const clipboard=vi.fn(async(value:string)=>{void value;});clipboard.mockRejectedValueOnce(new Error('Unavailable'));
 const original=Object.getOwnPropertyDescriptor(navigator,'clipboard');
 Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:clipboard}});
 try{
   render(<WikiView active/>);await screen.findByText('First question',{selector:'.wiki-user'});
   const buttons=screen.getAllByRole('button',{name:'Copy answer'});
   expect(buttons).toHaveLength(2);
   fireEvent.click(buttons[0]);await screen.findByText('Copy failed');
   fireEvent.click(buttons[0]);await screen.findByText('Copied');
   expect(clipboard).toHaveBeenLastCalledWith(first.result.answer);
   fireEvent.click(buttons[1]);await waitFor(()=>expect(clipboard).toHaveBeenLastCalledWith(second.result.answer));
 }finally{if(original)Object.defineProperty(navigator,'clipboard',original);else Reflect.deleteProperty(navigator,'clipboard');}
});

it('moves the same draft and pending conversation between popup and full Wiki, and saves a proposed log only on approval',async()=>{
 const proposal={taskId:'task-1',taskTitle:'Sync platform',taskRevision:3,body:'I reviewed the pipeline.'};
 let release!:(value:WikiTurn)=>void;
 const request=vi.fn(async(input:{path:string;body?:string})=>{
   let body:unknown={};
   if(input.path==='/wiki/chats')body={sessions:[]};
   else if(input.path==='/vault/browse')body={notes:[],folders:[]};
   else if(input.path==='/wiki/turn')body=await new Promise<WikiTurn>(r=>release=r);
   else if(input.path==='/wiki/log/save')body={workLog:{...proposal,savedEntryId:'log-1'}};
   return {ok:true,status:200,json:async()=>body};
 });
 window.llmWikiApplication={request} as unknown as typeof window.llmWikiApplication;
 const context={view:'workbench',taskId:'task-1',taskTitle:'Sync platform'};
 const view=render(<><div data-task-detail-modal="true"/><WikiView active={false} popup screenContext={context}/></>);
 await screen.findByText('Talk to your Wiki');
 const input=screen.getByRole('textbox',{name:'Ask your Wiki or add a thought…'});
 fireEvent.change(input,{target:{value:'Record my review'}});
 const attachment=new File(['Test report'],'report.txt',{type:'text/plain'});
 fireEvent.change(document.querySelector('[data-control="wiki-attachment-input"]')!,{target:{files:[attachment]}});
 await screen.findByText('report.txt');
 view.rerender(<><div data-task-detail-modal="true"/><WikiView active popup={false} screenContext={context} expandRevision={1}/></>);
 expect(screen.getByRole('textbox',{name:'Ask your Wiki or add a thought…'})).toBe(input);
 expect(input).toHaveValue('Record my review');
 fireEvent.click(screen.getByRole('button',{name:'Send'}));
 await waitFor(()=>expect(request).toHaveBeenCalledWith(expect.objectContaining({path:'/wiki/turn',body:expect.stringContaining('"taskIds":["task-1"]')})));
 const req=request.mock.calls.find(([x])=>x.path==='/wiki/turn')![0];
 const submitted=JSON.parse(req.body!);
 expect(submitted.attachments[0].data).toBe(btoa('Test report'));
 view.rerender(<><div data-task-detail-modal="true"/><WikiView active={false} popup screenContext={context} expandRevision={1}/></>);
 await act(async()=>release({...chat(submitted.turnId,'Record my review'),result:{...chat('','').result,workLog:proposal,attachments:submitted.attachments}}));
 await screen.findByText('Work log · preview');
 expect(request).not.toHaveBeenCalledWith(expect.objectContaining({path:'/wiki/log/save'}));
 fireEvent.click(screen.getByRole('button',{name:'Add to work log'}));
 await screen.findByText('Saved to work log');
 expect(request).toHaveBeenCalledWith(expect.objectContaining({path:'/wiki/log/save',body:JSON.stringify({turnId:submitted.turnId})}));
});

it('accumulates opened Tasks in the current chat, preserves them after closing Tasks, and restores each session selection',async()=>{
 const tasks=[{id:'a',title:'First Task'},{id:'b',title:'Second Task'},{id:'c',title:'Third Task'}];
 const selections=new Map<string,string[]>([['old-chat',['c']]]);
 const request=vi.fn(async(input:{path:string;body?:string})=>{
   let body:unknown={};
   if(input.path==='/wiki/chats')body={sessions:[{id:'old-chat',title:'Old chat',updatedAt:'2026-12-30'}]};
   else if(input.path.startsWith('/wiki/chats?'))body={turns:[],selectedTasks:tasks.filter(t=>(selections.get('old-chat')??[]).includes(t.id))};
   else if(input.path.startsWith('/wiki/tasks?'))body={tasks};
   else if(input.path==='/wiki/selection'){const v=JSON.parse(input.body!);selections.set(v.sessionId,v.taskIds);body={selectedTasks:tasks.filter(t=>v.taskIds.includes(t.id))};}
   else if(input.path==='/vault/browse')body={notes:[],folders:[]};
   else if(input.path==='/wiki/turn'){const v=JSON.parse(input.body!);body=chat(v.turnId,v.message);}
   return {ok:true,status:200,json:async()=>body};
 });
 window.llmWikiApplication={request} as unknown as typeof window.llmWikiApplication;
 const view=render(<div className="app"><div data-task-detail-modal="true"/><main><WikiView active={false} popup screenContext={{view:'workbench',taskId:'a',taskTitle:'First Task'}}/></main></div>);
 await screen.findByText('Talk to your Wiki');
 await screen.findByRole('button',{name:'Remove Task: First Task'});
 expect(screen.getByRole('button',{name:'Remove Task: Third Task'})).toBeInTheDocument();
 view.rerender(<div className="app"><div data-task-detail-modal="true"/><main><WikiView active={false} popup screenContext={{view:'workbench'}}/></main></div>);
 expect(screen.getByRole('button',{name:'Remove Task: First Task'})).toBeInTheDocument();
 view.rerender(<div className="app"><div data-task-detail-modal="true"/><main><WikiView active={false} popup screenContext={{view:'workbench',taskId:'b',taskTitle:'Second Task'}}/></main></div>);
 await screen.findByRole('button',{name:'Remove Task: Second Task'});
 fireEvent.click(screen.getByRole('button',{name:'Remove Task: Third Task'}));
 fireEvent.click(screen.getByRole('button',{name:/Select Tasks/}));
 const picker=await screen.findByRole('region',{name:'Choose Tasks'});
 await within(picker).findByRole('checkbox',{name:'Third Task'});
 fireEvent.click(within(picker).getByRole('checkbox',{name:'Third Task'}));
 fireEvent.click(within(picker).getByRole('button',{name:'Done'}));
 await waitFor(()=>expect(selections.get('old-chat')).toEqual(['a','b','c']));
 fireEvent.change(screen.getByRole('textbox',{name:'Ask your Wiki or add a thought…'}),{target:{value:'Compare these Tasks'}});
 fireEvent.click(screen.getByRole('button',{name:'Send'}));
 await screen.findByText(/Get written approval first/);
 const sent=JSON.parse(request.mock.calls.find(([r])=>r.path==='/wiki/turn')![0].body!);
 expect(sent.screenContext.taskIds).toEqual(['a','b','c']);
 fireEvent.click(screen.getByRole('button',{name:'+ New chat'}));
 expect(screen.getByRole('button',{name:'Remove Task: Second Task'})).toBeInTheDocument();
 expect(screen.queryByRole('button',{name:'Remove Task: First Task'})).toBeNull();
 fireEvent.click(screen.getByRole('button',{name:'History'}));
 fireEvent.click(screen.getByRole('button',{name:/Old chat/}));
 await screen.findByRole('button',{name:'Remove Task: First Task'});
 expect(screen.getByRole('button',{name:'Remove Task: Third Task'})).toBeInTheDocument();
});

it('renders image and file links in the pending and saved user message, and supports image preview',async()=>{
 let release!:(value:WikiTurn)=>void;
 const request=vi.fn(async(input:{path:string;body?:string})=>{
  let body:unknown={};if(input.path==='/wiki/chats')body={sessions:[]};else if(input.path==='/vault/browse')body={notes:[],folders:[]};else if(input.path==='/wiki/turn')body=await new Promise<WikiTurn>(r=>release=r);
  return {ok:true,status:200,json:async()=>body};
 });
 window.llmWikiApplication={request} as unknown as typeof window.llmWikiApplication;
 render(<WikiView active/>);await screen.findByText('Talk to your Wiki');
 const png='iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jpd0AAAAASUVORK5CYII=';
 const files=[new File([Uint8Array.from(atob(png),c=>c.charCodeAt(0))],'result.png',{type:'image/png'}),new File(['test result'],'result.txt',{type:'text/plain'})];
 fireEvent.change(document.querySelector('[data-control="wiki-attachment-input"]')!,{target:{files}});
 await screen.findByText('result.txt');fireEvent.click(screen.getByRole('button',{name:'Send'}));
 const link=await screen.findByRole('link',{name:'Download: result.txt'});
 expect(link).toHaveAttribute('download','result.txt');expect(link).toHaveAttribute('href','data:text/plain;base64,'+btoa('test result'));
 expect(screen.getByRole('img',{name:'result.png'})).toHaveAttribute('src','data:image/png;base64,'+png);
 const image=screen.getByRole('button',{name:'Enlarge image: result.png'});fireEvent.click(image);
 const dialog=screen.getByRole('dialog',{name:'result.png'});fireEvent.click(within(dialog).getByRole('button',{name:'Close enlarged image'}));
 expect(screen.queryByRole('dialog',{name:'result.png'})).toBeNull();
 const body=JSON.parse(request.mock.calls.find(([r])=>r.path==='/wiki/turn')![0].body!);
 await act(async()=>release({...chat(body.turnId,body.message),result:{...chat('','').result,attachments:body.attachments}}));
 await screen.findByText(/Get written approval first/);
 expect(screen.getByRole('link',{name:'Download: result.png'})).toHaveAttribute('download','result.png');
 expect(screen.getByRole('img',{name:'result.png'})).toHaveAttribute('src','data:image/png;base64,'+png);
});
