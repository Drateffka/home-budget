<script lang="ts">
  import Icon from './Icon.svelte';

  let { text }: { text: string } = $props();

  const margin = 8;
  const gap = 6;

  let button = $state<HTMLButtonElement>();
  let tip = $state<HTMLSpanElement>();
  let open = $state(false);
  let left = $state(0);
  let top = $state(0);

  function show() {
    open = true;
  }

  function hide() {
    open = false;
  }

  function place() {
    if (!button || !tip) return;
    const anchor = button.getBoundingClientRect();
    const box = tip.getBoundingClientRect();
    const centre = anchor.left + anchor.width / 2 - box.width / 2;
    left = Math.max(margin, Math.min(centre, window.innerWidth - margin - box.width));
    const above = anchor.top - gap - box.height;
    top = above >= margin ? above : Math.min(anchor.bottom + gap, window.innerHeight - margin - box.height);
  }

  $effect(() => {
    if (!open) return;
    place();
    window.addEventListener('scroll', place, true);
    window.addEventListener('resize', place);
    return () => {
      window.removeEventListener('scroll', place, true);
      window.removeEventListener('resize', place);
    };
  });

  function onclick(event: MouseEvent) {
    event.preventDefault();
    event.stopPropagation();
    show();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Escape' && open) {
      event.stopPropagation();
      hide();
    }
  }
</script>

<button
  bind:this={button}
  class="btn icon ghost help-tip"
  type="button"
  aria-label={text}
  onmouseenter={show}
  onmouseleave={hide}
  onfocus={show}
  onblur={hide}
  {onclick}
  {onkeydown}
>
  <Icon name="help" size={16} />
</button>
{#if open}
  <span bind:this={tip} class="tip" aria-hidden="true" style:left="{left}px" style:top="{top}px">{text}</span>
{/if}

<style>
  .btn.help-tip {
    flex: none;
    width: 28px;
    height: 28px;
    align-self: center;
    vertical-align: middle;
  }

  .tip {
    position: fixed;
    z-index: 100;
    width: max-content;
    max-width: min(320px, calc(100vw - 16px));
    padding: 6px 10px;
    border-radius: 6px;
    background: var(--ink);
    color: var(--bg);
    font-size: 12px;
    font-weight: 500;
    line-height: 1.4;
    white-space: normal;
    text-align: left;
    pointer-events: none;
  }
</style>
