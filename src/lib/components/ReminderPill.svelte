<script lang="ts">
  import type { VehicleReminder } from '$lib/api';
  import { reminderPill, statusShort } from '$lib/reminders.svelte';

  let { reminder, short = false }: { reminder: VehicleReminder; short?: boolean } = $props();

  const tone = $derived(reminder.done_at ? 'done' : (reminder.status ?? 'scheduled'));
</script>

<span class="reminder-pill {tone}" class:short>{short ? statusShort(reminder) : reminderPill(reminder)}</span>

<style>
  .reminder-pill {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: 24px;
    min-width: 150px;
    padding: 2px 10px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    background: var(--na-bg);
    color: var(--na-fg);
  }

  .short {
    min-width: 0;
  }

  .overdue {
    background: color-mix(in srgb, var(--expense) 22%, var(--surface));
    color: var(--warn-fg);
  }

  .upcoming {
    background: var(--warn-bg);
    color: var(--warn-fg);
  }
</style>
