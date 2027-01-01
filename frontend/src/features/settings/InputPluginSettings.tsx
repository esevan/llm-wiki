import { invoke } from '@tauri-apps/api/core';
import { memo, useCallback, useEffect, useRef, useState } from 'react';
import './input-plugin-settings.css';
import type { HttpMethod } from '../../types/application';

type Field = { key: string; type: 'text' | 'directory' | 'boolean' | 'integer'; label: string; labelKo?: string; required: boolean };
type Manifest = { id: string; name: string; nameKo?: string; description: string; descriptionKo?: string; release?: string; source?: { kind: 'directory' | 'https_json'; field: string; consume?: boolean }; widget: { fields: Field[] } };
type Plugin = { manifest: Manifest; settings: Record<string, string | boolean | number>; enabled: boolean; revision: number; moduleSha256?: string };
type Log = { pluginId: string; externalId: string; label: string; status: string; detail: string; updatedAt: string; captureId?: string; screeningDecision?: string; screeningReason?: string };
type T = (key: string) => string;

async function request<TResponse>(path: string, method: HttpMethod = 'GET', payload?: unknown): Promise<TResponse> {
  if (!window.llmWikiApplication) throw new Error('Native application unavailable');
  const response = await window.llmWikiApplication.request({
    path, ...(method === 'GET' ? {} : { method }),
    ...(payload === undefined ? {} : { body: JSON.stringify(payload) }),
  });
  const data = await response.json<TResponse & { detail?: string }>();
  if (!response.ok) throw new Error(data.detail || 'Plugin operation failed');
  return data;
}
const localName = (m: Manifest, ko: boolean) => ko ? m.nameKo || m.name : m.name;
const localDescription = (m: Manifest, ko: boolean) => ko ? m.descriptionKo || m.description : m.description;

function localizedDetail(detail: string, t: T) {
  const key: Record<string,string> = {
    'Capture stored; plugin acknowledged': 'detail_acknowledged',
    'Capture stored; pending acknowledgment': 'detail_await_ack',
    'Unsupported file type; left in drop folder': 'detail_unsupported',
    'Input retained': 'detail_retained',
    'Capture storage failed; source retained for retry': 'detail_store_failed',
    'Screening failed or returned invalid output; input retained. Check AI setup and retry.': 'detail_screen_failed',
  };
  return key[detail] ? t('plugins.' + key[detail]) : detail;
}
function PluginLogs({ pluginId, t, active }: { pluginId: string; t: T; active: boolean }) {
  const [logs, setLogs] = useState<Log[]>([]);
  const [state, setState] = useState<'loading' | 'ready' | 'error'>('loading');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState('');
  const refresh = useCallback(async () => {
    try {
      const value = await request<{ logs: Log[] }>('/settings/input-plugins/logs?id=' + encodeURIComponent(pluginId));
      if (!Array.isArray(value.logs)) throw new Error('Invalid plugin log response');
      setLogs(old => JSON.stringify(old) === JSON.stringify(value.logs) ? old : value.logs);
      setState('ready'); setError('');
    } catch (e) { setState('error'); setError(e instanceof Error ? e.message : ''); }
  }, [pluginId]);
  useEffect(() => {
    if (!active) return;
    void refresh();
    const timer = setInterval(() => void refresh(), 5000);
    return () => clearInterval(timer);
  }, [active, refresh]);
  const retry = async (log: Log) => {
    if (busy) return;
    setBusy(log.externalId);
    try {
      await request('/settings/input-plugins/retry', 'POST', { id: log.pluginId, externalId: log.externalId });
      await refresh();
    } catch (e) { setError(e instanceof Error ? e.message : ''); }
    finally { setBusy(''); }
  };
  return <section className="input-plugin-log" aria-label={t('plugins.logs')} aria-busy={state === 'loading'}>
    <header className="input-plugin-log-header"><span>{t('plugins.recent')}</span><button data-control="plugin-log-refresh" className="tiny" type="button" onClick={() => void refresh()}>{t('plugins.refresh')}</button></header>
    {error && <p className="input-plugin-error" role="alert">{error}</p>}
    {state === 'loading' && <p className="meta" role="status">{t('plugins.loading')}</p>}
    {state === 'ready' && logs.length === 0 && <p className="input-plugin-empty">{t('plugins.empty')}</p>}
    {logs.map(log => <article className="input-plugin-log-row" key={log.pluginId + ':' + log.externalId}>
      <header><strong className="input-plugin-file">{log.label}</strong><span className={'input-plugin-badge status-' + log.status}>{t('plugins.status_' + log.status)}</span></header>
      <div className="input-plugin-log-meta"><span>{log.pluginId}</span><time>{log.updatedAt} UTC</time></div>
      {log.screeningReason && <p className="input-plugin-reason">{t('plugins.screening')}: {log.screeningReason}</p>}
      {log.detail && log.detail !== log.screeningReason && <p>{localizedDetail(log.detail, t)}</p>}
      {log.captureId && <code className="input-plugin-capture">{t('plugins.capture')}: {log.captureId}</code>}
      {log.status === 'review' && <button data-control="plugin-screen-retry" className="tiny" type="button" disabled={!!busy} onClick={() => void retry(log)}>{t('plugins.retry')}</button>}
    </article>)}
  </section>;
}

