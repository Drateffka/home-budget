<script lang="ts">
  let {
    step,
    budget = false,
    properties = false,
    vehicles = false,
    investments = false,
    trips = false,
  }: { step: string; budget?: boolean; properties?: boolean; vehicles?: boolean; investments?: boolean; trips?: boolean } = $props();

  const propertySteps = ['properties', 'property_detail', 'valuations', 'property_quick_add', 'bill_schedules', 'bills_board'];
  const menu = $derived([
    'dashboard',
    'month',
    ...(budget ? ['budget'] : []),
    'accounts',
    ...(properties ? ['properties'] : []),
    ...(vehicles ? ['vehicles'] : []),
    ...(investments ? ['investments'] : []),
    ...(trips ? ['trips'] : []),
  ]);
  const current = $derived(step === 'import' ? 'month' : propertySteps.includes(step) ? 'properties' : step);
</script>

<svg viewBox="0 0 320 180" aria-hidden="true" class="tour-image">
  <rect class="bg" x="0.5" y="0.5" width="319" height="179" rx="10" />
  <path class="side" d="M10.5 0.5h40v179h-40a10 10 0 0 1-10-10v-159a10 10 0 0 1 10-10z" />
  <circle class="accent" cx="25.5" cy="16" r="7" />
  <rect class={step === 'quick_add' ? 'accent' : 'soft'} x="9" y="32" width="33" height="9" rx="4" />
  {#each menu as item, i (item)}
    <rect class={current === item ? 'surface' : 'line-fill'} x="9" y={50 + i * 14} width="33" height="8" rx="3" />
    {#if item === 'properties'}<circle class="bad" cx="40" cy={51 + i * 14} r="3.5" />{/if}
  {/each}
  <rect class={current === 'settings' ? 'surface' : 'line-fill'} x="9" y="160" width="33" height="8" rx="3" />
  <rect class="surface" x="58" y="8" width="254" height="20" rx="5" />
  {#each [0, 1, 2, 3] as i (i)}
    <rect class="line-fill" x={66 + i * 62} y="15" width="40" height="6" rx="3" />
  {/each}

  {#if step === 'properties'}
    {#each [0, 1, 2, 3] as i (i)}
      <rect class="surface stroke" x={58 + i * 64} y="36" width="58" height="30" rx="6" />
      <rect class="line-fill" x={65 + i * 64} y="43" width="30" height="4" rx="2" />
      <rect class={i === 1 || i === 3 ? 'expense' : 'accent'} x={65 + i * 64} y="53" width="36" height="6" rx="3" />
    {/each}
    <rect class="surface stroke" x="58" y="74" width="254" height="98" rx="8" />
    <rect class="muted" x="68" y="84" width="40" height="5" rx="2" />
    {#each [0, 1, 2] as i (i)}
      <rect class="line-fill" x="58" y={98 + i * 24} width="254" height="1" />
      <rect class="accent" x="68" y={106 + i * 24} width="52" height="6" rx="3" />
      <rect class="muted" x="68" y={115 + i * 24} width="34" height="4" rx="2" />
      <rect class="line-fill" x="150" y={108 + i * 24} width="40" height="6" rx="3" />
      <rect class="line-fill" x="206" y={108 + i * 24} width="26" height="6" rx="3" />
      <rect class={i === 1 ? 'expense' : 'accent'} x="246" y={108 + i * 24} width="26" height="6" rx="3" />
      <rect class="stroke surface" x="286" y={105 + i * 24} width="14" height="12" rx="3" />
    {/each}
  {:else if step === 'property_detail'}
    <rect class="line-fill" x="58" y="36" width="90" height="9" rx="4" />
    <rect class="muted" x="58" y="50" width="130" height="5" rx="2" />
    {#each [0, 1, 2] as i (i)}
      <rect class="surface stroke" x={58 + i * 86} y="62" width="82" height="30" rx="6" />
      <rect class="line-fill" x={65 + i * 86} y="69" width="36" height="4" rx="2" />
      <rect class={i === 1 ? 'expense' : 'accent'} x={65 + i * 86} y="78" width="44" height="7" rx="3" />
    {/each}
    <rect class="surface stroke" x="58" y="98" width="254" height="48" rx="7" />
    {#each [0, 1, 2] as row (row)}
      <rect class="line-fill" x="66" y={106 + row * 13} width="34" height="5" rx="2" />
      {#each [0, 1, 2, 3, 4, 5, 6, 7] as col (col)}
        <rect class={row === 0 ? 'soft' : (row + col) % 3 === 0 ? 'expense' : 'track'} x={110 + col * 24} y={106 + row * 13} width="18" height="5" rx="2" />
      {/each}
    {/each}
    <rect class="line-fill" x="58" y="152" width="254" height="1" />
    <rect class="bad" x="58" y="158" width="62" height="14" rx="4" />
    <rect class="ink" x="126" y="158" width="62" height="14" rx="4" />
  {:else if step === 'valuations'}
    <rect class="surface" x="58" y="36" width="254" height="136" rx="8" />
    {#each [0, 1, 2, 3] as i (i)}
      <rect class="line-fill" x="70" y={50 + i * 28} width="200" height="8" rx="4" />
    {/each}
    <rect class="scrim" x="0.5" y="0.5" width="319" height="179" rx="10" />
    <rect class="surface stroke" x="95" y="22" width="180" height="148" rx="9" />
    <rect class="line-fill" x="107" y="32" width="80" height="7" rx="3" />
    <rect class="muted" x="107" y="44" width="150" height="4" rx="2" />
    <rect class="stroke surface" x="107" y="56" width="70" height="14" rx="4" />
    <rect class="stroke surface" x="183" y="56" width="50" height="14" rx="4" />
    <rect class="accent" x="239" y="56" width="24" height="14" rx="4" />
    {#each [0, 1, 2] as i (i)}
      <rect class="line-fill" x="107" y={84 + i * 24} width="156" height="1" />
      <rect class="muted" x="107" y={92 + i * 24} width="30" height="5" rx="2" />
      <rect class={i === 1 ? 'soft' : 'line-fill'} x="145" y={91 + i * 24} width="48" height="7" rx="3" />
      <rect class={i === 2 ? 'ink' : 'line-fill'} x="211" y={92 + i * 24} width="52" height="5" rx="2" />
    {/each}
  {:else if step === 'property_quick_add'}
    <rect class="surface" x="58" y="36" width="254" height="136" rx="8" />
    {#each [0, 1, 2, 3, 4] as i (i)}
      <rect class="line-fill" x="70" y={50 + i * 22} width="200" height="8" rx="4" />
    {/each}
    <rect class="scrim" x="0.5" y="0.5" width="319" height="179" rx="10" />
    <rect class="surface stroke" x="105" y="22" width="160" height="148" rx="9" />
    <rect class="line-fill" x="117" y="32" width="64" height="7" rx="3" />
    <rect class="soft" x="117" y="46" width="136" height="16" rx="5" />
    <rect class="surface" x="119" y="48" width="44" height="12" rx="4" />
    <rect class="expense" x="160" y="70" width="56" height="12" rx="3" />
    {#each [0, 1, 2] as i (i)}
      <rect class="stroke surface" x={117 + i * 46} y="92" width="40" height="12" rx="6" />
    {/each}
    <rect class="soft" x="117" y="112" width="136" height="16" rx="5" />
    <path class="accent" d="M125 124v-6l5-4 5 4v6z" />
    <rect class="accent" x="140" y="117" width="54" height="6" rx="3" />
    <rect class="accent" x="183" y="142" width="70" height="16" rx="5" />
  {:else if step === 'bill_schedules'}
    <rect class="line-fill" x="58" y="36" width="90" height="9" rx="4" />
    <rect class="surface stroke" x="58" y="52" width="254" height="120" rx="8" />
    <rect class="line-fill" x="70" y="62" width="70" height="6" rx="3" />
    {#each [0, 1, 2] as i (i)}
      <rect class="line-fill" x="58" y={78 + i * 22} width="254" height="1" />
      <rect class="accent" x="70" y={86 + i * 22} width="44" height="6" rx="3" />
      <rect class="muted" x="124" y={86 + i * 22} width="54" height="5" rx="2" />
      <rect class="line-fill" x="190" y={86 + i * 22} width="30" height="6" rx="3" />
      <rect class={['ok', 'bad', 'na'][i]} x="232" y={83 + i * 22} width="34" height="11" rx="5.5" />
      <rect class="stroke surface" x="276" y={83 + i * 22} width="12" height="11" rx="3" />
      <rect class="stroke surface" x="291" y={83 + i * 22} width="12" height="11" rx="3" />
    {/each}
    <rect class="stroke surface" x="70" y="148" width="74" height="16" rx="5" />
    <rect class="accent" x="78" y="154" width="58" height="4" rx="2" />
  {:else if step === 'bills_board'}
    {#each [0, 1] as i (i)}
      <rect class={i === 1 ? 'soft' : 'line-fill'} x={58 + i * 50} y="33" width="44" height="7" rx="3" />
    {/each}
    <rect class="surface stroke" x="58" y="44" width="254" height="84" rx="8" />
    {#each [0, 1, 2, 3] as row (row)}
      <rect class="line-fill" x="66" y={50 + row * 19} width="50" height="6" rx="3" />
      {#each [0, 1, 2, 3, 4, 5] as col (col)}
        <rect class={row === 1 && col === 5 ? 'bad' : row === 2 && col === 3 ? 'warn' : row === 3 && col % 2 === 1 ? 'na' : 'ok'} x={124 + col * 31} y={47 + row * 19} width="26" height="12" rx="6" />
      {/each}
    {/each}
    <rect class="selected" x="276.5" y="64.5" width="30" height="15" rx="7.5" />
    <rect class="surface stroke" x="58" y="134" width="254" height="38" rx="8" />
    <rect class="line-fill" x="68" y="143" width="90" height="6" rx="3" />
    <rect class="bad" x="68" y="155" width="40" height="9" rx="4.5" />
    <rect class="muted" x="116" y="157" width="60" height="5" rx="2" />
    <rect class="accent" x="238" y="150" width="64" height="15" rx="5" />
  {:else if step === 'vehicles'}
    {#each [0, 1, 2] as i (i)}
      <rect class="surface stroke" x={58 + i * 86} y="36" width="82" height="50" rx="7" />
      <rect class="line-fill" x={66 + i * 86} y="45" width="40" height="6" rx="3" />
      <rect class="expense" x={66 + i * 86} y="58" width="50" height="8" rx="3" />
      <rect class="muted" x={66 + i * 86} y="72" width="34" height="5" rx="2" />
    {/each}
    <rect class="surface stroke" x="58" y="94" width="254" height="78" rx="8" />
    <rect class="line-fill" x="68" y="103" width="60" height="6" rx="3" />
    <path class="chart-line" d="M72 160 L110 150 L148 154 L186 138 L224 142 L262 126 L298 130" />
    <rect class="warn" x="236" y="101" width="66" height="12" rx="6" />
  {:else if step === 'investments'}
    <rect class="surface stroke" x="58" y="36" width="254" height="136" rx="8" />
    <rect class="line-fill" x="68" y="46" width="60" height="6" rx="3" />
    {#each [0, 1, 2, 3] as i (i)}
      <rect class="line-fill" x="58" y={62 + i * 26} width="254" height="1" />
      <rect class="ink" x="68" y={72 + i * 26} width={[64, 48, 56, 40][i]} height="6" rx="3" />
      <rect class="muted" x="150" y={72 + i * 26} width="40" height="6" rx="3" />
      <rect class="line-fill" x="204" y={72 + i * 26} width="40" height="6" rx="3" />
      <rect class={i === 2 ? 'expense' : 'accent'} x="262" y={72 + i * 26} width="36" height="6" rx="3" />
    {/each}
  {:else if step === 'trips'}
    {#each [0, 1, 2] as i (i)}
      <rect class="surface stroke" x={58 + i * 86} y="36" width="82" height="50" rx="7" />
      <rect class="ink" x={66 + i * 86} y="45" width={[46, 38, 52][i]} height="6" rx="3" />
      <rect class="muted" x={66 + i * 86} y="56" width="40" height="5" rx="2" />
      <rect class="expense" x={66 + i * 86} y="70" width="44" height="8" rx="3" />
    {/each}
    <rect class="surface stroke" x="58" y="94" width="150" height="78" rx="8" />
    <rect class="line-fill" x="68" y="103" width="60" height="6" rx="3" />
    {#each [0, 1, 2] as i (i)}
      <rect class="muted" x="68" y={120 + i * 16} width="34" height="5" rx="2" />
      <rect class="track" x="110" y={120 + i * 16} width="88" height="5" rx="2" />
      <rect class="expense" x="110" y={120 + i * 16} width={[70, 44, 22][i]} height="5" rx="2" />
    {/each}
    <rect class="surface stroke" x="214" y="94" width="98" height="78" rx="8" />
    <rect class="line-fill" x="224" y="103" width="50" height="6" rx="3" />
    {#each [0, 1] as i (i)}
      <rect class="muted" x="224" y={120 + i * 18} width="30" height="5" rx="2" />
      <rect class={i === 0 ? 'accent' : 'expense'} x="268" y={120 + i * 18} width="34" height="6" rx="3" />
    {/each}
    <rect class="accent" x="224" y="155" width="78" height="10" rx="4" />
  {:else if step === 'import'}
    <rect class="line-fill" x="58" y="36" width="70" height="9" rx="4" />
    <rect class="accent" x="242" y="33" width="70" height="15" rx="5" />
    <rect class="surface stroke" x="58" y="54" width="254" height="118" rx="8" />
    {#each [0, 1, 2, 3, 4] as i (i)}
      {#if i === 2}<rect class="warn" x="60" y="101" width="250" height="22" />{/if}
      {#if i > 0}<rect class="line-fill" x="58" y={54 + i * 23.5} width="254" height="1" />{/if}
      <rect class="stroke surface" x="66" y={61.5 + i * 23.5} width="9" height="9" rx="2" />
      <rect class="muted" x="82" y={63.5 + i * 23.5} width="26" height="5" rx="2" />
      <rect class="line-fill" x="116" y={63 + i * 23.5} width={[58, 44, 62, 50, 40][i]} height="6" rx="3" />
      <rect class={i === 3 ? 'accent' : 'expense'} x="190" y={63 + i * 23.5} width="30" height="6" rx="3" />
      <rect class="stroke surface" x="232" y={60 + i * 23.5} width="70" height="12" rx="4" />
    {/each}
  {:else if step === 'quick_add'}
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

  .ink {
    fill: var(--ink);
  }

  .ok {
    fill: var(--ok-bg);
    stroke: var(--ok-fg);
  }

  .bad {
    fill: var(--bad-bg);
  }

  .warn {
    fill: var(--warn-bg);
    stroke: var(--warn-fg);
  }

  .na {
    fill: var(--na-bg);
    stroke: var(--line);
  }

  .chart-line {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2;
    stroke-linejoin: round;
  }

  .selected {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.5;
  }
</style>
