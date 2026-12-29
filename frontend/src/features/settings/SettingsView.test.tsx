import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { SettingsView } from './SettingsView';

describe('Chat connection scopes',()=>{
  it('loads, saves and clears the optional local user profile', async () => {
    const request = vi.fn().mockImplementation(input => {
      const profile = input.method === 'PUT' ? JSON.parse(input.body) : { name: 'Evan', aliases: ['Rain'] };
      return Promise.resolve({ ok: true, status: 200, json: async () => input.path === '/settings/profile' ? profile : { connections: [] } });
    });
    document.documentElement.lang = 'en';
    window.llmWikiApplication = { request };
    render(<SettingsView active />);
    const name = screen.getByLabelText('Name (optional)');
    const aliases = screen.getByLabelText('Nicknames and aliases (optional)');
    await waitFor(() => expect(name).toHaveValue('Evan'));
    expect(aliases).toHaveValue('Rain');
    fireEvent.change(name, { target: { value: ' Evan Park ' } });
    fireEvent.change(aliases, { target: { value: 'Rain, 박은수, ' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save profile' }));
    await waitFor(() => expect(request).toHaveBeenCalledWith({path:'/settings/profile',method:'PUT',body:JSON.stringify({name:'Evan Park',aliases:['Rain','박은수']})}));
    expect(await screen.findByText('Profile saved. Applies to new AI requests.')).toBeInTheDocument();
    fireEvent.change(name, { target: { value: '' } });
    fireEvent.change(aliases, { target: { value: '' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save profile' }));
    await waitFor(() => expect(request).toHaveBeenCalledWith({path:'/settings/profile',method:'PUT',body:JSON.stringify({name:'',aliases:[]})}));
  });

  it('opts in to experimental fast mode explicitly and restores it on reload', async () => {
    let stored = 'default';
    const profiles = ['default', 'fast', 'custom'];
    const request = vi.fn().mockImplementation((input: { path: string; method?: string; body?: string }) => {
      if (input.path === '/settings/agent-profile') {
        if (input.method === 'PUT') stored = JSON.parse(input.body!).agentProfile;
        return Promise.resolve({ ok: true, json: async () => ({ agentProfile: stored, profiles, configPath: "/home/user/.llm-workbench/agents.conf" }) });
      }
      return Promise.resolve({ ok: true, json: async () => ({ connections: [] }) });
    });
    document.documentElement.lang = 'en';
    window.llmWikiApplication = { request };
    const view = render(<SettingsView active />);
    const select = screen.getByLabelText('Agent profile');
    const save = screen.getByRole('button', { name: 'Save agent profile' });
    await waitFor(() => expect(select).toBeEnabled());
    expect(select).toHaveValue('default');
    expect(save).toBeDisabled();
    expect(screen.getByRole('option', { name: 'custom' })).toBeInTheDocument();
    expect(screen.getByText('/home/user/.llm-workbench/agents.conf')).toBeInTheDocument();
    profiles.push('another-profile');
    fireEvent.click(screen.getByRole('button', { name: 'Reload profiles' }));
    await screen.findByRole('option', { name: 'another-profile' });
    expect(document.querySelector('#agent-profile-help')).toHaveTextContent('reference investigation, Knowledge drafts and revisions, and report generation');
    fireEvent.change(select, { target: { value: 'fast' } });
    expect(request).not.toHaveBeenCalledWith(expect.objectContaining({path:'/settings/agent-profile',method:'PUT'}));
    fireEvent.click(save);
    await waitFor(() => expect(request).toHaveBeenCalledWith({path:'/settings/agent-profile',method:'PUT',body:JSON.stringify({agentProfile:'fast'})}));
    expect(await screen.findByText('Agent profile saved. Applies to new refinements.')).toBeInTheDocument();
    view.unmount();
    render(<SettingsView active />);
    const restored = screen.getByLabelText('Agent profile');
    await waitFor(() => expect(restored).toHaveValue('fast'));
    fireEvent.change(restored, { target: { value: 'default' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save agent profile' }));
    await waitFor(() => expect(request).toHaveBeenCalledWith({path:'/settings/agent-profile',method:'PUT',body:JSON.stringify({agentProfile:'default'})}));
  });

  it('opens a profile picker, handles cancellation and rejection, and requires saving a successful import', async () => {
    let imported = false;
    const request = vi.fn().mockImplementation((input: {path:string; method?:string; body?:string}) => {
      if (input.path === '/settings/agent-profile/import') {
        const {filename} = JSON.parse(input.body!);
        imported = filename === 'custom.conf';
        return Promise.resolve({ok: imported, json: async () => imported
          ? {agentProfile:'default',profiles:['default','fast','custom'],importedProfile:'custom'}
          : {detail:'Unknown feature'}});
      }
      if (input.path === '/settings/agent-profile') return Promise.resolve({ok:true,json:async()=>({agentProfile:input.method==='PUT'?'custom':'default',profiles: imported?['default','fast','custom']:['default','fast']})});
      return Promise.resolve({ok:true,json:async()=>({connections:[]})});
    });
    window.llmWikiApplication = {request};
    document.documentElement.lang = 'en';
    render(<SettingsView active />);
    const select = screen.getByLabelText('Agent profile');
    const importButton = screen.getByRole('button',{name:'Import .conf'});
    const picker = screen.getByLabelText('Import .conf') as HTMLInputElement;
    const save = screen.getByRole('button',{name:'Save agent profile'});
    await waitFor(()=>expect(importButton).toBeEnabled());
    const nativePicker = vi.spyOn(picker,'click');
    fireEvent.click(importButton);
    expect(nativePicker).toHaveBeenCalledOnce();
    expect(picker).toHaveAttribute('accept','.conf');
    fireEvent.change(picker,{target:{files:[]}});
    expect(request).not.toHaveBeenCalledWith(expect.objectContaining({path:'/settings/agent-profile/import'}));
    fireEvent.change(picker,{target:{files:[new File(['agents: {}'],'bad.conf')]}});
    expect(await screen.findByText('Could not import profile. Current profile is unchanged.')).toBeInTheDocument();
    expect(screen.getByText('Unknown feature')).toBeInTheDocument();
    expect(select).toHaveValue('default');
    expect(save).toBeDisabled();
    fireEvent.change(picker,{target:{files:[new File(['agents: {}'],'custom.conf')]}});
    expect(await screen.findByText('Profile imported and selected. Save to activate it.')).toBeInTheDocument();
    expect(select).toHaveValue('custom');
    expect(save).toBeEnabled();
    expect(request).not.toHaveBeenCalledWith(expect.objectContaining({path:'/settings/agent-profile',method:'PUT'}));
    expect(request).toHaveBeenCalledWith({path:'/settings/agent-profile/import',method:'POST',body:JSON.stringify({filename:'custom.conf',data:btoa('agents: {}')})});
    fireEvent.click(save);
    await waitFor(()=>expect(request).toHaveBeenCalledWith({path:'/settings/agent-profile',method:'PUT',body:JSON.stringify({agentProfile:'custom'})}));
    expect(await screen.findByText('Agent profile saved. Applies to new refinements.')).toBeInTheDocument();
  });

  it('shows localized agent profile copy and permits retry after a malformed config', async () => {
    let attempts = 0;
    const request = vi.fn().mockImplementation((input: { path: string; method?: string }) => {
      if (input.path === '/settings/agent-profile') {
        attempts++;
        const body = attempts > 1 ? {agentProfile:'default',profiles:['default','fast']} : {detail:'Check agents.conf'};
        return Promise.resolve({ ok: attempts > 1, json: async () => body });
      }
      return Promise.resolve({ ok: true, json: async () => ({ connections: [] }) });
    });
    window.llmWikiApplication = { request };
    document.documentElement.lang = 'ko';
    render(<SettingsView active />);
    const select = screen.getByLabelText('에이전트 프로필 선택');
    expect(await screen.findByText('에이전트 프로필을 불러오지 못했습니다.')).toBeInTheDocument();
    expect(screen.getByText('Check agents.conf')).toBeInTheDocument();
    expect(select).toBeDisabled();
    const section = select.closest('section');
    expect(section).not.toBeNull();
    fireEvent.click(Array.from(section!.querySelectorAll('button')).find(button => button.textContent === '다시 시도')!);
    await waitFor(() => expect(select).toBeEnabled());
    expect(select).toHaveValue('default');
    document.documentElement.lang = 'en';
  });

  it('uses the selected locale for the API key privacy note', async () => {
    const request = vi.fn().mockResolvedValue({ok:true,status:200,text:async()=>'',json:async()=>({connections:[]})});
    window.llmWikiApplication = { request };
    document.documentElement.lang = 'ko';
    render(<SettingsView active/>);
    expect(await screen.findByText('API 키는 이 기기의 로컬 설정 파일에만 저장됩니다. Vault나 앱 데이터베이스에는 저장되지 않습니다.')).toBeInTheDocument();
    document.documentElement.lang = 'en';
  });

  it.each(['ko','en'])('labels Context Size honestly in %s with editable KiB bounds',async lang=>{
    window.llmWikiApplication={request:vi.fn().mockResolvedValue({ok:true,json:async()=>({connections:[]})})};
    document.documentElement.lang=lang;render(<SettingsView active/>);
    const input=screen.getByLabelText('Context Size (KiB)') as HTMLInputElement;
    expect(input).toHaveValue(64);expect(input).toHaveAttribute('step','1');expect(input).toHaveAttribute('min','1');expect(input).toHaveAttribute('max','32768');
    fireEvent.change(input,{target:{value:'96'}});expect(input).toHaveValue(96);
    expect(document.querySelector('#provider-context-size-help')).toHaveTextContent(lang==='ko'?'토큰 수가 아닙니다':'not tokens');
    document.documentElement.lang='en';
  });

  it('shows a localized required timeout with whole-second bounds', async () => {
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue({ ok: true, json: async () => ({ connections: [] }) }) };
    document.documentElement.lang = 'ko';
    render(<SettingsView active />);
    const timeout = screen.getByLabelText('AI 요청 Timeout (초)');
    expect(timeout).toHaveValue(180);
    expect(timeout).toBeRequired();
    expect(timeout).toHaveAttribute('min', '1');
    expect(timeout).toHaveAttribute('max', '3600');
    expect(timeout).toHaveAttribute('step', '1');
    fireEvent.change(timeout, { target: { value: '0' } });
    expect((timeout as HTMLInputElement).checkValidity()).toBe(false);
    fireEvent.change(timeout, { target: { value: '600' } });
    expect((timeout as HTMLInputElement).checkValidity()).toBe(true);
    document.documentElement.lang = 'en';
    await screen.findByLabelText('AI request timeout (seconds)');
    expect(timeout).toHaveValue(600);
  });

  it('uses the shared Codex home by default and saves an explicit alternate only on request', async () => {
    const request = vi.fn().mockImplementation((input: { path: string; method?: string }) => {
      if (input.path === '/settings/vault') return Promise.resolve({ ok: true, status: 200, json: async () => ({ path: '/vault' }) });
      if (input.path === '/settings/codex-home' && !input.method) return Promise.resolve({ ok: true, status: 200, json: async () => ({ mode: 'default', defaultPath: '/Users/me/.codex', alternatePath: null }) });
      if (input.path === '/settings/codex-home') return Promise.resolve({ ok: true, status: 200, json: async () => ({ mode: 'alternate', defaultPath: '/Users/me/.codex', alternatePath: '/Volumes/team-codex' }) });
      return Promise.resolve({ ok: true, status: 200, text: async () => '', json: async () => ({ connections: [] }) });
    });
    window.llmWikiApplication = { request };
    render(<SettingsView active />);
    expect(await screen.findByText('/Users/me/.codex')).toBeInTheDocument();
    fireEvent.click(screen.getByLabelText('Use a different Codex home for LLM Wiki'));
    fireEvent.change(screen.getByLabelText('Alternate Codex home'), { target: { value: '/Volumes/team-codex' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save Codex home' }));
    await waitFor(() => expect(request).toHaveBeenCalledWith({ path: '/settings/codex-home', method: 'PUT', body: JSON.stringify({ alternatePath: '/Volumes/team-codex' }) }));
    expect(await screen.findByText('Saved. Restart LLM Wiki before opening or running a Codex conversation.')).toBeInTheDocument();
  });

  it('keeps whole-Workbench, topic, and publication grants explicit',async()=>{
    const request=vi.fn().mockResolvedValue({ok:true,status:200,text:async()=>'',json:async()=>({connections:[]})});
    window.llmWikiApplication={request};
    render(<SettingsView active/>);
    await waitFor(()=>expect(request).toHaveBeenCalledWith({path:'/work-tracking/connections'}));
    fireEvent.change(screen.getByLabelText('Connection name'),{target:{value:'Scoped Chat'}});
    fireEvent.click(screen.getByLabelText('Read explicitly selected topics'));
    fireEvent.click(screen.getByLabelText('Read the whole Workbench overview'));
    fireEvent.click(screen.getByLabelText('Publish exact reviewed drafts'));
    fireEvent.change(screen.getByLabelText(/Allowed topic IDs/),{target:{value:'LLM Wiki, Release'}});
    fireEvent.click(screen.getByRole('button',{name:'Create connection'}));
    await waitFor(()=>expect(request).toHaveBeenCalledWith(expect.objectContaining({
      path:'/work-tracking/connections',method:'POST',
      body:expect.stringContaining('workbench:overview:read'),
    })));
    const createCall=request.mock.calls.find(call=>call[0].method==='POST');
    expect(createCall).toBeDefined();
    const create=JSON.parse(createCall![0].body);
    expect(create.topicIds).toEqual(['LLM Wiki','Release']);
    expect(create.scopes).toContain('knowledge:publish');
  });

  it('revokes an active connection and saves an explicit topic membership', async () => {
    const request=vi.fn().mockResolvedValue({ok:true,status:200,text:async()=>'',json:async()=>({connections:[{id:'active connection',name:'Scoped Chat',state:'active',scopes:['session:read'],topicIds:['LLM Wiki']}]})});
    window.llmWikiApplication={request};
    render(<SettingsView active/>);

    await screen.findByRole('button',{name:'Revoke'});
    fireEvent.click(screen.getByRole('button',{name:'Revoke'}));
    await waitFor(()=>expect(request).toHaveBeenCalledWith({path:'/work-tracking/connections/active%20connection',method:'DELETE'}));

    fireEvent.click(screen.getByText('Manage topic membership'));
    fireEvent.change(screen.getByLabelText('Topic ID'),{target:{value:'release'}});
    fireEvent.change(screen.getByLabelText('Member type'),{target:{value:'features'}});
    fireEvent.change(screen.getByLabelText('Item ID or indexed Vault relative path'),{target:{value:'feature-42'}});
    fireEvent.change(screen.getByLabelText('Membership change'),{target:{value:'no'}});
    fireEvent.click(screen.getByRole('button',{name:'Apply membership'}));

    await waitFor(()=>expect(request).toHaveBeenCalledWith({
      path:'/work-tracking/topic-membership',method:'PUT',
      body:JSON.stringify({topicId:'release',entityType:'features',entityId:'feature-42',included:false}),
    }));
    expect(screen.getByText('Topic membership updated.')).toHaveAttribute('role','status');
  });
});
