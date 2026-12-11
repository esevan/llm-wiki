import {act,cleanup,fireEvent,render,screen,waitFor} from '@testing-library/react';
import {afterEach,describe,expect,it,vi} from 'vitest';
import type {ApplicationResponse} from '../../types/application';
import {NotepadView} from './NotepadView';

const original=window.llmWikiApplication;
const reply=(ok:boolean,title?:string)=>({ok,status:ok?200:409,json:async()=>({title}),text:async()=>'',body:null}) as ApplicationResponse;
afterEach(()=>{
  cleanup();
  window.llmWikiApplication=original;
  document.documentElement.lang='en';
});

describe('Notepad',()=>{
  it('focuses immediately, ignores Korean composition and Shift+Enter, and saves exactly once',async()=>{
    document.documentElement.lang='ko';
    const request=vi.fn().mockResolvedValue(reply(true,'새 메모'));
    window.llmWikiApplication={request};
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
    expect(JSON.parse(request.mock.calls[0][0].body)).toEqual({operationId:expect.any(String),text:'새 메모\n내용  '});
    await waitFor(()=>expect(input).toHaveValue(''));
    expect(screen.getByRole('status')).toHaveTextContent('Knowledge에 저장했어요. · 새 메모');
  });

  it('retains a draft after an error and after switching tabs, and repeats the same operation on Enter',async()=>{
    const request=vi.fn().mockResolvedValueOnce(reply(false)).mockResolvedValue(reply(true));
    window.llmWikiApplication={request};
    const {rerender}=render(<NotepadView active/>);
    const input=screen.getByRole('textbox',{name:'Notepad'});
    fireEvent.change(input,{target:{value:'Keep exact text.'}});
    fireEvent.keyDown(input,{key:'Enter'});
    expect(await screen.findByRole('alert')).toHaveTextContent('Your note is still here.');
    rerender(<NotepadView active={false}/>);
    rerender(<NotepadView active/>);
    expect(input).toHaveValue('Keep exact text.');
    await act(async()=>{fireEvent.keyDown(input,{key:'Enter'});});
    expect(request.mock.calls[0][0].body).toBe(request.mock.calls[1][0].body);
    expect(input).toHaveValue('');
  });
});
