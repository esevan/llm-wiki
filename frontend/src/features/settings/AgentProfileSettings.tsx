import { useCallback, useEffect, useState } from 'react';

type AgentProfile = { agentProfile: string; profiles: string[]; configPath?: string };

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
  const [action, setAction] = useState<'saved' | 'save_failed' | null>(null);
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
  const disabled = state !== 'ready' || saving;
  return (
    <section className="settings-group vault-settings codex-home-settings" aria-labelledby="agent-profile-title" aria-busy={state === 'loading' || saving}>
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
        <button className="tiny" type="button" disabled={state === 'loading' || saving || (state === 'ready' && profile !== saved)} onClick={load}>{state === 'error' ? t('vault.retry') : t('agent_profile.reload')}</button>
      </footer>
      {state === 'error' && <p className="meta" role="alert">{t('agent_profile.load_failed')}</p>}
      {action && <p className="meta" role={action === 'save_failed' ? 'alert' : 'status'}>{t(`agent_profile.${action}`)}</p>}
      {errorDetail && <p className="meta">{errorDetail}</p>}
    </section>
  );
}
