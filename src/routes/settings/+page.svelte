<script lang="ts">
  import { api, photoAvatar, type Avatar, type BackupFile } from '$lib/api';
  import { app, loadAppState, loadProfiles, refresh, showRestoreError, updateProfile, updateSetting, updateShowPicker } from '$lib/app.svelte';
  import { errorText, getLocale, locales, t } from '$lib/i18n/index.svelte';
  import AvatarPicker from '$lib/components/AvatarPicker.svelte';
  import DeleteProfileDialog from '$lib/components/DeleteProfileDialog.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import { toast } from '$lib/toast.svelte';
  import { ask } from '$lib/confirm.svelte';
  import { confirmEndImport } from '$lib/importSession.svelte';
  import { checkNow } from '$lib/updates.svelte';
  import { version as appVersion } from '../../../package.json';

  let backups = $state<BackupFile[]>([]);
  let showAllBackups = $state(false);
  let backupFolder = $state('');
  const thisYear = new Date().getFullYear();
  const years = [thisYear, thisYear - 1, thisYear - 2];
  let exportYear = $state(thisYear);
  let profileName = $state(app.profile?.name ?? '');
  let profilePhoto = $state<string | null>(currentPhoto());
  let profileAvatar = $state<Avatar>(currentAvatar());
  const profileChanged = $derived(
    !!app.profile && (profileName.trim() !== app.profile.name || profileAvatar !== app.profile.avatar || profilePhoto !== currentPhoto()),
  );

  function currentPhoto() {
    return app.profile ? (app.photos[app.profile.id] ?? null) : null;
  }

  function currentAvatar(): Avatar {
    const avatar = app.profile?.avatar ?? 'odi-sage';
    return avatar === photoAvatar && !currentPhoto() ? 'initials' : avatar;
  }

  async function saveProfile() {
    const name = profileName.trim();
    if (!name) {
      toast.error(t('error.name_required'));
      return;
    }
    try {
      await updateProfile(name, profileAvatar, profilePhoto);
      profileName = name;
      profilePhoto = currentPhoto();
      toast.success(t('settings.saved'));
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  let deletingProfile = $state(false);

  async function exportProfile() {
    if (!app.profile) return;
    try {
      const path = await api.exportProfile(app.profile.id);
      if (path) toast.success(t('profile.exported', { path }));
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function saveShowPicker(show: boolean) {
    try {
      await updateShowPicker(show);
      toast.success(t('settings.saved'));
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  $effect(() => {
    void app.version;
    let current = true;
    api.listBackups().then(
      (b) => {
        if (current) backups = b;
      },
      () => {
        if (current) backups = [];
      },
    );
    api.backupFolder().then(
      (f) => {
        if (current) backupFolder = f;
      },
      (e) => {
        if (current) toast.error(errorText(e));
      },
    );
    return () => {
      current = false;
    };
  });

  function fileName(path: string) {
    return path.split(/[\\/]/).pop() ?? path;
  }

  async function backupNow() {
    try {
      toast.success(t('settings.backup_done', { name: fileName(await api.backupNow()) }));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function restore(name: string) {
    if (!(await confirmEndImport())) return;
    if (!(await ask({ title: t('confirm.restore_backup_title'), message: t('confirm.restore_backup_message'), names: { name }, confirmLabel: t('common.restore'), danger: true }))) return;
    try {
      await api.restoreBackup(name);
      await loadAppState();
      await loadProfiles();
      profilePhoto = currentPhoto();
      profileAvatar = currentAvatar();
      toast.success(t('settings.restored', { name }));
      refresh();
    } catch (e) {
      showRestoreError(e);
    }
  }

  async function exportCsv() {
    try {
      toast.success(t('settings.export_done', { name: fileName(await api.exportCsv(exportYear || null)) }));
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function saveSetting(key: string, value: string) {
    try {
      await updateSetting(key, value);
      toast.success(t('settings.saved'));
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  const modules = ['budget', 'properties', 'vehicles', 'investments', 'trips'];

  let updatesAllowed = $state<boolean | null>(null);
  let checking = $state(false);
  let updateStatus = $state<'latest' | 'failed' | null>(null);

  api.updatesAllowed().then((allowed) => (updatesAllowed = allowed)).catch(() => (updatesAllowed = false));

  async function checkForUpdates() {
    if (!updatesAllowed || checking) return;
    checking = true;
    updateStatus = null;
    try {
      updateStatus = (await checkNow()) === 'latest' ? 'latest' : null;
    } catch (e) {
      console.warn('update check failed', e);
      updateStatus = 'failed';
    } finally {
      checking = false;
    }
  }
</script>

<div class="two">
  <section class="card block">
    <h2>{t('settings.general')}</h2>
    <label class="field">{t('settings.language')}
      <select class="input" value={getLocale()} onchange={(e) => saveSetting('locale', e.currentTarget.value)}>
        {#each locales as option (option.code)}<option value={option.code}>{option.label}</option>{/each}
      </select>
    </label>
    <div class="field">{t('settings.theme')}
      <div class="segmented" role="radiogroup" aria-label={t('settings.theme')}>
        {#each ['light', 'dark', 'system'] as theme (theme)}
          <button type="button" role="radio" aria-checked={(app.settings.theme ?? 'system') === theme} onclick={() => saveSetting('theme', theme)}>{t(`theme.${theme}`)}</button>
        {/each}
      </div>
    </div>
    <label class="toggle">
      <span>
        <strong>{t('settings.show_picker')}</strong>
        <small class="muted">{t('settings.show_picker_hint')}</small>
      </span>
      <input type="checkbox" checked={app.showPicker} onchange={(e) => saveShowPicker(e.currentTarget.checked)} />
    </label>
    {#if app.profile}
      <form class="profile" aria-label={t('settings.profile')} onsubmit={(e) => { e.preventDefault(); saveProfile(); }}>
        <h2 class="sub">{t('settings.profile')}</h2>
        <label class="field">{t('profile.name')}<input class="input" bind:value={profileName} maxlength="40" /></label>
        <AvatarPicker bind:value={profileAvatar} bind:photo={profilePhoto} name={profileName} />
        <div class="row">
          <button class="btn primary" type="submit" disabled={!profileChanged}>{t('common.save')}</button>
          <button class="btn" type="button" onclick={exportProfile}><Icon name="export" size={16} />{t('profile.export')}</button>
          <button class="btn danger-text" type="button" onclick={() => (deletingProfile = true)}><Icon name="trash" size={16} />{t('profile.delete')}</button>
        </div>
      </form>
      {#if deletingProfile}
        <DeleteProfileDialog profile={app.profile} onclose={() => (deletingProfile = false)} />
      {/if}
    {/if}
  </section>

  <section class="card block">
    <h2>{t('settings.modules')}</h2>
    <p class="muted hint">{t('settings.modules_hint')}</p>
    {#each modules as module (module)}
      <label class="toggle">
        <span>
          <strong>{t(`module.${module}`)}</strong>
          <small class="muted">{t(`module.${module}.hint`)}</small>
        </span>
        <input type="checkbox" checked={app.settings[`module_${module}`] === '1'} onchange={(e) => saveSetting(`module_${module}`, e.currentTarget.checked ? '1' : '0')} />
      </label>
    {/each}
    <h2 class="sub">{t('settings.rates')}</h2>
    <label class="toggle">
      <span>
        <strong>{t('settings.nbp_auto')}</strong>
        <small class="muted">{t('settings.nbp_auto_hint')}</small>
      </span>
      <input type="checkbox" checked={app.settings.nbp_enabled === '1'} onchange={(e) => saveSetting('nbp_enabled', e.currentTarget.checked ? '1' : '0')} />
    </label>
    <h2 class="sub">{t('settings.updates')}</h2>
    <div class="updates">
      <span>{t('settings.current_version')}: <strong class="num">{appVersion}</strong></span>
      <button class="btn" type="button" disabled={updatesAllowed !== true || checking} onclick={checkForUpdates}>{checking ? t('settings.checking_updates') : t('settings.check_updates')}</button>
    </div>
    <p class="muted hint" role="status">{#if updatesAllowed === false}{t('settings.updates_off')}{:else if updateStatus === 'latest'}{t('settings.up_to_date')}{/if}</p>
    {#if updateStatus === 'failed'}<p class="error" role="alert">{t('settings.update_check_failed')}</p>{/if}
  </section>
</div>

<div class="two">
  <section class="card block">
    <h2>{t('settings.backups')}</h2>
    <p class="muted hint">{t('settings.backups_hint')}</p>
    <div class="row">
      <button class="btn primary" type="button" onclick={backupNow}>{t('settings.backup_now')}</button>
      <button class="btn" type="button" onclick={() => api.openFolder('backups')}>{t('settings.open_folder')}</button>
    </div>
    <div class="folder" role="group" aria-label={t('settings.backup_folder')}>
      <span class="muted small">{t('settings.backup_folder')}</span>
      <code class="folder-path" data-testid="backup-folder-path">{backupFolder}</code>
    </div>
    {#if backups.length === 0}
      <p class="muted hint">{t('settings.no_backups')}</p>
    {:else}
      <div class="backups">
        {#each showAllBackups ? backups : backups.slice(0, 5) as file (file.name)}
          <div class="backup">
            <span class="num">{file.name}</span>
            <span class="muted num small">{Math.max(1, Math.round(file.size / 1024))} KB</span>
            <button class="btn small-btn" type="button" onclick={() => restore(file.name)}>{t('settings.restore')}</button>
          </div>
        {/each}
      </div>
      {#if backups.length > 5 && !showAllBackups}
        <button class="btn ghost" type="button" onclick={() => (showAllBackups = true)}>{t('settings.show_all', { count: backups.length })}</button>
      {/if}
    {/if}
  </section>

  <section class="card block">
    <h2>{t('settings.export')}</h2>
    <p class="muted hint">{t('settings.export_hint')}</p>
    <div class="row">
      <select class="input narrow" bind:value={exportYear} aria-label={t('settings.export')}>
        <option value={0}>{t('settings.export_all')}</option>
        {#each years as year (year)}<option value={year}>{t('settings.export_year', { year })}</option>{/each}
      </select>
      <button class="btn primary" type="button" onclick={exportCsv}><Icon name="export" size={16} />{t('settings.export')}</button>
      <button class="btn" type="button" onclick={() => api.openFolder('export')}>{t('settings.open_folder')}</button>
    </div>
  </section>
</div>

<style>
  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }

  .block {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .hint {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
  }

  .profile {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }

  .toggle {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }

  .toggle span {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .toggle input {
    width: 20px;
    height: 20px;
    accent-color: var(--accent);
  }

  .row {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    align-items: center;
  }

  .narrow {
    width: 160px;
  }

  .sub {
    margin-top: 8px;
  }

  .updates {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
    font-size: 14px;
  }

  .folder {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }

  .folder-path {
    font-size: 13px;
    overflow-wrap: anywhere;
  }

  .backups {
    display: flex;
    flex-direction: column;
  }

  .backup {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 0;
    border-top: 1px solid var(--line);
    font-size: 13px;
  }

  .backup span:first-child {
    flex: 1;
  }

  .small {
    font-size: 12px;
  }

  .small-btn {
    height: 32px;
    font-size: 12px;
  }
</style>
