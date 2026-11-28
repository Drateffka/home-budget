<script lang="ts">
  let { step }: { step: string } = $props();
</script>

<svg viewBox="0 0 320 180" aria-hidden="true" class="tour-image">
  <rect class="bg" x="0.5" y="0.5" width="319" height="179" rx="10" />
  <path class="side" d="M10.5 0.5h40v179h-40a10 10 0 0 1-10-10v-159a10 10 0 0 1 10-10z" />
  <circle class="accent" cx="25.5" cy="16" r="7" />
  <rect class={step === 'quick_add' ? 'accent' : 'soft'} x="9" y="32" width="33" height="9" rx="4" />
  {#each ['dashboard', 'month', 'budget', 'accounts'] as item, i (item)}
    <rect class={step === item ? 'surface' : 'line-fill'} x="9" y={50 + i * 14} width="33" height="8" rx="3" />
  {/each}
  <rect class={step === 'settings' ? 'surface' : 'line-fill'} x="9" y="160" width="33" height="8" rx="3" />
  <rect class="surface" x="58" y="8" width="254" height="20" rx="5" />
  {#each [0, 1, 2, 3] as i (i)}
    <rect class="line-fill" x={66 + i * 62} y="15" width="40" height="6" rx="3" />
  {/each}

  {#if step === 'quick_add'}
    <rect class="surface" x="58" y="36" width="254" height="136" rx="8" />
    {#each [0, 1, 2, 3, 4] as i (i)}
      <rect class="line-fill" x="70" y={50 + i * 22} width="200" height="8" rx="4" />
    {/each}
    <rect class="scrim" x="0.5" y="0.5" width="319" height="179" rx="10" />
    <rect class="surface stroke" x="105" y="28" width="160" height="134" rx="9" />
    <rect class="line-fill" x="117" y="38" width="64" height="7" rx="3" />
    <rect class="soft" x="117" y="54" width="136" height="16" rx="5" />
    <rect class="surface" x="119" y="56" width="44" height="12" rx="4" />
    <rect class="expense" x="160" y="82" width="56" height="12" rx="3" />
    <rect class="expense" x="117" y="100" width="136" height="2" />
    {#each [0, 1, 2] as i (i)}
      <rect class="stroke surface" x={117 + i * 46} y="110" width="40" height="12" rx="6" />
    {/each}
    <rect class="accent" x="183" y="136" width="70" height="16" rx="5" />
  {:else if step === 'month'}
    <rect class="surface stroke" x="58" y="36" width="176" height="136" rx="8" />
    {#each [0, 1] as day (day)}
      <rect class="muted" x="68" y={46 + day * 64} width="38" height="5" rx="2" />
      {#each [0, 1, 2] as row (row)}
        <circle class="soft" cx="74" cy={63 + day * 64 + row * 15} r="5" />
        <rect class="line-fill" x="84" y={60 + day * 64 + row * 15} width={70 - row * 10} height="6" rx="3" />
        <rect class={day === 0 && row === 1 ? 'accent' : 'expense'} x="194" y={60 + day * 64 + row * 15} width="30" height="6" rx="3" />
      {/each}
    {/each}
    <rect class="surface stroke" x="242" y="36" width="70" height="136" rx="8" />
    {#each [0, 1, 2, 3] as i (i)}
      <rect class="line-fill" x="250" y={48 + i * 28} width="40" height="5" rx="2" />
      <rect class="track" x="250" y={58 + i * 28} width="54" height="5" rx="2.5" />
      <rect class={i === 2 ? 'expense' : 'accent'} x="250" y={58 + i * 28} width={[40, 24, 54, 12][i]} height="5" rx="2.5" />
    {/each}
  {:else if step === 'budget'}
    <rect class="surface stroke" x="58" y="36" width="254" height="136" rx="8" />
    <rect class="line-fill" x="70" y="46" width="70" height="7" rx="3" />
    <rect class="stroke surface" x="226" y="43" width="74" height="13" rx="4" />
    {#each [0, 1, 2, 3, 4] as i (i)}
      <rect class="line-fill" x="70" y={68 + i * 20} width="56" height="6" rx="3" />
      <rect class="track" x="136" y={68 + i * 20} width="120" height="6" rx="3" />
      <rect class={i === 3 ? 'expense' : 'accent'} x="136" y={68 + i * 20} width={[90, 60, 30, 120, 75][i]} height="6" rx="3" />
      <rect class="muted" x="266" y={68 + i * 20} width="34" height="6" rx="3" />
    {/each}
  {:else if step === 'dashboard'}
    {#each [0, 1, 2] as i (i)}
      <rect class="surface stroke" x={58 + i * 86} y="36" width="82" height="38" rx="7" />
      <rect class="line-fill" x={66 + i * 86} y="45" width="40" height="5" rx="2" />
      <rect class={i === 1 ? 'expense' : 'accent'} x={66 + i * 86} y="57" width="52" height="8" rx="3" />
    {/each}
    <rect class="surface stroke" x="58" y="80" width="254" height="92" rx="8" />
    {#each [0, 1, 2, 3, 4, 5, 6, 7] as i (i)}
      <rect class="accent" x={74 + i * 29} y={160 - [50, 56, 46, 62, 58, 66, 54, 60][i]} width="9" height={[50, 56, 46, 62, 58, 66, 54, 60][i]} rx="2" />
      <rect class="expense" x={85 + i * 29} y={160 - [40, 44, 50, 38, 46, 42, 48, 36][i]} width="9" height={[40, 44, 50, 38, 46, 42, 48, 36][i]} rx="2" />
    {/each}
  {:else if step === 'accounts'}
    {#each [0, 1, 2] as i (i)}
      <rect class="surface stroke" x="58" y={36 + i * 46} width="150" height="40" rx="7" />
      <circle class="soft" cx="76" cy={56 + i * 46} r="9" />
      <rect class="line-fill" x="92" y={47 + i * 46} width="54" height="6" rx="3" />
      <rect class="muted" x="92" y={59 + i * 46} width="32" height="5" rx="2" />
      <rect class="accent" x="160" y={52 + i * 46} width="38" height="8" rx="3" />
    {/each}
    <rect class="surface stroke" x="216" y="36" width="96" height="132" rx="8" />
    <rect class="line-fill" x="226" y="46" width="44" height="6" rx="3" />
    {#each [0, 1, 2, 3] as i (i)}
      <rect class="muted" x="226" y={66 + i * 18} width="22" height="6" rx="3" />
      <rect class="line-fill" x="266" y={66 + i * 18} width="36" height="6" rx="3" />
    {/each}
    <rect class="accent" x="226" y="142" width="76" height="16" rx="5" />
  {:else}
    <rect class="surface stroke" x="58" y="36" width="254" height="62" rx="8" />
    {#each [0, 1] as i (i)}
      <rect class="line-fill" x="70" y={50 + i * 24} width="110" height="6" rx="3" />
      <rect class={i === 0 ? 'accent' : 'track'} x="270" y={46 + i * 24} width="28" height="14" rx="7" />
      <circle class="surface" cx={i === 0 ? 291 : 277} cy={53 + i * 24} r="5" />
    {/each}
    <rect class="surface stroke" x="58" y="106" width="254" height="66" rx="8" />
    {#each [0, 1, 2] as i (i)}
      <circle class="accent" cx="74" cy={121 + i * 18} r="5" />
      <rect class="line-fill" x="86" y={118 + i * 18} width="130" height="6" rx="3" />
      <rect class="stroke surface" x="254" y={114 + i * 18} width="46" height="13" rx="4" />
    {/each}
  {/if}
</svg>

<style>
  .tour-image {
    display: block;
    width: 100%;
    max-width: 360px;
    height: auto;
    margin: 0 auto;
  }

  .bg {
    fill: var(--bg);
    stroke: var(--line);
  }

  .side {
    fill: var(--side);
  }

  .surface {
    fill: var(--surface);
  }

  .stroke {
    stroke: var(--line);
  }

  .line-fill {
    fill: var(--line);
  }

  .track {
    fill: var(--surface-2);
  }

  .muted {
    fill: var(--muted);
    opacity: 0.5;
  }

  .accent {
    fill: var(--accent);
  }

  .soft {
    fill: var(--accent-soft);
  }

  .expense {
    fill: var(--expense);
  }

  .scrim {
    fill: var(--scrim);
  }
</style>
