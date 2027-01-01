import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { InputPluginSettings } from './InputPluginSettings';
import type { ApplicationClient } from '../../types/application';
import english from '../../../public/i18n/en.json';

const t = (k: string) => (english as Record<string, string>)['ai_setup.' + k] ?? k;
const filesystem = { manifest: { id: 'filesystem', name: 'Filesystem', description: 'Drop files', widget: { fields: [{ key: 'directory', type: 'directory', label: 'Drop folder', required: true }] } }, enabled: false, settings: {}, revision: 0 };
const custom = { manifest: { id: 'custom', name: 'Custom', description: 'Plugin', release: '1.0.0', widget: { fields: [{ key: 'include', type: 'boolean', label: 'Include notes', required: false }] } }, enabled: false, settings: {}, revision: 0 };
const log = { pluginId: 'filesystem', externalId: 'x', status: 'review', label: 'work.md', detail: 'Input retained', screeningReason: 'Review suspicious instruction', updatedAt: '2026-12-31 00:00:00' };

describe('Input plugin settings', () => {
  beforeEach(() => {
    if (!HTMLDialogElement.prototype.showModal) HTMLDialogElement.prototype.showModal = function () { this.open = true; };
    if (!HTMLDialogElement.prototype.close) HTMLDialogElement.prototype.close = function () { this.open = false; };
  });
  it('configures each plugin from its declared widget and explicitly saves enablement', async () => {
    let plugins = [filesystem, custom];
    const request = vi.fn(async (req: { path: string; method?: string; body?: string }) => {
      if (req.method === 'PUT') {
        const input = JSON.parse(req.body!);
        plugins = plugins.map(p => p.manifest.id === input.id ? { ...p, enabled: input.enabled, settings: input.settings, revision: p.revision+1 } : p);
      }
      return { ok: true, json: async () => ({ plugins }) };
    });
    window.llmWikiApplication = {request: request as unknown as ApplicationClient['request']};
    render(<InputPluginSettings active ko={false} t={t} />);
    fireEvent.click(await screen.findByRole('button',{name:'Filesystem Configure'}));
    let dialog=screen.getByRole('dialog');
    fireEvent.change(within(dialog).getByLabelText(/Drop folder/),{target:{value:'/tmp/synthetic-drop'}});
    fireEvent.click(within(dialog).getByLabelText('Enable automatic intake'));
    expect(request).not.toHaveBeenCalledWith(expect.objectContaining({method:'PUT'}));
    fireEvent.click(within(dialog).getByRole('button',{name:'Save plugin settings'}));
    await waitFor(()=>expect(request).toHaveBeenCalledWith({path:'/settings/input-plugins',method:'PUT',body:JSON.stringify({id:'filesystem',settings:{directory:'/tmp/synthetic-drop'},enabled:true,revision:0})}));
    await waitFor(()=>expect(screen.queryByRole('dialog')).toBeNull());
    fireEvent.click(screen.getByRole('button',{name:'Custom Configure'}));
    dialog=screen.getByRole('dialog');
    expect(within(dialog).getByText('WASM · 1.0.0')).toBeInTheDocument();
    expect(within(dialog).queryByLabelText(/Drop folder/)).toBeNull();
    expect(within(dialog).getByLabelText('Include notes')).toBeInTheDocument();
  });
  it('imports a declared plugin disabled and does not execute or save it', async () => {
    const request=vi.fn(async (req:{path:string})=>({ok:true,json:async()=>({plugins:req.path.includes('/import')?[filesystem,custom]:[filesystem]})}));
    window.llmWikiApplication={request:request as unknown as ApplicationClient['request']};
    render(<InputPluginSettings active ko={false} t={t}/>);
    await screen.findByRole('button',{name:'Filesystem Configure'});
    const file=new File(['{"manifest":{"version":1,"id":"custom"},"module":"AA=="}'],'example.llmplugin',{type:'application/json'});
    fireEvent.change(screen.getByLabelText('Install plugin package'),{target:{files:[file]}});
    await screen.findByRole('button',{name:'Custom Configure'});
    expect(request).toHaveBeenCalledWith({path:'/settings/input-plugins/import',method:'POST',body:JSON.stringify({package:'{"manifest":{"version":1,"id":"custom"},"module":"AA=="}'})});
    expect(request).not.toHaveBeenCalledWith(expect.objectContaining({method:'PUT'}));
  });
  it('shows a plugin specific ingestion log, and retries review without bypassing screening', async () => {
    const request = vi.fn(async (req: { path: string })=>({ok:true,json:async()=> req.path.includes('/logs')?{logs:[log]}:req.path.includes('/retry')?{ok:true}:{plugins:[filesystem]}}));
    window.llmWikiApplication={request: request as unknown as ApplicationClient['request']};
    render(<InputPluginSettings active ko={false} t={t}/>);
    fireEvent.click(await screen.findByRole('button',{name:'Filesystem Configure'}));
    const dialog=screen.getByRole('dialog');
    fireEvent.click(within(dialog).getByRole('button',{name:'Ingestion log'}));
    expect(await within(dialog).findByText('work.md')).toBeInTheDocument();
    expect(within(dialog).getByText('Needs review')).toBeInTheDocument();
    expect(within(dialog).getByText(/Review suspicious instruction/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole('button',{name:'Retry screening'}));
    await waitFor(()=>expect(request).toHaveBeenCalledWith({path:'/settings/input-plugins/retry',method:'POST',body:JSON.stringify({id:'filesystem',externalId:'x'})}));
  });
});
