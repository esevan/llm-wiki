import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { WikiView } from './WikiView';
import type { WikiTurn } from './wikiClient';

const counts=vi.hoisted(()=>({answers:0,documents:0}));
vi.mock('../../components/AIContent',async importOriginal=>{
  const actual=await importOriginal<typeof import('../../components/AIContent')>();
  return {...actual,AIContent:(props:React.ComponentProps<typeof actual.AIContent>)=>{
    counts.answers++;
    return <actual.AIContent {...props}/>;
  }};
});
vi.mock('../search/VaultMarkdown',async importOriginal=>{
  const actual=await importOriginal<typeof import('../search/VaultMarkdown')>();
  return {...actual,VaultMarkdown:(props:React.ComponentProps<typeof actual.VaultMarkdown>)=>{
    counts.documents++;
    return <actual.VaultMarkdown {...props}/>;
  }};
});

it('keeps a long rendered conversation and reference reader off the keystroke path',async()=>{
  document.documentElement.lang='en';
  const note={path:'policy.md',title:'Finance policy',readable:true,isMoc:false,managed:false,modifiedAt:1};
  const markdown=Array.from({length:8},(_,i)=>'### Decision '+i+'\n\nKeep **the current interface** and verify the result [S1].\n\n| Case | Outcome |\n|---|---|\n| Integration | Reviewed |\n| Regression | Passed |\n').join('\n');
  const nodes=Array.from({length:24},(_,i)=>({path:i===0?note.path:'n'+i+'.md',title:'Note '+i}));
  const turns:WikiTurn[]=Array.from({length:20},(_,i)=>({
    id:'turn-'+i,user:'Question '+i,createdAt:'2026-12-30T15:00:00Z',savedPath:null,
    result:{answer:markdown,citations:[{id:'S1',path:note.path,title:note.title,revision:'r1',quote:'Written approval required.'}],queries:['finance policy'],graph:{nodes,edges:nodes.slice(1).map(n=>({from:note.path,to:n.path}))},draft:null}
  }));
  const request=vi.fn(async(input:{path:string})=>({ok:true,status:200,json:async()=>input.path==='/wiki/chats'?{sessions:[{id:'session',title:'History',updatedAt:'2026-12-30'}]}:input.path.startsWith('/wiki/chats?')?{turns}:input.path==='/vault/browse'?{notes:[note],folders:[]}:input.path.startsWith('/knowledge?')?{path:note.path,markdown:'# Source\n\nWritten approval required.\n\n'+markdown,source_hash:'r1'}:{}}));
  window.llmWikiApplication={request} as unknown as typeof window.llmWikiApplication;
  render(<WikiView active/>);
  await screen.findByText('Question 19');
  await waitFor(()=>expect(document.querySelector('.wiki-source .vault-markdown')).not.toBeNull());
  const input=screen.getByRole('textbox',{name:'Ask your Wiki or add a thought…'});
  const oldAnswers=counts.answers,oldDocuments=counts.documents;
  const timings:number[]=[];
  let value='';
  for(const c of '타이핑성능측정abcdefgh'){
    value+=c;
    const start=performance.now();
    fireEvent.change(input,{target:{value}});
    timings.push(performance.now()-start);
  }
  const sorted=[...timings].sort((a,b)=>a-b);
  const p50=sorted[Math.floor(sorted.length*0.5)],p95=sorted[Math.ceil(sorted.length*0.95)-1];
  console.log('WIKI_TYPING_BENCH',JSON.stringify({turns:turns.length,keystrokes:timings.length,p50:+p50.toFixed(2),p95:+p95.toFixed(2),answerRenders:counts.answers-oldAnswers,documentRenders:counts.documents-oldDocuments}));
  expect(input).toHaveValue(value);
  expect(counts.answers-oldAnswers).toBe(0);
  expect(counts.documents-oldDocuments).toBe(0);
});