/** Only declarative fields are rendered. Plugins never execute code in the
 * webview or receive access to the application IPC bridge. */
const PluginWidget = memo(function PluginWidget({ plugin, t, ko, onSave, onClose }: {
  plugin: Plugin; t: T; ko: boolean; onSave: (p: Plugin[]) => void; onClose: () => void;
}) {
  const [values, setValues] = useState(plugin.settings);
  const [enabled, setEnabled] = useState(plugin.enabled);
  const [tab, setTab] = useState<'config' | 'logs'>('config');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const dialogRef = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    const dlg = dialogRef.current!;
    dlg.showModal();
    return () => { dlg.close(); opener?.focus(); };
  }, []);
  const setField = (key: string, value: string | boolean | number) => setValues(old => ({ ...old, [key]: value }));
  const browse = async (key: string) => {
    try {
      const path = await invoke<string | null>('choose_project_folder');
      if (path) setField(key, path);
    } catch (e) { setError(String(e)); }
  };
  const save = async () => {
    if (busy) return;
    setBusy(true); setError('');
    try {
      const data = await request<{ plugins: Plugin[] }>('/settings/input-plugins', 'PUT', { id: plugin.manifest.id, settings: values, enabled, revision: plugin.revision });
      if (!Array.isArray(data.plugins)) throw new Error('Invalid plugin settings response');
      onSave(data.plugins);
    } catch(e) { setError(e instanceof Error ? e.message : ''); }
    finally { setBusy(false); }
  };
  return <dialog ref={dialogRef} className="input-plugin-dialog" aria-labelledby="input-plugin-dialog-title" onCancel={e => { e.preventDefault(); if (!busy) onClose(); }}>
    <header className="input-plugin-dialog-header">
      <div><div className="input-plugin-eyebrow">{t('plugins.title')}</div><h2 id="input-plugin-dialog-title">{localName(plugin.manifest, ko)}</h2></div>
      <button data-control="plugin-dialog-close" type="button" className="tiny" aria-label={t('plugins.close')} disabled={busy} onClick={onClose}>×</button>
    </header>
    <div className="input-plugin-tabs" role="group" aria-label={t('plugins.sections')}>
      <button data-control="plugin-dialog-settings" type="button" aria-pressed={tab === 'config'} onClick={() => setTab('config')}>{t('plugins.configuration')}</button>
      <button data-control="plugin-log-tab" type="button" aria-pressed={tab === 'logs'} onClick={() => setTab('logs')}>{t('plugins.logs')}</button>
    </div>
    {tab === 'config' ? <div className="input-plugin-config">
      <p>{localDescription(plugin.manifest, ko)}</p>
      <label className="input-plugin-switch"><input data-control="plugin-enabled" type="checkbox" checked={enabled} onChange={e => setEnabled(e.target.checked)} disabled={busy} />{t('plugins.enable')}</label>
      <div className="input-plugin-notice">{t(plugin.manifest.id === 'filesystem' ? 'plugins.filesystem_notice' : 'plugins.external_notice')}</div>
      <div className="input-plugin-command"><span>{t('plugins.runtime')}</span><code>WASM · {plugin.manifest.release || '1'}</code></div>
      {plugin.manifest.source && <div className="input-plugin-command"><span>{t('plugins.permissions')}</span><code>{t(plugin.manifest.source.kind === 'directory' && plugin.manifest.source.consume ? 'plugins.capability_directory_consume' : 'plugins.capability_' + plugin.manifest.source.kind)}</code></div>}
      {plugin.manifest.widget.fields.map(field => {
        const label = ko ? field.labelKo || field.label : field.label;
        const id = 'plugin-field-' + field.key;
        if (field.type === 'boolean') return <label key={id} className="input-plugin-switch"><input data-control="plugin-setting-boolean" type="checkbox" checked={values[field.key] === true} onChange={e => setField(field.key, e.target.checked)} disabled={busy} />{label}</label>;
        return <div className="input-plugin-field" key={id}>
          <label htmlFor={id}>{label}{field.required && ' *'}</label>
          <div className="input-plugin-field-row">
            <input data-control="plugin-setting-field" id={id} type={field.type === 'integer' ? 'number' : 'text'} value={String(values[field.key] ?? '')}
              disabled={busy} onChange={e => {
                if (field.type === 'integer') {
                  const parsed = Number(e.target.value);
                  setField(field.key, e.target.value === '' || !Number.isInteger(parsed) ? '' : parsed);
                } else setField(field.key, e.target.value);
              }} autoComplete="off" />
            {field.type === 'directory' && <button data-control="plugin-directory-browse" className="tiny" type="button" disabled={busy} onClick={() => void browse(field.key)}>{t('plugins.browse')}</button>}
          </div>
        </div>;
      })}
      {plugin.manifest.id === 'filesystem' && <p className="meta">{t('plugins.filesystem_formats')}</p>}
      {error && <p role="alert" className="input-plugin-error">{error}</p>}
      <footer className="input-plugin-actions"><button data-control="plugin-dialog-cancel" className="tiny" type="button" disabled={busy} onClick={onClose}>{t('plugins.cancel')}</button><button data-control="plugin-settings-save" type="button" className="tiny input-plugin-primary" disabled={busy} onClick={() => void save()}>{busy ? t('plugins.saving') : t('plugins.save')}</button></footer>
    </div> : <PluginLogs pluginId={plugin.manifest.id} t={t} active />}
  </dialog>;
});

