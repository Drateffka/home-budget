<script lang="ts">
  let { name, size = 20, stroke = 1.75 }: { name: string; size?: number; stroke?: number } = $props();
</script>

<svg aria-hidden="true" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={stroke} stroke-linecap="round" stroke-linejoin="round">
  {#if name === 'dashboard'}
    <rect x="3" y="3" width="7" height="9" rx="1.5" /><rect x="14" y="3" width="7" height="5" rx="1.5" /><rect x="14" y="12" width="7" height="9" rx="1.5" /><rect x="3" y="16" width="7" height="5" rx="1.5" />
  {:else if name === 'month'}
    <rect x="3" y="4" width="18" height="17" rx="2" /><path d="M16 2v4M8 2v4M3 10h18" />
  {:else if name === 'budget'}
    <circle cx="12" cy="12" r="9" /><circle cx="12" cy="12" r="5" /><circle cx="12" cy="12" r="1" />
  {:else if name === 'accounts'}
    <rect x="3" y="6" width="18" height="14" rx="2" /><path d="M3 10h18M16 15h2M7 6V4h10v2" />
  {:else if name === 'property'}
    <path d="M3 10l9-6 9 6v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z" /><path d="M9 21v-6h6v6" />
  {:else if name === 'vehicle'}
    <path d="M5 17h14M5 17v2M19 17v2M3 13l2-6h14l2 6v4H3zM7 14h.01M17 14h.01" />
  {:else if name === 'import'}
    <path d="M12 3v12M7 10l5 5 5-5M5 21h14" />
  {:else if name === 'settings'}
    <path d="M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12" /><circle cx="16" cy="6" r="2" /><circle cx="10" cy="12" r="2" /><circle cx="18" cy="18" r="2" />
  {:else if name === 'up'}
    <path d="M12 19V5M5 12l7-7 7 7" />
  {:else if name === 'down'}
    <path d="M12 5v14M19 12l-7 7-7-7" />
  {:else if name === 'investment'}
    <path d="M3 17l6-6 4 4 8-8M14 7h7v7" />
  {:else if name === 'suitcase'}
    <rect x="3" y="7" width="18" height="13" rx="2" /><path d="M9 7V5a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2M8 11v4M16 11v4" />
  {:else if name === 'eye'}
    <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z" /><circle cx="12" cy="12" r="3" />
  {:else if name === 'plus'}
    <path d="M12 5v14M5 12h14" />
  {:else if name === 'minus'}
    <path d="M5 12h14" />
  {:else if name === 'left'}
    <path d="M15 18l-6-6 6-6" />
  {:else if name === 'right'}
    <path d="M9 18l6-6-6-6" />
  {:else if name === 'search'}
    <circle cx="11" cy="11" r="7" /><path d="M20 20l-3.5-3.5" />
  {:else if name === 'close'}
    <path d="M6 6l12 12M18 6L6 18" />
  {:else if name === 'expense'}
    <path d="M7 7l10 10M17 8v9H8" />
  {:else if name === 'income'}
    <path d="M17 17L7 7M16 7H7v9" />
  {:else if name === 'transfer'}
    <path d="M7 7h13l-4-4M17 17H4l4 4" />
  {:else if name === 'percent'}
    <path d="M19 5L5 19M7 4.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5M17 14.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5" />
  {:else if name === 'forgive'}
    <path d="M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18M9 9l6 6M15 9l-6 6" />
  {:else if name === 'refund'}
    <path d="M9 14L4 9l5-5" /><path d="M4 9h10a6 6 0 0 1 0 12h-4" />
  {:else if name === 'edit'}
    <path d="M4 20h4L19 9l-4-4L4 16z" /><path d="M13 7l4 4" />
  {:else if name === 'archive'}
    <rect x="3" y="4" width="18" height="5" rx="1" /><path d="M5 9v10a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V9M10 13h4" />
  {:else if name === 'trash'}
    <path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3" />
  {:else if name === 'refresh'}
    <path d="M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5" />
  {:else if name === 'export'}
    <path d="M12 15V3M7 8l5-5 5 5M5 21h14" />
  {:else if name === 'check'}
    <circle cx="12" cy="12" r="9" /><path d="M8 12.5l2.5 2.5L16 9.5" />
  {:else if name === 'info'}
    <circle cx="12" cy="12" r="9" /><path d="M12 11v5M12 8h.01" />
  {:else if name === 'alert'}
    <circle cx="12" cy="12" r="9" /><path d="M12 7v6M12 16.5h.01" />
  {:else if name === 'help'}
    <circle cx="12" cy="12" r="9" /><path d="M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6v.6M12 17h.01" />
  {:else if name === 'bill'}
    <path d="M6 2h12v20l-3-2-3 2-3-2-3 2z" /><path d="M9 7h6M9 11h6M9 15h4" />
  {:else if name === 'paid'}
    <path d="M5 12l5 5 9-10" />
  {:else if name === 'missing'}
    <path d="M12 6v8M12 18h.01" />
  {:else if name === 'unusual'}
    <path d="M4 14c3-6 5 4 8-2s5 4 8-2" />
  {:else if name === 'skipped'}
    <path d="M6 12h12" />
  {:else if name === 'pending'}
    <circle cx="12" cy="12" r="8" /><path d="M12 8v4l3 2" />
  {:else if name === 'merge'}
    <path d="M8 6l4-4 4 4M12 2v10.3a4 4 0 0 1-1.17 2.83L4 22M20 22l-5-5" />
  {:else if name === 'duplicate'}
    <rect x="9" y="9" width="11" height="11" rx="2" /><path d="M5 15H4V4h11v1" />
  {:else if name === 'more'}
    <circle cx="5" cy="12" r="1" /><circle cx="12" cy="12" r="1" /><circle cx="19" cy="12" r="1" />
  {:else if name === 'chevron-down'}
    <path d="M6 9l6 6 6-6" />
  {/if}
</svg>
