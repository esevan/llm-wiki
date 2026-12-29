import { useCallback, useEffect, useRef, useState } from 'react';

type AgentProfile = { agentProfile: string; profiles: string[]; configPath?: string; importedProfile?: string };

function selectedProfile(value: AgentProfile) {
  if (typeof value.agentProfile !== 'string' || !value.agentProfile.trim()
    || !Array.isArray(value.profiles) || value.profiles.some(name => typeof name !== 'string' || !name.trim())) {
    throw new Error('Invalid agent profile response');
  }
  return value;
}

export function AgentProfileSettings({ t }: { t: (key: string) => string }) {
  const [profile, setProfile] = useState('default');
  const [saved, setSaved] = useState('default');
  const [profiles, setProfiles] = useState(['default', 'fast']);
  const [errorDetail, setErrorDetail] = useState('');
  const [configPath, setConfigPath] = useState('');
  const [state, setState] = useState<'loading' | 'ready' | 'error'>('loading');
  const [saving, setSaving] = useState(false);
  const [action, setAction] = useState<'saved' | 'save_failed' | 'imported' | 'import_failed' | null>(null);
  const [importing, setImporting] = useState(false);
  const fileInput = useRef<HTMLInputElement>(null);
  const importPending = useRef(false);
  const load = useCallback(() => {
    setState('loading');
    setAction(null);
    setErrorDetail('');
    if (!window.llmWikiApplication) { setState('error'); return; }
    void window.llmWikiApplication.request({ path: '/settings/agent-profile' }).then(async response => {
      if (!response.ok) {
        const error = await response.json<{ detail?: string }>();
        throw new Error(error.detail || '');
      }
      const current = selectedProfile(await response.json<AgentProfile>());
      setProfile(current.agentProfile);
      setSaved(current.agentProfile);
      setProfiles(current.profiles);
      setConfigPath(typeof current.configPath === 'string' ? current.configPath : '');
      setState('ready');
    }).catch(error => { setErrorDetail(error instanceof Error ? error.message : ''); setState('error'); });
  }, []);
  useEffect(() => { load(); }, [load]);
  const save = async () => {
    if (saving || state !== 'ready' || profile === saved || !window.llmWikiApplication) return;
    setSaving(true);
    setAction(null);
    setErrorDetail('');
    try {
      const response = await window.llmWikiApplication.request({
        path: '/settings/agent-profile', method: 'PUT',
        body: JSON.stringify({ agentProfile: profile }),
      });
      if (!response.ok) {
        const error = await response.json<{ detail?: string }>();
        throw new Error(error.detail || '');
      }
      const current = selectedProfile(await response.json<AgentProfile>());
      setProfile(current.agentProfile);
      setSaved(current.agentProfile);
      setProfiles(current.profiles);
      setConfigPath(typeof current.configPath === 'string' ? current.configPath : '');
      setAction('saved');
    } catch (error) { setErrorDetail(error instanceof Error ? error.message : ''); setAction('save_failed'); }
    finally { setSaving(false); }
  };
  const importFile = async (file?: File) => {
    if (!file || importPending.current || saving || state !== 'ready' || !window.llmWikiApplication) return;
    importPending.current = true;
    setImporting(true);
    setAction(null);
    setErrorDetail('');
    try {
      if (!file.name.endsWith('.conf') || file.size > 64 * 1024) throw new Error(t('agent_profile.file_invalid'));
      const data = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => {
          const result = typeof reader.result === 'string' ? reader.result.split(',')[1] : undefined;
          if (result === undefined) reject(new Error(t('agent_profile.file_invalid')));
          else resolve(result);
        };
        reader.onerror = reader.onabort = () => reject(new Error(t('agent_profile.file_invalid')));
        reader.readAsDataURL(file);
      });
      const response = await window.llmWikiApplication.request({
        path: '/settings/agent-profile/import', method: 'POST', body: JSON.stringify({ filename: file.name, data }),
      });
      if (!response.ok) throw new Error((await response.json<{detail?: string}>()).detail || '');
      const current = selectedProfile(await response.json<AgentProfile>());
      if (!current.importedProfile || !current.profiles.includes(current.importedProfile)) throw new Error('Invalid imported profile response');
      setProfile(current.importedProfile);
      setSaved(current.agentProfile);
      setProfiles(current.profiles);
      setConfigPath(typeof current.configPath === 'string' ? current.configPath : '');
      setAction('imported');
    } catch (error) { setErrorDetail(error instanceof Error ? error.message : ''); setAction('import_failed'); }
    finally { importPending.current = false; setImporting(false); }
  };
  const disabled = state !== 'ready' || saving || importing;
  return (
    <section className="settings-group vault-settings codex-home-settings" aria-labelledby="agent-profile-title" aria-busy={state === 'loading' || saving || importing}>
      <header className="vault-settings-heading"><h2 id="agent-profile-title">{t('agent_profile.title')}</h2></header>
      <label className="codex-home-field" htmlFor="agent-profile-select">
        <span>{t('agent_profile.label')}</span>
        <select id="agent-profile-select" data-control="agent-profile-select" value={profile} disabled={disabled} aria-describedby="agent-profile-help" onChange={event => { setProfile(event.target.value); setAction(null); }}>
          {profiles.map(name => <option key={name} value={name}>{name === 'default' || name === 'fast' ? t(`agent_profile.${name}`) : name}</option>)}
          {!profiles.includes(saved) && <option value={saved} disabled>{saved} ({t('agent_profile.unavailable')})</option>}
        </select>
      </label>
      <p className="meta" id="agent-profile-help">{t('agent_profile.help')}</p>
      {configPath && <div className="vault-location"><span className="vault-location-label">{t('agent_profile.config_path')}</span><code className="vault-path">{configPath}</code></div>}
      <footer className="vault-actions">
        <button className="tiny vault-secondary-action" type="button" data-control="agent-profile-save" disabled={disabled || profile === saved} onClick={() => void save()}>{saving ? t('agent_profile.saving') : t('agent_profile.save')}</button>
        <input data-control="agent-profile-import-file" ref={fileInput} type="file" hidden accept=".conf" disabled={disabled} aria-label={t('agent_profile.import')} onChange={event => { const file = event.target.files?.[0]; event.target.value = ''; void importFile(file); }} />
        <button className="tiny" data-control="agent-profile-import" type="button" disabled={disabled} aria-describedby="agent-profile-import-help" onClick={() => fileInput.current?.click()}>{importing ? t('agent_profile.importing') : t('agent_profile.import')}</button>
        <button className="tiny" data-control="agent-profile-reload" type="button" disabled={state === 'loading' || saving || importing || (state === 'ready' && profile !== saved)} onClick={load}>{state === 'error' ? t('vault.retry') : t('agent_profile.reload')}</button>
      </footer>
      <p className="meta" id="agent-profile-import-help">{t('agent_profile.import_help')}</p>
      {state === 'error' && <p className="meta" role="alert">{t('agent_profile.load_failed')}</p>}
      {action && <p className="meta" role={(action === 'save_failed' || action === 'import_failed') ? 'alert' : 'status'}>{t(`agent_profile.${action}`)}</p>}
      {errorDetail && <p className="meta">{errorDetail}</p>}
    </section>
  );
}
