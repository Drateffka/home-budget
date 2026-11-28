<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import Icon from '$lib/components/Icon.svelte';
</script>

<div class="page">
  <div class="page-head">
    <h1>{t('import.title')}</h1>
  </div>
  <div class="card soon">
    <span class="icon"><Icon name="import" size={28} /></span>
    <strong>{t('common.coming_soon')}</strong>
    <p class="muted">{t('import.soon')}</p>
  </div>
</div>

<style>
  .soon {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 48px;
    text-align: center;
  }

  .soon p {
    margin: 0;
    max-width: 520px;
    line-height: 1.5;
  }

  .icon {
    width: 56px;
    height: 56px;
    border-radius: var(--radius);
    background: var(--accent-soft);
    color: var(--accent-ink);
    display: flex;
    align-items: center;
    justify-content: center;
  }
</style>
