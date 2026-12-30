<script lang="ts">
  import { tick } from 'svelte';
  import { api, type Category } from '$lib/api';
  import type { LineScope } from '$lib/categoryRules';
  import { refresh } from '$lib/app.svelte';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import Icon from './Icon.svelte';

  let {
    kind,
    scope,
    oncreated,
    adding = $bindable(),
    chip = true,
    label = t('common.new_category'),
  }: { kind: Category['kind']; scope: LineScope; oncreated: (category: Category) => void; adding?: boolean; chip?: boolean; label?: string } = $props();

  let newName = $state('');
  let saving = $state(false);
  let input: HTMLInputElement | undefined = $state();
  let plus: HTMLButtonElement | undefined = $state();

  async function open() {
    adding = true;
    await tick();
    input?.focus();
  }

  async function close() {
    adding = false;
    newName = '';
    await tick();
    plus?.focus();
  }

  async function add() {
    const name = newName.trim();
    if (!name || saving) return;
    saving = true;
    try {
      const expenseClass = kind === 'expense' ? 'operating' : null;
      const id = await api.createCategory(kind, name, expenseClass, scope);
      adding = false;
      newName = '';
      oncreated({ id, kind, expense_class: expenseClass, name, parent_id: null, sort_order: 0, scope, archived: false, fuel: false, usage: 0, plans: 0, rules: 0, bills: 0, import_rules: 0 });
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    } finally {
      saving = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Enter') {
      event.preventDefault();
      event.stopPropagation();
      add();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      close();
    }
  }
</script>

{#if adding}
  <span class="new-category">
    <input class="input" bind:this={input} bind:value={newName} maxlength="60" placeholder={t('common.new_category')} aria-label={label} onkeydown={onKeydown} />
    <button class="btn primary" type="button" disabled={saving || newName.trim() === ''} onclick={add}>{t('common.add')}</button>
  </span>
{:else}
  <button class={chip ? 'chip plus' : 'btn icon ghost plus'} type="button" bind:this={plus} aria-label={label} title={label} onclick={open}><Icon name="plus" size={16} stroke={2} /></button>
{/if}

<style>
  .plus {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0 10px;
  }

  .chip.plus {
    height: auto;
    min-height: 32px;
  }

  .btn.plus {
    width: 32px;
    height: 32px;
    padding: 0;
  }

  .new-category {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    min-width: 0;
  }

  .new-category .input {
    width: 150px;
    min-width: 0;
    height: 32px;
  }

  .new-category .btn {
    height: 32px;
  }
</style>
