import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ReportsView } from './ReportsView';
import { reportClient, ReportClientError, type CleanupPreview, type Report } from '../../services/reportClient';

vi.mock('../../services/reportClient',async importOriginal=>({...await importOriginal<typeof import('../../services/reportClient')>(),reportClient:{tasks:vi.fn(),list:vi.fn(),generate:vi.fn(),status:vi.fn(),retry:vi.fn(),cancel:vi.fn(),cleanup:vi.fn(),applyEdit:vi.fn(),saveCopy:vi.fn()}}));

const saved:Report={
  reportId:'fixture',title:'Weekly report',stage:'saved',audience:'Lead',createdAt:'2026-12-01',
  fileHash:'test-hash',markdown:'---\nllm_wiki_kind: report\n---\n\n# Weekly report\n\n## Pilot\n\n- Verified 12 runs.',
  sections:[{id:'a',title:'Pilot',body:'- Verified 12 runs.',toc:false},{id:'b',title:'Internal detail',body:'- Detail from the draft.',toc:false}],
  reviewNotes:[{blockId:'a',title:'Pilot',code:'unsupported_content_omitted'}],
};

describe('ReportsView',()=>{
  beforeEach(()=>{
    vi.clearAllMocks();
    document.documentElement.lang='en';
    vi.mocked(reportClient.tasks).mockResolvedValue({tasks:[{id:'a',title:'Pilot',state:'in_progress',activityAt:'2026-12-01'}],nextOffset:null});
    vi.mocked(reportClient.list).mockResolvedValue({reports:[]});
  });
  afterEach(cleanup);

  it('keeps the default compose path simple and shows notes separately after saving',async()=>{
    vi.mocked(reportClient.generate).mockResolvedValue(saved);
    render(<ReportsView active/>);
    const row=await screen.findByRole('checkbox',{name:/Pilot/});
    expect(screen.queryByRole('button',{name:'Decision'})).not.toBeInTheDocument();
    fireEvent.change(screen.getByLabelText('Recipient'),{target:{value:'Lead'}});
    fireEvent.click(row);
    fireEvent.click(screen.getByRole('button',{name:'Decision'}));
    fireEvent.click(screen.getByRole('button',{name:'Generate and save to Wiki'}));
    await screen.findByText('Verified 12 runs.');
    expect(reportClient.generate).toHaveBeenCalledWith(expect.objectContaining({
      audience:'Lead', locale:'en',periodMode:'week',
      blocks:[expect.objectContaining({type:'task',taskId:'a',intent:'decision',emphasis:''})],
    }));
    expect(within(screen.getByRole('heading',{name:'Pilot'}).closest('article')!).getByText('Unsupported material was omitted.')).toBeVisible();
    const copy=vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:copy}});
    fireEvent.click(screen.getByRole('button',{name:'Copy report'}));
    await screen.findByRole('button',{name:'Copied'});
    expect(copy).toHaveBeenCalledWith('# Weekly report\n\n## Pilot\n\n- Verified 12 runs.');
    fireEvent.click(screen.getByRole('button',{name:'Edit sections'}));
    expect(screen.getByText('Unsupported material was omitted.').closest('aside')).not.toBeNull();
  });

  it('updates durable history stages without opening a draft and reloads them on tab return',async()=>{
    const list=vi.mocked(reportClient.list);
    const queued:Report={...saved,stage:'queued',jobStatus:'queued',sections:null,markdown:null};
    const {rerender}=render(<ReportsView active/>);
    const pilot=await screen.findByRole('checkbox',{name:/Pilot/});
    const history=within(screen.getByRole('region',{name:'Recent reports'}));
    vi.mocked(reportClient.generate).mockResolvedValueOnce(queued);
    vi.mocked(reportClient.status).mockResolvedValue(queued);
    list.mockResolvedValueOnce({reports:[queued]})
      .mockResolvedValueOnce({reports:[{...saved,stage:'queued',jobStatus:'running',generationPhase:'compression'}]})
      .mockResolvedValueOnce({reports:[{...saved,stage:'queued',jobStatus:'running',generationPhase:'tasks'}]})
      .mockResolvedValueOnce({reports:[{...saved,stage:'queued',jobStatus:'running',generationPhase:'extras'}]})
      .mockResolvedValueOnce({reports:[{...saved,stage:'queued',jobStatus:'running',generationPhase:'polish'}]})
      .mockResolvedValueOnce({reports:[{...saved,stage:'save_pending',jobStatus:'running'}]})
      .mockResolvedValue({reports:[{...saved,stage:'save_pending',jobStatus:'failed'}]});
    fireEvent.change(screen.getByLabelText('Recipient'),{target:{value:'Lead'}});
    fireEvent.click(pilot);
    fireEvent.click(screen.getByRole('button',{name:'Generate and save to Wiki'}));
    expect(reportClient.generate).toHaveBeenCalledTimes(1);
    await history.findByRole('button',{name:/Weekly report.*Queued for generation/});
    await history.findByRole('button',{name:/Weekly report.*Compressing long source records/});
    await history.findByRole('button',{name:/Weekly report.*Writing and verifying tasks/});
    await history.findByRole('button',{name:/Weekly report.*Writing additional sections/});
    await history.findByRole('button',{name:/Weekly report.*Connecting the verified sections/});
    await history.findByRole('button',{name:/Weekly report.*Saving draft/});
    rerender(<ReportsView active={false}/>);
    list.mockResolvedValue({reports:[{...saved,stage:'save_pending',jobStatus:'failed'},
      {...saved,reportId:'saved',title:'Older report'}]});
    rerender(<ReportsView active/>);
    await history.findByText(/could not be saved|could not save|saving failed/i);
    expect(history.getByRole('button',{name:/Older report.*Saved to Wiki/})).toBeInTheDocument();
    expect(reportClient.status).toHaveBeenCalledWith(queued.reportId);
    expect(reportClient.generate).toHaveBeenCalledTimes(1);
  });

  it('shows an allowlisted generation diagnostic without exposing raw provider details',async()=>{
    vi.mocked(reportClient.list).mockResolvedValue({reports:[{...saved,stage:'generation_failed'}]});
    vi.mocked(reportClient.status).mockResolvedValue({...saved,stage:'generation_failed',sections:null,reviewNotes:null,markdown:null,
      failureDiagnostic:{stage:'verification',reason:'unknown_claim_id'},request:{
        operationId:'12345678-1234-1234-1234-123456789012',audience:'Lead',tone:'Brief',locale:'en',
        startDate:'2026-11-24',endDate:'2026-12-01',periodMode:'custom',
        blocks:[{type:'task',id:'test',taskId:'t',intent:'report',emphasis:''},
          {type:'extra',id:'summary',title:'Summary draft',instruction:'Be concise',taskIds:null}],
      }});
    render(<ReportsView active/>);
    fireEvent.click(await screen.findByRole('button',{name:/Weekly report/}));
    expect(await screen.findByRole('alert')).toHaveTextContent('Evidence verification: The verifier referred to a claim outside the allowed evidence.');
    expect(screen.getByRole('heading',{name:'Task 1'})).toBeVisible();
    expect(screen.getByRole('heading',{name:'Summary draft'})).toBeVisible();
    expect(screen.getAllByText('No verified content for this section.')).toHaveLength(2);
    expect(screen.queryByRole('button',{name:'Copy report'})).not.toBeInTheDocument();
    expect(screen.getByRole('button',{name:'Retry generation'})).toBeVisible();
  });

  it('puts omissions beside verified and missing sections without making them report body',async()=>{
    vi.mocked(reportClient.list).mockResolvedValue({reports:[saved]});
    vi.mocked(reportClient.status).mockResolvedValue({...saved,sections:[{id:'a',title:'Verified section',body:'Verified content only.',toc:false}],
      reviewNotes:[{blockId:'a',title:'Verified section',code:'invalid_section_omitted'},
        {blockId:'omitted',title:'Missing section',code:'no_supported_content'}]});
    render(<ReportsView active/>);
    fireEvent.click(await screen.findByRole('button',{name:/Weekly report/}));
    const verified=await screen.findByRole('heading',{name:'Verified section'});
    expect(within(verified.closest('article')!).getByText('Verified content only.')).toBeVisible();
    expect(within(verified.closest('article')!).getByText('An invalid part of this section was omitted.')).toBeVisible();
    const omitted=screen.getByRole('heading',{name:'Missing section'});
    expect(within(omitted.closest('article')!).getByText('No supported content; omitted.')).toBeVisible();
  });

  it('distinguishes a missing period record, a verifier omission and missing summary inputs',async()=>{
    vi.mocked(reportClient.list).mockResolvedValue({reports:[saved]});
    vi.mocked(reportClient.status).mockResolvedValue({...saved,stage:'no_reportable_content',sections:[],markdown:null,reviewNotes:[
      {blockId:'older',title:'Older task',code:'no_progress_evidence_period'},
      {blockId:'verify',title:'Verification task',code:'verifier_no_claims'},
      {blockId:'extra',title:'Summary',code:'extra_no_scoped_claims'},
    ]});
    render(<ReportsView active/>);
    fireEvent.click(await screen.findByRole('button',{name:/Weekly report/}));
    const older=await screen.findByRole('heading',{name:'Older task'});
    expect(within(older.closest('article')!).getByText(/outside the selected period/)).toBeVisible();
    expect(screen.getByText('Evidence verification did not confirm any proposed statement.')).toBeVisible();
    expect(screen.getByText('No verified task statements were available in this section’s scope.')).toBeVisible();
    expect(screen.queryByRole('button',{name:'Copy report'})).not.toBeInTheDocument();
  });

  it('retries generation with the exact original input once and keeps the same retry ID after an unknown response',async()=>{
    const prior:Report={...saved,stage:'generation_failed',request:{
      operationId:'12345678-1234-1234-1234-123456789012',audience:'Lead',tone:'Brief',locale:'ko',
      startDate:'2026-11-24',endDate:'2026-12-01',periodMode:'custom',
      blocks:[{type:'task',id:'a',taskId:'a',intent:'decision',emphasis:'Keep this exact'}],
    }};
    vi.mocked(reportClient.list).mockResolvedValue({reports:[prior]});
    vi.mocked(reportClient.status).mockImplementation(async reportId=>reportId===prior.reportId?prior:{...saved,reportId,stage:'queued'});
    let rejectFirst!:(error:Error)=>void;
    const generate=vi.mocked(reportClient.generate);
    generate.mockImplementationOnce(()=>new Promise((_,reject)=>{rejectFirst=reject;}))
      .mockImplementationOnce(async input=>({...saved,reportId:input.operationId,stage:'queued'}));
    render(<ReportsView active/>);
    const history=within(screen.getByRole('region',{name:'Recent reports'}));
    const retry=await history.findByRole('button',{name:'Retry generation'});
    fireEvent.click(retry);
    fireEvent.click(retry);
    await waitFor(()=>expect(generate).toHaveBeenCalledTimes(1));
    const first=generate.mock.calls[0][0];
    expect(first).toEqual({...prior.request,operationId:expect.any(String)});
    expect(first.operationId).not.toBe(prior.request!.operationId);
    await act(async()=>rejectFirst(new Error('unknown')));
    await waitFor(()=>expect(retry).toBeEnabled());
    fireEvent.click(retry);
    await waitFor(()=>expect(generate).toHaveBeenCalledTimes(2));
    expect(generate.mock.calls[1][0]).toEqual(first);
    await waitFor(()=>expect(history.queryByRole('button',{name:'Retry generation'})).not.toBeInTheDocument());
    expect(reportClient.retry).not.toHaveBeenCalled();
  });

  it('retries only saving a validated draft and ignores stale or ineligible history rows',async()=>{
    const failed:Report={...saved,stage:'save_failed',jobStatus:'failed',canRetrySave:true};
    const stale:Report={...failed,reportId:'stale',title:'Stale failure'};
    vi.mocked(reportClient.list).mockResolvedValue({reports:[failed,stale,
      {...failed,reportId:'cancelled',stage:'cancelled'},
      {...failed,reportId:'no-content',stage:'no_reportable_content'},
      {...failed,reportId:'external-edit',stage:'saved',jobStatus:'completed'}]});
    vi.mocked(reportClient.status).mockImplementation(async reportId=>reportId===stale.reportId?{...saved,reportId}:failed);
    vi.mocked(reportClient.retry).mockResolvedValue(saved);
    render(<ReportsView active/>);
    const history=within(screen.getByRole('region',{name:'Recent reports'}));
    const [retry,staleRetry]=await history.findAllByRole('button',{name:'Retry saving'});
    expect(history.getAllByRole('button',{name:'Retry saving'})).toHaveLength(2);
    fireEvent.click(staleRetry);
    await screen.findByRole('region',{name:'Report draft'});
    expect(reportClient.retry).not.toHaveBeenCalled();
    fireEvent.click(retry);
    fireEvent.click(retry);
    await waitFor(()=>expect(reportClient.retry).toHaveBeenCalledTimes(1));
    expect(reportClient.retry).toHaveBeenCalledWith(failed.reportId);
    expect(reportClient.generate).not.toHaveBeenCalled();
  });

  it('deletes a section before cleanup and keeps changes separate from saving',async()=>{
    vi.mocked(reportClient.list).mockResolvedValue({reports:[saved]});
    vi.mocked(reportClient.status).mockResolvedValue(saved);
    vi.mocked(reportClient.cleanup).mockResolvedValue({sections:[saved.sections![0]],previewHash:'same'});
    vi.mocked(reportClient.saveCopy).mockResolvedValue({...saved,reportId:'copy',sections:[saved.sections![0]]});
    render(<ReportsView active/>);
    fireEvent.click(await screen.findByRole('button',{name:/Weekly report/}));
    fireEvent.click(await screen.findByRole('button',{name:'Edit sections'}));
    const detail=screen.getByRole('textbox',{name:'Internal detail'}).closest('section')!;
    fireEvent.click(within(detail).getByRole('button',{name:'Delete section'}));
    fireEvent.click(screen.getByRole('button',{name:'Preview AI cleanup'}));
    await screen.findByText('No changes suggested');
    expect(reportClient.cleanup).toHaveBeenCalledWith('fixture','test-hash',[saved.sections![0]]);
    expect(reportClient.saveCopy).not.toHaveBeenCalled();
    vi.mocked(reportClient.applyEdit).mockRejectedValueOnce(new Error('safe_replace_unavailable'));
    fireEvent.click(screen.getByRole('button',{name:'Save my edits'}));
    fireEvent.click(await screen.findByRole('button',{name:'Save a separate copy instead'}));
    await waitFor(()=>expect(reportClient.saveCopy).toHaveBeenCalledWith('fixture','test-hash',[saved.sections![0]],expect.any(String),undefined));
  });
  it('restores selected tasks, intent, emphasis and layout while confirming historical custom dates',async()=>{
    const prior:Report={...saved,request:{operationId:'prior',audience:'VP',tone:'Use bullets',locale:'ko',periodMode:'custom',startDate:'2025-03-01',endDate:'2025-03-10',blocks:[
      {type:'task',id:'a',taskId:'a',intent:'decision',emphasis:'Talk about risk'},
      {type:'extra',id:'layout',title:'Overall message',instruction:'Lead with the release decision',taskIds:['a']},
      {type:'task',id:'b',taskId:'old-task',intent:'report',emphasis:'Keep the historical caveat'},
    ]}};
    vi.mocked(reportClient.list).mockResolvedValue({reports:[prior]});
    vi.mocked(reportClient.status).mockResolvedValue(prior);
    vi.mocked(reportClient.generate).mockRejectedValueOnce(new ReportClientError('missing_task','old-task')).mockResolvedValueOnce(saved);
    render(<ReportsView active/>);
    fireEvent.click(await screen.findByRole('button',{name:/Weekly report/}));
    fireEvent.click(await screen.findByRole('button',{name:'Reuse settings'}));
    expect(screen.getByLabelText('Recipient')).toHaveValue('VP');
    expect(screen.getByLabelText('Tone')).toHaveValue('Use bullets');
    expect(screen.getByLabelText('Report language')).toHaveValue('ko');
    expect(screen.queryByLabelText('Start date')).not.toBeInTheDocument();
    expect(screen.getByRole('checkbox',{name:/Internal detail/})).toBeChecked();
    const row=screen.getByRole('checkbox',{name:/Pilot/}).closest('.report-task')!;
    expect(within(row as HTMLElement).getByRole('button',{name:'Decision'})).toHaveAttribute('aria-pressed','true');
    expect(within(row as HTMLElement).getByLabelText('Emphasis (optional)')).toHaveValue('Talk about risk');
    expect(screen.getByRole('button',{name:'Generate and save to Wiki'})).toBeDisabled();
    fireEvent.click(screen.getByRole('button',{name:'Keep current dates'}));
    expect(screen.getByRole('button',{name:'One week'})).toHaveAttribute('aria-pressed','true');
    fireEvent.click(screen.getByRole('button',{name:'Reuse settings'}));
    fireEvent.click(screen.getByRole('button',{name:'Use these dates'}));
    expect(screen.getByLabelText('Start date')).toHaveValue('2025-03-01');
    fireEvent.click(screen.getByRole('button',{name:'Generate and save to Wiki'}));
    await screen.findByRole('alert');
    expect(screen.getByRole('alert')).toHaveTextContent('Internal detail');
    expect(reportClient.generate).toHaveBeenLastCalledWith(expect.objectContaining({blocks:prior.request!.blocks}));
    fireEvent.click(screen.getByRole('checkbox',{name:/Internal detail/}));
    fireEvent.click(screen.getByRole('button',{name:'Generate and save to Wiki'}));
    await waitFor(()=>expect(reportClient.generate).toHaveBeenLastCalledWith(expect.objectContaining({
      audience:'VP',locale:'ko',periodMode:'custom',startDate:'2025-03-01',endDate:'2025-03-10',
      blocks:prior.request!.blocks.slice(0,2),
    })));
  });

  it('discards outdated suggestions and preserves the exact reviewed proposal for conflict-copy recovery',async()=>{
    const manual={...saved.sections![0],body:'Edited original'};
    const changed={...manual,body:'Edited and refined'};
    const preview:CleanupPreview={sections:[changed,saved.sections![1]],previewHash:'proposal-1'};
    const omitted={blockId:'gone',title:'Omitted task',code:'no_supported_content'};
    const report={...saved,reviewNotes:[...(saved.reviewNotes??[]),omitted]};
    vi.mocked(reportClient.list).mockResolvedValue({reports:[report]});
    vi.mocked(reportClient.status).mockResolvedValue(report);
    vi.mocked(reportClient.cleanup).mockResolvedValue(preview);
    vi.mocked(reportClient.applyEdit).mockRejectedValue(new Error('external_conflict'));
    vi.mocked(reportClient.saveCopy).mockResolvedValue({...saved,reportId:'safe-copy',sections:preview.sections});
    render(<ReportsView active/>);
    fireEvent.click(await screen.findByRole('button',{name:/Weekly report/}));
    expect(screen.queryByText(/Omitted task/)).not.toBeInTheDocument();
    fireEvent.click(await screen.findByRole('button',{name:'Edit sections'}));
    expect(screen.getByText(/Omitted task/)).toBeInTheDocument();
    const body=screen.getByRole('textbox',{name:'Pilot'});
    fireEvent.change(body,{target:{value:manual.body}});
    fireEvent.click(screen.getByRole('button',{name:'Preview AI cleanup'}));
    await screen.findByText(changed.body);
    expect(reportClient.applyEdit).not.toHaveBeenCalled();
    expect(body).toHaveValue(manual.body);
    fireEvent.change(body,{target:{value:'Newer edits'}});
    expect(screen.queryByRole('button',{name:'Use cleanup'})).not.toBeInTheDocument();
    fireEvent.change(body,{target:{value:manual.body}});
    fireEvent.click(screen.getByRole('button',{name:'Preview AI cleanup'}));
    fireEvent.click(await screen.findByRole('button',{name:'Use cleanup'}));
    await screen.findByText(/not overwritten/,{selector:'p[role=alert]'});
    expect(body).toHaveValue(manual.body);
    expect(reportClient.applyEdit).toHaveBeenCalledWith('fixture','test-hash',preview.sections,expect.any(String),preview.previewHash);
    expect(reportClient.saveCopy).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button',{name:'Save a separate copy instead'}));
    await waitFor(()=>expect(reportClient.saveCopy).toHaveBeenCalledWith('fixture','test-hash',preview.sections,expect.any(String),preview.previewHash));
  });

  it('does not let an old pagination response replace the latest search',async()=>{
    type Candidates=Awaited<ReturnType<typeof reportClient.tasks>>;
    let resolveOlder:(value:Candidates)=>void=()=>{};
    vi.mocked(reportClient.tasks).mockImplementation((query,_state,offset)=>{
      if(offset===1)return new Promise(resolve=>{resolveOlder=resolve;});
      if(query==='new')return Promise.resolve({tasks:[{id:'b',title:'New task',state:'completed',activityAt:'2026-12-01'}],nextOffset:null});
      return Promise.resolve({tasks:[{id:'a',title:'Pilot',state:'in_progress',activityAt:'2026-12-01'}],nextOffset:1});
    });
    render(<ReportsView active/>);
    fireEvent.click(await screen.findByRole('checkbox',{name:/Pilot/}));
    fireEvent.click(await screen.findByRole('button',{name:'Show more'}));
    fireEvent.change(screen.getByRole('textbox',{name:'Search task titles'}),{target:{value:'new'}});
    await screen.findByRole('checkbox',{name:/New task/});
    await act(async()=>resolveOlder({tasks:[{id:'stale',title:'Old page task',state:'completed',activityAt:'2026-12-01'}],nextOffset:2}));
    await waitFor(()=>{
      expect(screen.getByRole('checkbox',{name:/Pilot/})).toBeChecked();
      expect(screen.queryByRole('checkbox',{name:/Old page task/})).not.toBeInTheDocument();
      expect(screen.queryByRole('button',{name:'Show more'})).not.toBeInTheDocument();
    });
  });

  it('identifies an unavailable selected task and keeps the rest of the draft intact',async()=>{
    vi.mocked(reportClient.generate).mockRejectedValue(new ReportClientError('missing_task','a'));
    render(<ReportsView active/>);
    fireEvent.change(screen.getByLabelText('Recipient'),{target:{value:'My lead'}});
    const row=await screen.findByRole('checkbox',{name:/Pilot/});
    fireEvent.click(row);
    fireEvent.change(screen.getByLabelText('Emphasis (optional)'),{target:{value:'Keep this'}});
    fireEvent.click(screen.getByRole('button',{name:'Generate and save to Wiki'}));
    expect(await screen.findByRole('alert')).toHaveTextContent('(Pilot)');
    expect(row).toBeChecked();
    expect(screen.getByLabelText('Recipient')).toHaveValue('My lead');
    expect(screen.getByLabelText('Emphasis (optional)')).toHaveValue('Keep this');
    fireEvent.click(row);
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('retries an unacknowledged generation with the same identity even when reading a different saved draft',async()=>{
    vi.mocked(reportClient.list).mockResolvedValue({reports:[saved]});
    vi.mocked(reportClient.status).mockResolvedValue(saved);
    vi.mocked(reportClient.generate).mockRejectedValueOnce(new Error('transport')).mockResolvedValueOnce(saved);
    render(<ReportsView active/>);
    fireEvent.change(screen.getByLabelText('Recipient'),{target:{value:'Lead'}});
    fireEvent.click(await screen.findByRole('checkbox',{name:/Pilot/}));
    fireEvent.click(screen.getByRole('button',{name:'Generate and save to Wiki'}));
    await screen.findByRole('alert');
    fireEvent.click(await screen.findByRole('button',{name:/Weekly report/}));
    await screen.findByRole('button',{name:'Edit sections'});
    fireEvent.click(screen.getByRole('button',{name:'Generate and save to Wiki'}));
    await waitFor(()=>expect(reportClient.generate).toHaveBeenCalledTimes(2));
    expect(vi.mocked(reportClient.generate).mock.calls[0][0].operationId).toBe(vi.mocked(reportClient.generate).mock.calls[1][0].operationId);
  });

  it('preserves an empty scoped section when its only selected task is removed',async()=>{
    vi.mocked(reportClient.tasks).mockResolvedValue({tasks:[
      {id:'a',title:'Pilot',state:'completed',activityAt:'2026-12-01'},
      {id:'b',title:'Follow-up',state:'refining',activityAt:'2026-12-01'},
    ],nextOffset:null});
    vi.mocked(reportClient.generate).mockResolvedValue(saved);
    render(<ReportsView active/>);
    fireEvent.change(screen.getByLabelText('Recipient'),{target:{value:'Lead'}});
    const pilot=await screen.findByRole('checkbox',{name:/Pilot/});
    fireEvent.click(pilot);
    fireEvent.click(screen.getByRole('checkbox',{name:/Follow-up/}));
    const layout=screen.getByText('Adjust layout').closest('details')!;
    layout.open=true;
    fireEvent(layout,new Event('toggle'));
    fireEvent.change(await screen.findByLabelText('Add a section'),{target:{value:'summary'}});
    const scope=screen.getByText('Limit to selected tasks (optional)').closest('fieldset')!;
    fireEvent.click(within(scope).getByRole('checkbox',{name:'Pilot',hidden:true}));
    fireEvent.click(pilot);
    expect(within(scope).getByText('No tasks remain in this section’s scope.')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:'Generate and save to Wiki'}));
    await screen.findByRole('button',{name:'Edit sections'});
    expect(reportClient.generate).toHaveBeenLastCalledWith(expect.objectContaining({blocks:[
      expect.objectContaining({type:'task',taskId:'b'}),expect.objectContaining({type:'extra',taskIds:[]}),
    ]}));
    const reset=scope.querySelector('button')!;
    fireEvent.click(reset);
    fireEvent.click(screen.getByRole('button',{name:'Generate and save to Wiki'}));
    await waitFor(()=>expect(reportClient.generate).toHaveBeenLastCalledWith(expect.objectContaining({blocks:[
      expect.objectContaining({type:'task',taskId:'b'}),expect.objectContaining({type:'extra',taskIds:null}),
    ]})));
  });

  it('localizes only untouched preset fields when report language changes',async()=>{
    vi.mocked(reportClient.generate).mockResolvedValue(saved);
    render(<ReportsView active/>);
    fireEvent.change(screen.getByLabelText('Recipient'),{target:{value:'Lead'}});
    fireEvent.click(await screen.findByRole('checkbox',{name:/Pilot/}));
    const layout=screen.getByText('Adjust layout').closest('details')!;
    layout.open=true;
    fireEvent(layout,new Event('toggle'));
    const select=await screen.findByLabelText('Add a section');
    for(const value of ['summary','takeaway','toc'])fireEvent.change(select,{target:{value}});
    const title=screen.getByDisplayValue('Executive summary');
    fireEvent.change(title,{target:{value:'Keep my title'}});
    const instruction=screen.getByDisplayValue('Select the two most useful facts.');
    fireEvent.change(instruction,{target:{value:'Keep my instruction'}});
    fireEvent.change(screen.getByLabelText('Report language'),{target:{value:'ko'}});
    fireEvent.click(screen.getByRole('button',{name:'Generate and save to Wiki'}));
    await waitFor(()=>expect(reportClient.generate).toHaveBeenCalledWith(expect.objectContaining({
      locale:'ko',blocks:[
        expect.objectContaining({type:'task',taskId:'a'}),
        expect.objectContaining({type:'extra',title:'Keep my title',instruction:'성과와 결정 요청을 최대 세 항목으로 고르세요.'}),
        expect.objectContaining({type:'extra',title:'핵심 요점',instruction:'Keep my instruction'}),
        expect.objectContaining({type:'toc',title:'목차',instruction:'글머리표 목록'}),
      ],
    })));
  });

  it('reopens a durable snapshot for separate-copy recovery without reading or replacing the changed file',async()=>{
    const conflict:Report={...saved,stage:'external_conflict',fileHash:null,markdown:null,copyBaseHash:'last-known-hash'};
    vi.mocked(reportClient.list).mockResolvedValue({reports:[conflict]});
    vi.mocked(reportClient.status).mockResolvedValue(conflict);
    vi.mocked(reportClient.saveCopy).mockResolvedValue({...saved,reportId:'saved-copy'});
    render(<ReportsView active/>);
    fireEvent.click(await screen.findByRole('button',{name:/Weekly report/}));
    const recover=await screen.findByRole('button',{name:'Edit last saved snapshot as a copy'});
    expect(screen.queryByText('Verified 12 runs.')).not.toBeInTheDocument();
    expect(screen.queryByRole('button',{name:'Copy report'})).not.toBeInTheDocument();
    fireEvent.click(recover);
    expect(screen.getByText(/not the current Wiki file/)).toBeInTheDocument();
    expect(screen.queryByRole('button',{name:'Preview AI cleanup'})).not.toBeInTheDocument();
    expect(screen.queryByRole('button',{name:'Save my edits'})).not.toBeInTheDocument();
    fireEvent.change(screen.getByRole('textbox',{name:'Pilot'}),{target:{value:'Recovered edit'}});
    fireEvent.click(screen.getByRole('button',{name:'Save a separate copy instead'}));
    await waitFor(()=>expect(reportClient.saveCopy).toHaveBeenCalledWith('fixture','last-known-hash',
      [{...saved.sections![0],body:'Recovered edit'},saved.sections![1]],expect.any(String),undefined));
    expect(reportClient.cleanup).not.toHaveBeenCalled();
    expect(reportClient.applyEdit).not.toHaveBeenCalled();
  });

  it('retains a custom TOC formatting instruction when the output language changes',async()=>{
    vi.mocked(reportClient.generate).mockResolvedValue(saved);
    render(<ReportsView active/>);
    fireEvent.change(screen.getByLabelText('Recipient'),{target:{value:'Lead'}});
    fireEvent.click(await screen.findByRole('checkbox',{name:/Pilot/}));
    const layout=screen.getByText('Adjust layout').closest('details')!;
    layout.open=true;
    fireEvent(layout,new Event('toggle'));
    fireEvent.change(await screen.findByLabelText('Add a section'),{target:{value:'toc'}});
    const instruction=screen.getByDisplayValue('Bulleted list');
    fireEvent.change(instruction,{target:{value:'Numbered list'}});
    fireEvent.change(screen.getByLabelText('Report language'),{target:{value:'ko'}});
    fireEvent.click(screen.getByRole('button',{name:'Generate and save to Wiki'}));
    await waitFor(()=>expect(reportClient.generate).toHaveBeenCalledWith(expect.objectContaining({locale:'ko',blocks:[
      expect.objectContaining({type:'task',taskId:'a'}),expect.objectContaining({type:'toc',title:'목차',instruction:'Numbered list'}),
    ]})));
  });

  it('renders the selected TOC presentation using only the actual ordered sections',async()=>{
    const toc:Report={...saved,sections:[{id:'toc',title:'Contents',body:'Invented heading',toc:true},...saved.sections!],
      request:{operationId:'historical',audience:'Lead',tone:'Short',locale:'en',periodMode:'week',startDate:'2026-12-01',endDate:'2026-12-07',
        blocks:[{type:'toc',id:'toc',title:'Contents',instruction:'Numbered list.'}]},
    };
    vi.mocked(reportClient.list).mockResolvedValue({reports:[toc]});
    vi.mocked(reportClient.status).mockResolvedValue(toc);
    render(<ReportsView active/>);
    fireEvent.click(await screen.findByRole('button',{name:/Weekly report/}));
    const contents=(await screen.findByRole('heading',{name:'Contents'})).closest('article')!;
    expect(contents.querySelector('ol')).not.toBeNull();
    expect(within(contents).getAllByRole('listitem').map(item=>item.textContent)).toEqual(['Pilot','Internal detail']);
    expect(within(contents).queryByText('Invented heading')).not.toBeInTheDocument();
  });

  it('refreshes an acknowledged in-flight report immediately and on window resume without waiting for its poll timer',async()=>{
    const pending:Report={...saved,stage:'generating',title:'',sections:undefined,reviewNotes:undefined,markdown:null};
    const final:Report={...pending,stage:'no_reportable_content',title:'No result',sections:[],
      reviewNotes:[{blockId:'a',title:'Pilot',code:'no_supported_content'}]};
    vi.mocked(reportClient.generate).mockResolvedValue(pending);
    vi.mocked(reportClient.status).mockResolvedValueOnce(pending).mockResolvedValueOnce(final);
    render(<ReportsView active/>);
    fireEvent.change(screen.getByLabelText('Recipient'),{target:{value:'Lead'}});
    fireEvent.click(await screen.findByRole('checkbox',{name:/Pilot/}));
    vi.useFakeTimers();
    try {
      await act(async()=>fireEvent.click(screen.getByRole('button',{name:'Generate and save to Wiki'})));
      expect(reportClient.status).toHaveBeenCalledTimes(1);
      expect(screen.getByRole('region',{name:'Report draft'})).toHaveAttribute('data-report-stage','generating');
      await act(async()=>document.dispatchEvent(new Event('visibilitychange')));
      expect(reportClient.status).toHaveBeenCalledTimes(2);
      const reader=screen.getByRole('region',{name:'Report draft'});
      expect(reader).toHaveAttribute('data-report-id',final.reportId);
      expect(reader).toHaveAttribute('data-report-stage','no_reportable_content');
      expect(within(reader).getByText('No supported content; omitted.')).toBeInTheDocument();
      expect(within(reader).queryByRole('button',{name:'Copy report'})).not.toBeInTheDocument();
    } finally {vi.useRealTimers();}
  });

});
