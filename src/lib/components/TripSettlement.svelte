<script lang="ts">
  import { api, type TripDetail, type TripRepayment, type TripSettlement } from '$lib/api';
  import { app, refresh } from '$lib/app.svelte';
  import { ask } from '$lib/confirm.svelte';
  import { dateLabel, money, signedMoney } from '$lib/format';
  import { errorText, t } from '$lib/i18n/index.svelte';
  import { toast } from '$lib/toast.svelte';
  import { pluralKey } from '$lib/vehicles';
  import Icon from './Icon.svelte';
  import TripRepaymentDialog from './TripRepaymentDialog.svelte';

  let { trip, settlement }: { trip: TripDetail; settlement: TripSettlement } = $props();

  let expanded = $state(false);
  let dialog = $state<{ repayment: TripRepayment | null; open: { from: number; to: number; amount: number } | null } | null>(null);
  let opener: HTMLElement | null = null;

  const nameOf = (id: number) => trip.participants.find((person) => person.id === id)?.name ?? '';

  function openDialog(repayment: TripRepayment | null, open: { from: number; to: number; amount: number } | null) {
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    dialog = { repayment, open };
  }

  function closeDialog() {
    dialog = null;
    if (opener?.isConnected) opener.focus();
    opener = null;
  }

  async function remove(repayment: TripRepayment) {
    const confirmed = await ask({
      title: t('trips.repayment_confirm_delete'),
      names: { from: nameOf(repayment.from_participant), to: nameOf(repayment.to_participant) },
      confirmLabel: t('common.delete'),
      danger: true,
    });
    if (!confirmed) return;
    try {
      await api.deleteTripRepayment(repayment.id);
      toast.success(t('trips.repayment_deleted'));
      refresh();
    } catch (e) {
      toast.error(errorText(e));
    }
  }
</script>

<section class="card section">
  <button class="section-head" type="button" aria-expanded={expanded} aria-controls="trip-settlement" onclick={() => (expanded = !expanded)}>
    <Icon name="chevron-down" size={16} />
    <span>{t('trips.settlement')}</span>
    <span class="count">{t(pluralKey('trips.people_count', trip.participants.length), { count: trip.participants.length })}</span>
  </button>
  {#if expanded}
    <div class="section-body" id="trip-settlement">
      <div class="balances">
        {#each settlement.balances as person (person.participant_id)}
          <div class="balance">
            <span class="muted">{nameOf(person.participant_id)}</span>
            <strong class="num" class:inc={person.balance > 0} class:exp={person.balance < 0}>{signedMoney(person.balance, app.baseCurrency, 0)}</strong>
            <span class="muted small num">{t('trips.balance_line', { share: money(person.share, app.baseCurrency, 0), paid: money(person.paid, app.baseCurrency, 0) })}</span>
          </div>
        {/each}
      </div>
      {#if settlement.transfers.length > 0}
        <h3>{t('trips.to_repay')}</h3>
        <ul class="list">
          {#each settlement.transfers as transfer (`${transfer.from}-${transfer.to}`)}
            <li>
              <span>{nameOf(transfer.from)} → {nameOf(transfer.to)}</span>
              <span class="end">
                <strong class="num">{money(transfer.amount, app.baseCurrency, 0)}</strong>
                <button class="btn sm" type="button" aria-label="{t('trips.repayment_record')}: {nameOf(transfer.from)} → {nameOf(transfer.to)}" onclick={() => openDialog(null, transfer)}>{t('trips.repayment_record')}</button>
              </span>
            </li>
          {/each}
        </ul>
      {/if}
      {#if settlement.repayments.length > 0}
        <h3>{t('trips.repayments')}</h3>
        <ul class="list">
          {#each settlement.repayments as repayment (repayment.id)}
            {@const label = `${dateLabel(repayment.date)} · ${nameOf(repayment.from_participant)} → ${nameOf(repayment.to_participant)}`}
            <li>
              <span>{label}</span>
              <span class="end">
                {#if repayment.account_name}<span class="tag">{repayment.account_name}</span>{/if}
                <strong class="num">{money(repayment.amount, repayment.currency)}</strong>
                <button class="btn icon ghost sm" type="button" aria-label="{t('common.edit')}: {label}" title={t('common.edit')} onclick={() => openDialog(repayment, null)}><Icon name="edit" size={14} /></button>
                <button class="btn icon ghost sm" type="button" aria-label="{t('common.delete')}: {label}" title={t('common.delete')} onclick={() => remove(repayment)}><Icon name="trash" size={14} /></button>
              </span>
            </li>
          {/each}
        </ul>
      {/if}
      {#if settlement.transfers.length === 0}
        <button class="btn sm add" type="button" onclick={() => openDialog(null, null)}>{t('trips.repayment_record')}</button>
      {/if}
    </div>
  {/if}
</section>

{#if dialog}
  <TripRepaymentDialog {trip} repayment={dialog.repayment} open={dialog.open} onclose={closeDialog} />
{/if}

<style>
  .section {
    padding: 0;
  }

  .section-head {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 12px 18px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    font-weight: 700;
    text-align: left;
    cursor: pointer;
  }

  .section-head :global(svg) {
    color: var(--muted);
    transform: rotate(-90deg);
  }

  .section-head[aria-expanded='true'] :global(svg) {
    transform: none;
  }

  .count {
    margin-left: auto;
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
  }

  .section-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 0 18px 14px;
  }

  .balances {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 8px;
  }

  .balance {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 10px;
    border: 1px solid var(--line);
    border-radius: 8px;
    font-size: 12px;
    min-width: 0;
  }

  .balance strong {
    font-size: 14px;
  }

  .inc {
    color: var(--income);
  }

  .exp {
    color: var(--expense);
  }

  .small {
    font-size: 12px;
  }

  h3 {
    margin: 4px 0 0;
    font-size: 12px;
    font-weight: 700;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 13px;
  }

  .list li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 6px 10px;
    border-radius: 8px;
    background: var(--bg);
  }

  .end {
    display: inline-flex;
    align-items: center;
    gap: 10px;
  }

  .btn.sm {
    height: 28px;
    min-height: 0;
  }

  .btn.icon.sm {
    width: 28px;
    padding: 0;
  }

  .add {
    align-self: flex-start;
  }

  .tag {
    display: inline-flex;
    align-items: center;
    height: 22px;
    padding: 0 8px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-ink);
    font-size: 11px;
    font-weight: 700;
    white-space: nowrap;
  }
</style>
