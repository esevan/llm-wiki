import { act, fireEvent, render, screen, within, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { App } from './App';
// The real Task modal's focus repair is covered under TaskDetail tests;
// jsdom cannot model the browser's inert/focus layout in the whole shell.
vi.mock('../features/workbench/useModalInteraction',()=>({useModalInteraction:()=>{}}));

describe('React shell behavior', () => {
  it('Given the app launches, when React renders, then each current workspace surface is available', () => {
    render(<App />);

    expect(screen.getByRole('heading', { name: 'Your workbench' })).toBeVisible();
    expect(screen.getByRole('heading', { name: 'Wiki' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Your Compass' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'AI setup' })).toBeInTheDocument();
  });

  it('Given an empty workbench, when the shell renders, then direct Capture and Task entry remain available', () => {
    render(<App />);

    expect(screen.getByLabelText('Workbench entry')).toBeRequired();
    expect(screen.getByRole('radio', { name: 'Capture a thought' })).toBeChecked();
    expect(screen.getByRole('radio', { name: 'Register as a Task' })).not.toBeChecked();
  });

  it('Given AI setup, when it renders, then secrets and model routing remain separated', () => {
    render(<App />);

    expect(document.querySelector<HTMLInputElement>('#provider-key')?.type).toBe('password');
    expect(document.querySelectorAll('[data-advanced-task]')).toHaveLength(15);
    expect(document.querySelector('[data-advanced-task="input_screening"]')).not.toBeNull();
    expect(screen.getByText(/never in the vault or app database/i)).toBeInTheDocument();
  });

  it('Given the Workbench is active, when Search is selected, then React owns the visible route', () => {
    render(<App />);

    const searchNavigation = document.querySelector<HTMLButtonElement>('[data-view="search"]');
    expect(searchNavigation).not.toBeNull();
    fireEvent.click(searchNavigation!);

    expect(document.querySelector('#search')).toHaveClass('active');
    expect(document.querySelector('#workbench')).not.toHaveClass('active');
    expect(searchNavigation).toHaveClass('active');
  });

  it('opens the AI panel only in Task detail and retains its draft when the Task closes', async()=>{
    const task={id:'active-task',kind:'task',title:'Review deliverables',state:'in_progress',taskRevision:1,workLog:[],checklist:[],decisions:[],readinessEntries:[]};
    const original=window.llmWikiApplication;
    const request=vi.fn(async(input:{path:string})=>{
      const body=input.path==='/workbench'?{revision:1,activeShortcuts:[],refiningShortcuts:[],categories:[{id:'general',label:'General',items:[task]}]}:input.path==='/tasks/active-task'?task:input.path==='/wiki/chats'?{sessions:[]}:input.path==='/vault/browse'?{notes:[],folders:[]}:input.path==='/wiki/selection'?{selectedTasks:[{id:task.id,title:task.title}]}:undefined;
      if(body!==undefined)return {ok:true,status:200,json:async()=>body,text:async()=>JSON.stringify(body),body:null};
      return original.request(input as never);
    });
    window.llmWikiApplication={request} as never;
    try{
      render(<App/>);
      await screen.findByText('Review deliverables');
      await waitFor(()=>expect(document.querySelector('.app')).not.toHaveAttribute('inert'));
      expect(screen.queryByRole('button',{name:'AI chat'})).toBeNull();
      act(()=>window.dispatchEvent(new CustomEvent('llm-wiki:popup-task-chat',{detail:{taskId:task.id}})));
      expect(screen.queryByRole('complementary',{name:'Wiki AI'})).toBeNull();
      fireEvent.click(screen.getByRole('button',{name:'Open Task'}));
      const toggle=await screen.findByRole('button',{name:'Wiki AI'});
      fireEvent.click(toggle);
      const panel=await screen.findByRole('complementary',{name:'Wiki AI'});
      expect(panel.parentElement).toBe(document.querySelector('.task-detail-modal-layer'));
      const input=within(panel).getByRole('textbox',{name:'Ask your Wiki or add a thought…'});
      await waitFor(()=>expect(input).toBeEnabled());
      fireEvent.change(input,{target:{value:'Unsent draft'}});
      expect(within(panel).getByRole('button',{name:'Remove Task: Review deliverables'})).toBeInTheDocument();
      fireEvent.click(document.querySelector<HTMLButtonElement>('[data-control=task-detail-close]')!);
      await waitFor(()=>expect(screen.queryByRole('complementary',{name:'Wiki AI'})).toBeNull());
      fireEvent.click(screen.getByRole('button',{name:'Wiki'}));
      expect(screen.getByRole('textbox',{name:'Ask your Wiki or add a thought…'})).toBe(input);
      expect(input).toHaveValue('Unsent draft');
      expect(screen.getByRole('button',{name:'Remove Task: Review deliverables'})).toBeInTheDocument();
    }finally{window.llmWikiApplication=original;}
  });

  it('opens Wiki from the global answer notification', () => {
    render(<App />);
    fireEvent.click(document.querySelector<HTMLButtonElement>('[data-view="notepad"]')!);
    act(()=>window.dispatchEvent(new CustomEvent('llm-wiki:open-wiki-answer',{detail:{sessionId:'session',turnId:'turn'}})));
    expect(document.querySelector('#search')).toHaveClass('active');
  });

  it('opens Notepad from the sidebar and focuses its one writing field', () => {
    render(<App />);
    fireEvent.click(screen.getByRole('button', { name: 'Notepad' }));
    expect(screen.getByRole('textbox', { name: 'Notepad' })).toHaveFocus();
    expect(screen.getByRole('button', { name: 'Notepad' })).toHaveAttribute('aria-current', 'page');
  });

  it('keeps one main navigation before the page content across all actual App routes', () => {
    render(<App />);
    const shell = document.querySelector('.app')!;
    const rail = shell.firstElementChild!;
    const main = rail.nextElementSibling!;
    const nav = within(rail as HTMLElement).getByRole('navigation');
    const controls = within(nav).getAllByRole('button');
    const menu = controls.map(button => button.textContent);
    for (const route of ['workbench', 'compass', 'search', 'ai-setup']) {
      const control = controls.find(button => button.dataset.view === route)!;
      control.focus();
      fireEvent.click(control);
      expect(document.querySelector(`#${route}`)).toHaveClass('active');
      expect(shell.firstElementChild).toBe(rail);
      expect(rail.nextElementSibling).toBe(main);
      expect(main.tagName).toBe('MAIN');
      expect(within(rail as HTMLElement).getByRole('navigation')).toBe(nav);
      expect(within(nav).getAllByRole('button').map(button => button.textContent)).toEqual(menu);
      expect(control).toHaveFocus();
      expect(nav.querySelectorAll('[aria-current="page"]')).toHaveLength(1);
      expect(control).toHaveAttribute('aria-current', 'page');
    }
  });

});
