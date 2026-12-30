// Actual React UI, synthetic read-only references; never connects to the user's Vault or provider.
import {createRoot} from 'react-dom/client';
import {Sidebar} from '../app/Sidebar';
import {WikiView} from '../features/wiki/WikiView';
import type {WikiTurn} from '../features/wiki/wikiClient';
import '../theme/tokens.css';
import '../theme/legacy-components.css';
import '../theme/refresh.css';
const params=new URLSearchParams(location.search);
const proposal=params.has('proposal');
const popup=params.has('popup')||location.pathname.includes('popup');
const english=params.get('lang')==='en';
document.documentElement.lang=english?'en':'ko';
const refs=[
 {id:'S1',path:'Architecture/Agents.md',title:'선언형 Agent 설계',revision:'r1',quote:'Native는 입출력 계약만 알고 있어야 한다.',images:[]},
 {id:'S2',path:'Architecture/Contracts.md',title:'입출력 Contract',revision:'r2',quote:'입출력 형식은 고정한다.',images:[]},
 {id:'S3',path:'Architecture/Evaluation.md',title:'평가 루프',revision:'r3',quote:'기능의 최종 결과를 평가한다.',images:[]},
];
const nodes=[...refs.map(r=>({path:r.path,title:r.title})),{path:'Architecture/Fast.md',title:'Fast Profile'},{path:'Reports.md',title:'보고서'},{path:'UI.md',title:'UI 설계'}];
const graph={nodes,edges:[{from:refs[0].path,to:refs[1].path},{from:refs[1].path,to:refs[2].path},{from:refs[2].path,to:refs[0].path},{from:refs[0].path,to:'Reports.md'},{from:refs[1].path,to:'Architecture/Fast.md'},{from:refs[2].path,to:'UI.md'}]};
const answer='**핵심은 개선 루프 자체를 짧게 만드는 것이었어.**\n\n예전에는 프롬프트를 바꿀 때마다 네이티브 코드와 빌드를 수정했지만, 이제 실행 경로와 입출력 정의가 분리됐어. [S1] [S2]\n\n```mermaid\nflowchart LR\n  Native --> Controller --> Workflow\n```\n\n이제 AI가 기능 단위로 개선안을 비교하고 반복할 수 있어. [S3]';
const turn: WikiTurn={id:'review',createdAt:'2026-12-30T15:00:00Z',user:proposal?'품질 검증은 기능 단위의 최종 출력으로만 하기로 했어.':'왜 agent를 선언형 구조로 바꿨더라?',savedPath:null,result:{answer:proposal?'기존 문서는 그대로 유지하고 새 결정으로 연결할게.':answer,citations:refs,queries:['선언형 agent','contract','testability'],graph,draft:proposal?{title:'기능 단위 최종 출력 검증',body:'## 결정\n\n나는 사용자에게 노출되는 기능 단위의 최종 출력을 평가한다. Workflow를 변경해도 같은 기준으로 비교한다.',links:[refs[1],refs[2]]}:null}};
if(english){
  const titles=['Declarative agent','Input/output contract','Evaluation loop'];
  const quotes=['Native should know only the input/output contract.','Keep the input/output shape fixed.','Evaluate the final feature result.'];
  refs.forEach((r,i)=>{r.title=titles[i];r.quote=quotes[i]});
  nodes.forEach((n,i)=>{n.title=titles[i]||['Fast profile','Reports','UI design'][i-3]});
  turn.user=proposal?'I decided to evaluate only the final feature output.':'Why did we move to declarative agents?';
  turn.result.queries=['declarative agent','contract','testability'];
  turn.result.answer=proposal?'The new decision can be added without changing existing documents.':'**The goal was to shorten the improvement loop.**\n\nPreviously each prompt change required native code changes and a rebuild. Execution routes and contracts are now separate. [S1] [S2]\n\n```mermaid\nflowchart LR\n Native --> Controller --> Workflow\n```\n\nAI can compare and iterate feature-level improvements. [S3]';
  if(turn.result.draft){turn.result.draft.title='Evaluate final feature output';turn.result.draft.body='I evaluate the final user-facing feature output using the same criteria even when the workflow changes.';}
}
if(popup){turn.user=english?'What should I do next? Record the review I completed.':'다음 할 일 추천해줘. 오늘 리뷰한 것도 작업로그에 남겨줘.';turn.result.answer=english?'Next, run the compatibility regression and compare the results. I prepared today’s review as a work log.':'다음은 호환성 회귀 테스트를 실행하고 결과를 비교하면 돼. 오늘 검토한 내용은 작업로그로 정리했어.';turn.result.workLog={taskId:'fixture-task',taskTitle:english?'Agent architecture review':'Agent 아키텍처 검토',taskRevision:3,body:english?'I reviewed the agent contract and extracted the reusable controller.':'입출력 계약을 검토하고 공통 Controller를 분리했다.'};}
window.llmWikiApplication={async request(req){const u=new URL(req.path,location.origin);let body:unknown={};
if(u.pathname==='/wiki/chats')body=u.searchParams.has('sessionId')?{turns:[turn]}:{sessions:[{id:'review-session',title:'Agent 아키텍처 회고',updatedAt:'2026-12-30T15:00:00Z'}]};
if(u.pathname==='/vault/browse')body={notes:nodes.map(n=>({...n,readable:true,managed:false,isMoc:false,modifiedAt:0})),folders:['Architecture']};
if(u.pathname==='/knowledge')body={path:u.searchParams.get('path'),source_hash:'r1',markdown:'# 선언형 Agent 설계\n\n## 왜 바꿨나\n\nAgent의 행동은 agent.md에서 정의한다. Native는 입출력 계약만 알고 있어야 한다. 프로파일로 실행 경로를 바꿔 실험할 수 있다.\n\n## 연결된 문서\n\n- [[Contracts|입출력 Contract]]\n- [[Evaluation|평가 루프]]',canonical_locale:'original',served_locale:'original',translated:false};
if(english&&u.pathname==='/wiki/chats'&&!u.searchParams.has('sessionId'))body={sessions:[{id:'review-session',title:'Agent architecture retrospective',updatedAt:'2026-12-30T15:00:00Z'}]};
if(english&&u.pathname==='/knowledge')body={path:u.searchParams.get('path'),source_hash:'r1',markdown:'# Declarative agent design\n\n## Why change?\n\nNative should know only the input/output contract. Experiment by changing a profile.\n\n## Linked notes\n\n- [[Contracts|Input/output Contract]]\n- [[Evaluation|Evaluation loop]]',canonical_locale:'original',served_locale:'original',translated:false};
return {ok:true,status:200,json:async<T,>()=>body as T,text:async()=>JSON.stringify(body),body:null};}};
createRoot(document.getElementById('root')!).render(<div className="app"><Sidebar activeView="search" onSelectView={()=>{}}/><main><WikiView active={!popup} popup={popup} screenContext={popup?{view:"workbench",taskId:"fixture-task",taskTitle:english?"Agent architecture review":"Agent 아키텍처 검토"}:undefined}/></main></div>);
