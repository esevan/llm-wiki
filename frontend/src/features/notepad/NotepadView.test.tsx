import {act,cleanup,fireEvent,render,screen,waitFor} from '@testing-library/react';
import {afterEach,describe,expect,it,vi} from 'vitest';
import type {ApplicationResponse} from '../../types/application';
import {NotepadView} from './NotepadView';

const original=window.llmWikiApplication;
const response=(data:object,status=200)=>({ok:status<400,status,json:async()=>data,text:async()=>'',body:null}) as ApplicationResponse;
const reply=(ok:boolean,title?:string)=>response({title},ok?200:409);
const saveBridge=(save:ReturnType<typeof vi.fn>)=>{window.llmWikiApplication={request:args=>args.path==='/notepad/save'?save(args):Promise.resolve(response({notes:[]}))};};
afterEach(()=>{
  cleanup();
  window.llmWikiApplication=original;
  document.documentElement.lang='en';
});

describe('Notepad',()=>{
  it('groups recent notes by day and appends older results without repeating a day header',async()=>{
    const request=vi.fn(async ({path}:{path:string})=>{
      const {searchParams}=new URL(path,'http://localhost');
      return searchParams.has('cursor')?response({notes:[
        {id:'2',title:'Same day',createdDate:'2026-12-15'},
        {id:'3',title:'Older memo',createdDate:'2026-12-14'},
      ],nextCursor:null}):response({notes:[
        {id:'1',title:'Newest memo',createdDate:'2026-12-15'},
      ],nextCursor:'older|cursor'});
    });
    window.llmWikiApplication={request};
    const {container}=render(<NotepadView active/>);
    await screen.findByRole('button',{name:'Newest memo'});
    expect(screen.getByRole('heading',{name:'Dec 15, 2026'})).toBeInTheDocument();
    const list=container.querySelector('.quick-notepad-note-list')!;
    Object.defineProperties(list,{scrollHeight:{value:500},clientHeight:{value:200},scrollTop:{value:280}});
    fireEvent.scroll(list);
    fireEvent.scroll(list);
    await screen.findByRole('button',{name:'Older memo'});
    expect(screen.getAllByRole('heading',{name:'Dec 15, 2026'})).toHaveLength(1);
    expect(screen.getByRole('heading',{name:'Dec 14, 2026'})).toBeInTheDocument();
    expect(screen.getAllByRole('region').map(region=>region.getAttribute('aria-labelledby')).filter(Boolean))
      .toEqual(['notepad-date-2026-12-15','notepad-date-2026-12-14']);
    expect(request).toHaveBeenCalledTimes(2);
    expect(request.mock.calls[1][0].path).toContain('cursor=older%7Ccursor');
    expect(screen.queryByRole('button',{name:'Load older notes'})).not.toBeInTheDocument();
  });

  it('does not append pending older results to a new search',async()=>{
    let resolveOlder:(value:ApplicationResponse)=>void=()=>{};
    const request=vi.fn(({path}:{path:string})=>{
      const {searchParams}=new URL(path,'http://localhost');
      if(searchParams.has('cursor'))return new Promise<ApplicationResponse>(resolve=>{resolveOlder=resolve;});
      return Promise.resolve(searchParams.get('q')?response({notes:[{id:'3',title:'Search result',createdDate:'2026-12-13'}]}):
        response({notes:[{id:'1',title:'Newest memo',createdDate:'2026-12-15'}],nextCursor:'older'}));
    });
    window.llmWikiApplication={request};
    render(<NotepadView active/>);
    fireEvent.click(await screen.findByRole('button',{name:'Load older notes'}));
    fireEvent.change(screen.getByRole('searchbox',{name:'Search notes'}),{target:{value:'result'}});
    await screen.findByRole('button',{name:'Search result'});
    await act(async()=>{resolveOlder(response({notes:[{id:'2',title:'Stale page',createdDate:'2026-12-14'}]}));});
    expect(screen.queryByRole('button',{name:'Stale page'})).not.toBeInTheDocument();
    expect(request.mock.calls[2][0].path).toBe('/notepad/notes?q=result');
  });

  it('focuses immediately, ignores Korean composition and Shift+Enter, and saves exactly once',async()=>{
    document.documentElement.lang='ko';
    const request=vi.fn().mockResolvedValue(reply(true,'새 메모'));
    saveBridge(request);
    render(<NotepadView active/>);
    const input=screen.getByRole('textbox',{name:'메모장'});
    expect(input).toHaveFocus();
    fireEvent.change(input,{target:{value:'새 메모\n내용  '}});
    fireEvent.compositionStart(input);
    fireEvent.keyDown(input,{key:'Enter'});
    fireEvent.compositionEnd(input);
    fireEvent.keyDown(input,{key:'Enter',nativeEvent:{isComposing:true},keyCode:229});
    fireEvent.keyDown(input,{key:'Enter',shiftKey:true});
    expect(request).not.toHaveBeenCalled();
    fireEvent.keyDown(input,{key:'Enter'});
    fireEvent.keyDown(input,{key:'Enter',repeat:true});
    expect(request).toHaveBeenCalledTimes(1);
    expect(request).toHaveBeenCalledWith(expect.objectContaining({path:'/notepad/save',method:'POST'}));
    expect(JSON.parse(request.mock.calls[0][0].body)).toEqual({operationId:expect.any(String),text:'새 메모\n내용  ',organize:true,locale:'ko'});
    await waitFor(()=>expect(input).toHaveValue(''));
    expect(screen.getByRole('status')).toHaveTextContent('Knowledge에 저장했어요. · 새 메모');
  });

  it('uses the shared title field and save action for a new note',async()=>{
    const request=vi.fn().mockResolvedValue(reply(true,'My title'));
    saveBridge(request);
    render(<NotepadView active/>);
    const title=screen.getByRole('textbox',{name:'Note title'});
    fireEvent.change(title,{target:{value:'My title'}});
    fireEvent.change(screen.getByRole('textbox',{name:'Notepad'}),{target:{value:'My body'}});
    fireEvent.click(screen.getByRole('button',{name:'Save'}));
    expect(JSON.parse(request.mock.calls[0][0].body)).toMatchObject({title:'My title',text:'My body',organize:true});
    await waitFor(()=>expect(title).toHaveValue(''));
  });

  it('retains a draft after an error and after switching tabs, and repeats the same operation on Enter',async()=>{
    const request=vi.fn().mockResolvedValueOnce(reply(false)).mockResolvedValue(reply(true));
    saveBridge(request);
    const {rerender}=render(<NotepadView active/>);
    const input=screen.getByRole('textbox',{name:'Notepad'});
    fireEvent.change(input,{target:{value:'Keep exact text.'}});
    fireEvent.keyDown(input,{key:'Enter'});
    expect(await screen.findByRole('alert')).toHaveTextContent('Your text and screenshots are still here.');
    rerender(<NotepadView active={false}/>);
    rerender(<NotepadView active/>);
    expect(input).toHaveValue('Keep exact text.');
    await act(async()=>{fireEvent.keyDown(input,{key:'Enter'});});
    expect(request.mock.calls[0][0].body).toBe(request.mock.calls[1][0].body);
    expect(input).toHaveValue('');
  });
  it('pastes multiple screenshots at their selections and sends stable image identities with the note',async()=>{
    const request=vi.fn().mockResolvedValue(reply(true,'Title'));
    saveBridge(request);
    render(<NotepadView active/>);
    const input=screen.getByRole<HTMLTextAreaElement>('textbox',{name:'Notepad'});
    const a=new File(['image-a'],'a.png',{type:'image/png'});
    const b=new File(['image-b'],'b.png',{type:'image/png'});
    fireEvent.change(input,{target:{value:'Before middle after'}});
    input.setSelectionRange(14,14);
    fireEvent.paste(input,{clipboardData:{items:[],files:[a,b]}});
    expect(input).toHaveValue('Before middle [[screenshot:1]] [[screenshot:2]]after');
    expect(input.selectionStart).toBe('Before middle [[screenshot:1]] [[screenshot:2]]'.length);
    input.setSelectionRange(7,13);
    fireEvent.paste(input,{clipboardData:{items:[{type:'image/png',getAsFile:()=>a}]}});
    await screen.findByRole('img',{name:'[[screenshot:3]]'});
    fireEvent.keyDown(input,{key:'Enter'});
    expect(JSON.parse(request.mock.calls[0][0].body)).toMatchObject({
      text:'Before [[screenshot:3]] [[screenshot:1]] [[screenshot:2]]after',
      attachments:[{id:1,name:'a.png',data:btoa('image-a')},{id:2,name:'b.png',data:btoa('image-b')},{id:3,name:'a.png',data:btoa('image-a')}],
    });
    await waitFor(()=>expect(input).toHaveValue(''));
  });

  it('uses AI on Enter and offers a raw save without resending to AI after failure',async()=>{
    const request=vi.fn().mockResolvedValueOnce(reply(false)).mockResolvedValue(reply(true));
    saveBridge(request);
    render(<NotepadView active/>);
    const input=screen.getByRole('textbox',{name:'Notepad'});
    const png=new File(['image'],'image.png',{type:'image/png'});
    fireEvent.paste(input,{clipboardData:{items:[],files:[png]}});
    await screen.findByRole('img',{name:'[[screenshot:1]]'});
    expect(request).not.toHaveBeenCalled();
    fireEvent.keyDown(input,{key:'Enter'});
    expect(await screen.findByRole('alert')).toHaveTextContent('Your text and screenshots are still here');
    expect(JSON.parse(request.mock.calls[0][0].body)).toMatchObject({organize:true,locale:'en',attachments:[{id:1}]});
    expect(input).toHaveValue('[[screenshot:1]]');
    expect(screen.getByRole('img',{name:'[[screenshot:1]]'})).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:'Save without AI'}));
    expect(JSON.parse(request.mock.calls[1][0].body)).not.toHaveProperty('organize');
    await waitFor(()=>expect(input).toHaveValue(''));
  });

  it('searches only through the memo route and keeps independent edits across top tabs',async()=>{
    const snapshot={id:'memo-1',title:'My note',text:'Original body ![screenshot](assets/picture.png)',hash:'hash-one'};
    const another={id:'memo-2',title:'Other memo',text:'Other body',hash:'hash-two'};
    const request=vi.fn(async ({path,body}:{path:string;body?:string})=>{
      if(path==='/notepad/save')return response({title:'Changed',text:JSON.parse(body!).text,hash:'hash-next'});
      if(path.startsWith('/notepad/note?'))return response(path.endsWith('memo-1')?snapshot:another);
      const filter=new URL(path,'https://app.test').searchParams.get('q');
      return response({notes:filter?[snapshot]:[snapshot,another]});
    });
    window.llmWikiApplication={request};
    render(<NotepadView active/>);
    const composer=screen.getByRole('textbox',{name:'Notepad'});
    fireEvent.change(composer,{target:{value:'Unsent idea'}});
    expect(await screen.findByRole('button',{name:'Other memo'})).toBeVisible();
    const search=screen.getByRole('searchbox',{name:'Search notes'});
    fireEvent.change(search,{target:{value:'original body'}});
    const matchingNote=await screen.findByRole('button',{name:'My note'});
    expect(screen.queryByRole('button',{name:'Other memo'})).not.toBeInTheDocument();
    fireEvent.click(matchingNote);
    const edit=await screen.findByRole('textbox',{name:'Edit note'});
    expect(edit).toHaveValue(snapshot.text);
    fireEvent.change(edit,{target:{value:snapshot.text+'\nA revision'}});
    fireEvent.change(screen.getByRole('textbox',{name:'Note title'}),{target:{value:'Changed'}});
    fireEvent.click(screen.getByRole('tab',{name:'New note'}));
    expect(composer).toHaveValue('Unsent idea');
    fireEvent.click(screen.getByRole('tab',{name:'My note'}));
    expect(edit).toHaveValue(snapshot.text+'\nA revision');
    fireEvent.keyDown(edit,{key:'Enter'});
    const changed=await screen.findByRole('tab',{name:'Changed'});
    expect(changed).toHaveAttribute('aria-selected','true');
    const args=request.mock.calls.find(([args])=>args.path==='/notepad/save')![0];
    expect(JSON.parse(args.body!)).toMatchObject({text:snapshot.text+'\nA revision',edit:{id:'memo-1',expectedHash:'hash-one',title:'Changed'}});
  });

  it('keeps edits when an external change wins and reloads only when asked',async()=>{
    const first={id:'memo-1',title:'My note',text:'Original',hash:'first'};
    const latest={...first,text:'External',hash:'next'};
    let openCount=0;
    const request=vi.fn(async ({path}:{path:string})=>{
      if(path==='/notepad/save')return response({detail:'note_changed',currentHash:'a'.repeat(64)},409);
      if(path.startsWith('/notepad/note?'))return response(++openCount===1?first:latest);
      return response({notes:[first]});
    });
    window.llmWikiApplication={request};
    render(<NotepadView active/>);
    fireEvent.click(await screen.findByRole('button',{name:'My note'}));
    const draft=await screen.findByRole('textbox',{name:'Edit note'});
    fireEvent.change(draft,{target:{value:'My edit'}});
    fireEvent.click(screen.getByRole('button',{name:'Save'}));
    expect(await screen.findByRole('alert')).toHaveTextContent('The saved note changed');
    expect(draft).toHaveValue('My edit');
    fireEvent.click(screen.getByRole('button',{name:'Reload saved version'}));
    await waitFor(()=>expect(screen.getByRole('textbox',{name:'Edit note'})).toHaveValue('External'));
  });

  it('overwrites only after confirmation and requires another click if the original changes again',async()=>{
    const first={id:'memo-1',title:'My note',text:'Original',hash:'0'.repeat(64)};
    const expected:string[]=[];
    const request=vi.fn(async ({path,body}:{path:string;body?:string})=>{
      if(path==='/notepad/save'){
        const pending=JSON.parse(body!);
        expected.push(pending.edit.expectedHash);
        if(expected.length<3)return response({detail:'note_changed',currentHash:String(expected.length).repeat(64)},409);
        return response({title:first.title,text:pending.text,hash:'3'.repeat(64)});
      }
      if(path.startsWith('/notepad/note?'))return response(first);
      return response({notes:[first]});
    });
    window.llmWikiApplication={request};
    render(<NotepadView active/>);
    fireEvent.click(await screen.findByRole('button',{name:'My note'}));
    const draft=await screen.findByRole('textbox',{name:'Edit note'});
    fireEvent.change(draft,{target:{value:'Keep these edits'}});
    fireEvent.click(screen.getByRole('button',{name:'Save'}));
    const firstConfirm=await screen.findByRole('button',{name:'Overwrite with my edits'});
    expect(expected).toEqual(['0'.repeat(64)]);
    fireEvent.click(firstConfirm);
    const secondConfirm=await screen.findByRole('button',{name:'Overwrite with my edits'});
    expect(expected).toEqual(['0'.repeat(64),'1'.repeat(64)]);
    expect(draft).toHaveValue('Keep these edits');
    fireEvent.click(secondConfirm);
    await waitFor(()=>expect(screen.getByRole('status')).toHaveTextContent('Saved to Knowledge'));
    expect(expected).toEqual(['0'.repeat(64),'1'.repeat(64),'2'.repeat(64)]);
    expect(screen.queryByRole('button',{name:'Overwrite with my edits'})).not.toBeInTheDocument();
  });

});
