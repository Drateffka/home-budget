<script lang="ts">
  import { tick } from 'svelte';
  import { api, photoAvatar, type Avatar, type BackupFile, type BackupFolder, type Category, type RecurringRule } from '$lib/api';
  import { app, loadAppState, loadProfiles, refresh, toastDeleted, updateProfile, updateSetting, updateShowPicker } from '$lib/app.svelte';
  import { billNames, money, today } from '$lib/format';
  import { errorText, getLocale, locales, t } from '$lib/i18n/index.svelte';
  import AvatarPicker from '$lib/components/AvatarPicker.svelte';
  import DeleteProfileDialog from '$lib/components/DeleteProfileDialog.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import { toast } from '$lib/toast.svelte';
  import { ask } from '$lib/confirm.svelte';

  let categories = $state<Category[]>([]);
  let kind = $state<'expense' | 'income'>('expense');
  let newName = $state('');
  let renaming = $state<{ id: number; name: string } | null>(null);
  let mergingId = $state<number | null>(null);
  const mergeButtons: Record<number, HTMLButtonElement> = {};

  let recurring = $state<RecurringRule[]>([]);
  let recurringError = $state('');
  let backups = $state<BackupFile[]>([]);
  let showAllBackups = $state(false);
  let backupFolder = $state<BackupFolder | null>(null);
  let copyExisting = $state(true);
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
    api.listCategories().then((c) => (categories = c));
    api.listRecurring().then(
      (r) => {
        recurring = r;
        recurringError = '';
      },
      (e) => (recurringError = errorText(e)),
    );
    api.listBackups().then((b) => (backups = b)).catch(() => (backups = []));
    api.backupFolder().then((f) => (backupFolder = f));
  });

  async function changeBackupFolder(useDefault: boolean) {
    try {
      const path = useDefault ? null : await api.pickBackupFolder();
      if (!useDefault && !path) return;
      const copied = await api.setBackupFolder(path, copyExisting);
      backupFolder = await api.backupFolder();
      toast.success(copyExisting && copied > 0 ? t('settings.backup_folder_copied', { path: backupFolder.path, count: copied }) : t('settings.backup_folder_changed', { path: backupFolder.path }));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  function repeatLabel(rule: RecurringRule): string {
    const key = `repeat.${rule.frequency}.${rule.interval}`;
    const label = t(key);
    return label === key ? `${rule.interval} × ${t(`repeat.${rule.frequency}.1`)}` : label;
  }

  async function backupNow() {
    try {
      toast.success(t('settings.backup_done', { path: await api.backupNow() }));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function restore(name: string) {
    if (!(await ask({ title: t('confirm.restore_backup_title'), message: t('settings.restore_confirm', { name }), confirmLabel: t('common.restore'), danger: true }))) return;
    try {
      await api.restoreBackup(name);
      await loadAppState();
      await loadProfiles();
      profilePhoto = currentPhoto();
      profileAvatar = currentAvatar();
      toast.success(t('settings.restored', { name }));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  async function exportCsv() {
    try {
      toast.success(t('settings.export_done', { path: await api.exportCsv(exportYear || null) }));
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

  const activeList = $derived(categories.filter((c) => c.kind === kind && !c.archived));
  const archivedList = $derived(categories.filter((c) => c.kind === kind && c.archived));

  const modules = ['properties', 'vehicles', 'loans', 'goals'];

  async function run(action: () => Promise<unknown>, success = '') {
    try {
      await action();
      if (success) toast.success(success);
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }

  function updateRule(rule: RecurringRule, autoConfirm: boolean, endDate: string | null) {
    run(async () => {
      const caught = await api.updateRecurring(rule.id, autoConfirm, endDate, today());
      if (caught.created > 0) toast.success(t('recurring.earlier_added', { count: caught.created }));
    });
  }

  function addCategory() {
    const name = newName.trim();
    if (!name) return;
    run(async () => {
      await api.createCategory(kind, name, kind === 'expense' ? 'operating' : null);
      newName = '';
    });
  }

  function saveRename() {
    if (!renaming) return;
    const target = categories.find((c) => c.id === renaming!.id);
    const { id, name } = renaming;
    renaming = null;
    run(() => api.updateCategory(id, name, target?.expense_class ?? null), t('settings.saved'));
  }

  async function merge(from: Category, intoId: number) {
    const into = categories.find((c) => c.id === intoId);
    mergingId = null;
    if (!into) return;
    const confirmed = await ask({ title: t('confirm.merge_title'), message: t('settings.merge_confirm', { from: from.name, into: into.name }), confirmLabel: t('confirm.merge'), danger: true });
    if (confirmed) await run(() => api.mergeCategory(from.id, into.id));
    await tick();
    mergeButtons[from.id]?.focus();
  }

  async function closeMerge(id: number) {
    mergingId = null;
    await tick();
    mergeButtons[id]?.focus();
  }

  function openPicker(select: HTMLSelectElement) {
    select.focus();
    try {
      select.showPicker();
    } catch {
      return;
    }
  }

  async function deleteRule(rule: RecurringRule) {
    const confirmed = await ask({ title: t('confirm.delete_recurring_title'), message: t('confirm.delete_recurring_message'), confirmLabel: t('common.delete'), danger: true });
    if (confirmed) run(() => api.deleteRecurring(rule.id));
  }

  function usageLabel(category: Category) {
    let label = t('settings.usage', { count: category.usage });
    if (category.usage === 0 && category.plans > 0) label += ` · ${t('settings.usage_plan')}`;
    if (category.usage === 0 && category.rules > 0) label += ` · ${t('settings.usage_recurring')}`;
    if (category.usage === 0 && category.bills > 0) label += ` · ${t('settings.usage_bill')}`;
    return label;
  }
</script>

<div class="page">
  <div class="page-head">
    <h1>{t('settings.title')}</h1>
  </div>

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
            <button class="btn danger" type="button" onclick={() => (deletingProfile = true)}><Icon name="trash" size={16} />{t('profile.delete')}</button>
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
            <small class="muted">{t(`module.${module}.hint`)}{module !== 'loans' && module !== 'properties' ? ` · ${t('settings.module_soon')}` : ''}</small>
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
    </section>
  </div>

  <section class="card block">
    <div class="cat-head">
      <div class="cat-title">
        <h2>{t('settings.categories')}</h2>
        <div class="segmented" role="tablist" aria-label={t('settings.cat_kind')}>
          <button type="button" role="tab" aria-selected={kind === 'expense'} onclick={() => (kind = 'expense')}>{t('budget.expenses')}</button>
          <button type="button" role="tab" aria-selected={kind === 'income'} onclick={() => (kind = 'income')}>{t('budget.incomes')}</button>
        </div>
      </div>
      <form class="new" onsubmit={(e) => { e.preventDefault(); addCategory(); }}>
        <input class="input" bind:value={newName} placeholder={t('settings.category_name')} aria-label={t('settings.category_name')} />
        <button class="btn" type="submit"><Icon name="plus" size={16} stroke={2} />{t('settings.new_category')}</button>
      </form>
    </div>

    <div class="cats">
      {#each activeList as category (category.id)}
        <div class="cat">
          {#if renaming?.id === category.id}
            <form class="rename" onsubmit={(e) => { e.preventDefault(); saveRename(); }}>
              <input class="input" bind:value={renaming.name} aria-label={t('common.rename')} />
              <button class="btn primary" type="submit">{t('common.save')}</button>
              <button class="btn" type="button" onclick={() => (renaming = null)}>{t('common.cancel')}</button>
            </form>
          {:else}
            <span class="name">{category.name}</span>
            {#if kind === 'expense'}
              <select class="input class-select" aria-label={category.name} value={category.expense_class ?? 'operating'} onchange={(e) => run(() => api.updateCategory(category.id, category.name, e.currentTarget.value), t('settings.saved'))}>
                <option value="operating">{t('settings.class_operating')}</option>
                <option value="capital">{t('settings.class_capital')}</option>
              </select>
            {/if}
            <span class="muted num usage">{usageLabel(category)}</span>
            <button class="btn icon ghost" type="button" aria-label="{t('common.rename')}: {category.name}" data-tooltip={t('common.rename')} onclick={() => (renaming = { id: category.id, name: category.name })}><Icon name="edit" size={16} /></button>
            {#if category.usage > 0 || category.plans > 0 || category.rules > 0 || category.bills > 0}
              {#if mergingId === category.id}
                <select
                  class="input merge"
                  aria-label="{t('settings.merge')}: {category.name}"
                  value=""
                  use:openPicker
                  onchange={(e) => merge(category, Number(e.currentTarget.value))}
                  onkeydown={(e) => e.key === 'Escape' && (e.preventDefault(), closeMerge(category.id))}
                  onblur={() => mergingId === category.id && (mergingId = null)}
                >
                  <option value="">{t('settings.merge')}</option>
                  {#each activeList.filter((c) => c.id !== category.id) as other (other.id)}<option value={other.id}>{other.name}</option>{/each}
                </select>
              {:else}
                <button class="btn icon ghost" type="button" bind:this={mergeButtons[category.id]} aria-label="{t('settings.merge')}: {category.name}" aria-haspopup="listbox" data-tooltip={t('settings.merge_tooltip')} onclick={() => (mergingId = category.id)}><Icon name="merge" size={16} /></button>
              {/if}
              <button class="btn icon ghost" type="button" aria-label="{t('common.archive')}: {category.name}" data-tooltip={t('common.archive')} onclick={() => run(() => api.setCategoryArchived(category.id, true))}><Icon name="archive" size={16} /></button>
            {:else}
              <button class="btn icon ghost" type="button" aria-label="{t('common.delete')}: {category.name}" data-tooltip={t('common.delete')} onclick={() => run(async () => toastDeleted(t('settings.category_deleted', { name: category.name }), await api.deleteCategory(category.id)))}><Icon name="trash" size={16} /></button>
            {/if}
          {/if}
        </div>
      {/each}
    </div>

    {#if archivedList.length > 0}
      <h3 class="label-caps">{t('settings.archived')}</h3>
      <div class="cats">
        {#each archivedList as category (category.id)}
          <div class="cat archived">
            <span class="name">{category.name}</span>
            <span class="muted num usage">{usageLabel(category)}</span>
            <button class="btn ghost" type="button" onclick={() => run(() => api.setCategoryArchived(category.id, false))}>{t('common.restore')}</button>
          </div>
        {/each}
      </div>
    {/if}
    <p class="muted hint">{t('settings.categories_hint')}</p>
  </section>

  <section class="card block">
    <h2>{t('settings.recurring')}</h2>
    {#if recurringError}
      <p class="error" role="alert">{recurringError}</p>
    {:else if recurring.length === 0}
      <p class="muted hint">{t('settings.recurring_empty')}</p>
    {:else}
      <div class="recurring">
        {#each recurring as rule (rule.id)}
          <div class="rule">
            <span class="rule-name">
              <strong>{rule.description || rule.category_name || t(`kind.${rule.kind}`)}</strong>
              <small class="muted">{repeatLabel(rule)} · {rule.account_name ?? '?'} · {rule.next_date ? t('settings.next', { date: rule.next_date }) : t('settings.ended')}</small>
              {#if app.settings.module_properties === '1' && rule.bills.length > 0}<small class="pays-bill">{t('recurring.pays_bill', { bills: billNames(rule.bills) })}</small>{/if}
            </span>
            <strong class="num" class:income={rule.kind === 'income'} class:expense={rule.kind === 'expense'}>{money(rule.amount, rule.currency)}</strong>
            <label class="inline">
              <input type="checkbox" checked={rule.auto_confirm} onchange={(e) => updateRule(rule, e.currentTarget.checked, rule.end_date)} />
              {t('settings.auto')}
            </label>
            <input class="input end" type="date" aria-label={t('settings.end_date')} title={t('settings.end_date')} value={rule.end_date ?? ''} onchange={(e) => updateRule(rule, rule.auto_confirm, e.currentTarget.value || null)} />
            <button class="btn icon ghost" type="button" aria-label="{t('common.delete')}: {rule.description}" data-tooltip={t('common.delete')} onclick={() => deleteRule(rule)}><Icon name="trash" size={16} /></button>
          </div>
        {/each}
      </div>
    {/if}
  </section>

  <div class="two">
    <section class="card block">
      <h2>{t('settings.backups')}</h2>
      <p class="muted hint">{t('settings.backups_hint')}</p>
      <div class="row">
        <button class="btn primary" type="button" onclick={backupNow}>{t('settings.backup_now')}</button>
        <button class="btn" type="button" onclick={() => api.openFolder('backups')}>{t('settings.open_folder')}</button>
      </div>
      <div class="folder" role="group" aria-label={t('settings.backup_folder')}>
        <span class="muted small">{t('settings.backup_folder')}{backupFolder && !backupFolder.custom ? ` (${t('settings.backup_folder_default')})` : ''}</span>
        <code class="folder-path" data-testid="backup-folder-path">{backupFolder?.path ?? ''}</code>
        {#if backupFolder?.custom && !backupFolder.available}
          <p class="folder-warning small" role="alert" data-testid="backup-folder-unavailable">{t('settings.backup_folder_unavailable')}</p>
        {/if}
        <div class="row">
          <button class="btn" type="button" onclick={() => changeBackupFolder(false)}>{t('settings.backup_folder_change')}</button>
          {#if backupFolder?.custom}
            <button class="btn ghost" type="button" onclick={() => changeBackupFolder(true)}>{t('settings.backup_folder_reset')}</button>
          {/if}
        </div>
        <label class="check">
          <input type="checkbox" bind:checked={copyExisting} />
          <span>{t('settings.backup_folder_copy')}</span>
        </label>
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
      <div class="row">
        <span data-tooltip={t('common.coming_soon')}><button class="btn" type="button" disabled>{t('settings.import_excel')}</button></span>
      </div>
    </section>
  </div>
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

  .cat-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
  }

  .cat-title {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .new {
    display: flex;
    gap: 8px;
  }

  .new .input {
    width: 240px;
  }

  .cats {
    display: flex;
    flex-direction: column;
  }

  .cat {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 0;
    border-top: 1px solid var(--line);
    min-height: 52px;
  }

  .cat.archived {
    opacity: 0.65;
  }

  .name {
    flex: 1;
    font-weight: 600;
  }

  .class-select {
    width: 190px;
  }

  .merge {
    width: 150px;
  }

  .usage {
    min-width: 70px;
    text-align: right;
    font-size: 12px;
  }

  .rename {
    flex: 1;
    display: flex;
    gap: 8px;
  }

  h3 {
    margin: 8px 0 0;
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

  .recurring,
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

  .folder-warning {
    margin: 0;
    color: var(--expense);
  }

  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
  }

  .check input {
    accent-color: var(--accent);
  }

  .backups {
    display: flex;
    flex-direction: column;
  }

  .rule {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 130px auto 150px 40px;
    gap: 12px;
    align-items: center;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }

  .rule-name {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .pays-bill {
    color: var(--accent-ink);
  }

  .rule .num {
    text-align: right;
  }

  .inline {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
  }

  .inline input {
    accent-color: var(--accent);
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
