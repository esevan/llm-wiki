import { useCallback, useEffect, useState } from 'react';

type Profile = { name: string; aliases: string[] };

export function UserProfileSettings({ t }: { t: (key: string) => string }) {
  const [name, setName] = useState('');
  const [aliases, setAliases] = useState('');
  const [state, setState] = useState<'loading' | 'ready' | 'error'>('loading');
  const [saving, setSaving] = useState(false);
  const [action, setAction] = useState('');
  const apply = useCallback((profile: Profile) => {
    if (typeof profile.name !== 'string' || !Array.isArray(profile.aliases)) throw new Error('invalid_profile');
    setName(profile.name);
    setAliases(profile.aliases.join(', '));
  }, []);
  const load = useCallback(() => {
    setState('loading');
    if (!window.llmWikiApplication) { setState('error'); return; }
    void window.llmWikiApplication.request({ path: '/settings/profile' }).then(async response => {
      if (!response.ok) throw new Error('profile_load_failed');
      apply(await response.json<Profile>());
      setState('ready');
    }).catch(() => setState('error'));
  }, [apply]);
  useEffect(() => { load(); }, [load]);
  const save = async () => {
    if (saving || state !== 'ready' || !window.llmWikiApplication) return;
    setSaving(true); setAction('');
    try {
      const response = await window.llmWikiApplication.request({
        path: '/settings/profile', method: 'PUT',
        body: JSON.stringify({ name: name.trim(), aliases: aliases.split(',').map(alias => alias.trim()).filter(Boolean) }),
      });
      if (!response.ok) throw new Error('profile_save_failed');
      apply(await response.json<Profile>());
      setAction(t('profile.saved'));
    } catch { setAction(t('profile.save_failed')); } finally { setSaving(false); }
  };
  const disabled = state !== 'ready' || saving;
  return (
    <section className="settings-group vault-settings codex-home-settings" aria-labelledby="profile-settings-title" aria-busy={state === 'loading'}>
      <header className="vault-settings-heading"><h2 id="profile-settings-title">{t('profile.title')}</h2></header>
      <p className="meta">{t('profile.description')}</p>
      <label className="codex-home-field" htmlFor="profile-name">
        <span>{t('profile.name')}</span>
        <input id="profile-name" data-control="profile-name" value={name} maxLength={120} disabled={disabled} onChange={event => { setName(event.target.value); setAction(''); }} />
      </label>
      <label className="codex-home-field" htmlFor="profile-aliases">
        <span>{t('profile.aliases')}</span>
        <input id="profile-aliases" data-control="profile-aliases" value={aliases} maxLength={2420} disabled={disabled} onChange={event => { setAliases(event.target.value); setAction(''); }} placeholder={t('profile.aliases_placeholder')} />
      </label>
      <footer className="vault-actions">
        <button className="tiny vault-secondary-action" type="button" data-control="profile-save" disabled={disabled} onClick={() => void save()}>{saving ? t('profile.saving') : t('profile.save')}</button>
        {state === 'error' && <button className="tiny" type="button" onClick={load}>{t('vault.retry')}</button>}
      </footer>
      {state === 'error' && <p className="meta" role="alert">{t('profile.load_failed')}</p>}
      {action && <p className="meta" role="status" aria-live="polite">{action}</p>}
    </section>
  );
}