export function InputPluginSettings({ active, ko, t }: { active: boolean; ko: boolean; t: T }) {
  const [plugins, setPlugins] = useState<Plugin[]>([]);
  const [state, setState] = useState<'loading' | 'ready' | 'error'>('loading');
  const [error, setError] = useState('');
  const [tab, setTab] = useState<'plugins' | 'logs'>('plugins');
  const [filter, setFilter] = useState('');
  const [open, setOpen] = useState<Plugin | null>(null);
  const [importing, setImporting] = useState(false);
  const picker = useRef<HTMLInputElement>(null);
  const refresh = useCallback(async () => {
    try {
      const value = await request<{ plugins: Plugin[] }>('/settings/input-plugins');
      if (!Array.isArray(value.plugins)) throw new Error('Invalid plugin list response');
      setPlugins(value.plugins); setState('ready'); setError('');
    } catch (e) { setState('error'); setError(e instanceof Error ? e.message : ''); }
  }, []);
  useEffect(() => { if (active) void refresh(); }, [active, refresh]);
  const importPlugin = async (file?: File) => {
    if (!file || importing) return;
    setImporting(true); setError('');
    try {
      if (file.size > 1536 * 1024) throw new Error(t('plugins.manifest_invalid'));
      const packageText = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader(); reader.onload = () => resolve(String(reader.result)); reader.onerror = reader.onabort = () => reject(new Error(t('plugins.manifest_invalid'))); reader.readAsText(file);
      });
      const data = await request<{ plugins: Plugin[] }>('/settings/input-plugins/import', 'POST', { package: packageText });
      if (!Array.isArray(data.plugins)) throw new Error('Invalid plugin list response');
      setPlugins(data.plugins);
    } catch (e) { setError(e instanceof Error ? e.message : ''); }
    finally { setImporting(false); }
  };
  return <section className="settings-group vault-settings input-plugin-settings" aria-labelledby="input-plugin-title">
    <header className="vault-settings-heading"><h2 id="input-plugin-title">{t('plugins.title')}</h2><span className="vault-state">{plugins.filter(p => p.enabled).length} {t('plugins.enabled_count')}</span></header>
    <p className="meta">{t('plugins.description')}</p>
    <div className="input-plugin-tabs" role="group" aria-label={t('plugins.sections')}>
      <button data-control="plugin-list-tab" type="button" aria-pressed={tab === 'plugins'} onClick={() => setTab('plugins')}>{t('plugins.installed')}</button>
      <button data-control="plugin-global-log-tab" type="button" aria-pressed={tab === 'logs'} onClick={() => setTab('logs')}>{t('plugins.logs')}</button>
    </div>
    {error && <p role="alert" className="input-plugin-error">{error}</p>}
    {tab === 'plugins' ? <>
      {state === 'loading' && <p className="meta">{t('plugins.loading')}</p>}
      {state === 'error' && <button data-control="plugin-list-refresh" type="button" className="tiny" onClick={() => void refresh()}>{t('plugins.refresh')}</button>}
      {plugins.map(p => <div className="input-plugin-card" key={p.manifest.id}>
        <div className="input-plugin-card-body"><strong>{localName(p.manifest, ko)}</strong><p>{localDescription(p.manifest, ko)}</p></div>
        <div className="input-plugin-card-actions"><span className={'input-plugin-badge ' + (p.enabled ? 'status-acknowledged' : '')}>{t(p.enabled ? 'plugins.enabled' : 'plugins.disabled')}</span><button data-control="plugin-configure" className="tiny" type="button" onClick={() => setOpen(p)} aria-label={localName(p.manifest, ko) + ' ' + t('plugins.configure')}>{t('plugins.configure')}</button></div>
      </div>)}
      <footer className="input-plugin-actions">
        <input data-control="plugin-manifest-file" hidden type="file" accept=".llmplugin,application/json" aria-label={t('plugins.import')} ref={picker} onChange={e => { const file = e.target.files?.[0]; e.target.value = ''; void importPlugin(file); }} />
        <button data-control="plugin-manifest-import" className="tiny" type="button" disabled={importing || state !== 'ready'} onClick={() => picker.current?.click()}>{importing ? t('plugins.loading') : t('plugins.import')}</button>
      </footer>
    </> : <>
      <label className="input-plugin-filter">{t('plugins.filter')} <select data-control="plugin-log-filter" value={filter} onChange={e => setFilter(e.target.value)}><option value="">{t('plugins.all')}</option>{plugins.map(p => <option key={p.manifest.id} value={p.manifest.id}>{localName(p.manifest, ko)}</option>)}</select></label>
      <PluginLogs pluginId={filter} t={t} active={active} />
    </>}
    {open && <PluginWidget key={open.manifest.id} plugin={open} t={t} ko={ko} onClose={() => setOpen(null)} onSave={value => { setPlugins(value); setOpen(null); }} />}
  </section>;
}
