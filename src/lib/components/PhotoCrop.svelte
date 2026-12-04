<script lang="ts">
  import { closeOnBackdrop } from '$lib/backdrop';
  import { onMount } from 'svelte';
  import { t } from '$lib/i18n/index.svelte';
  import { renderPhoto } from '$lib/photo';

  let { image, onsave, oncancel }: { image: HTMLImageElement; onsave: (photo: string) => void; oncancel: () => void } = $props();

  const frame = 240;
  const minZoom = 1;
  const maxZoom = 4;
  const zoomStep = 0.1;
  const moveStep = 10;
  const uid = $props.id();

  let zoom = $state(1);
  let panX = $state(0);
  let panY = $state(0);
  let error = $state('');
  let frameElement = $state<HTMLButtonElement | null>(null);
  let dragFrom: { x: number; y: number } | null = null;

  const imageWidth = $derived(image.naturalWidth);
  const imageHeight = $derived(image.naturalHeight);
  const scale = $derived((frame / Math.min(imageWidth, imageHeight)) * zoom);
  const visible = $derived(frame / scale);
  const limitX = $derived(Math.max(0, (imageWidth - visible) / 2));
  const limitY = $derived(Math.max(0, (imageHeight - visible) / 2));
  const shownX = $derived(clamp(panX, limitX));
  const shownY = $derived(clamp(panY, limitY));
  const left = $derived(frame / 2 - (imageWidth / 2 + shownX) * scale);
  const top = $derived(frame / 2 - (imageHeight / 2 + shownY) * scale);

  onMount(() => frameElement?.focus());

  function clamp(value: number, limit: number) {
    return Math.min(limit, Math.max(-limit, value));
  }

  function move(dx: number, dy: number) {
    panX = clamp(shownX - dx / scale, limitX);
    panY = clamp(shownY - dy / scale, limitY);
  }

  function setZoom(value: number) {
    zoom = Math.min(maxZoom, Math.max(minZoom, Math.round(value * 100) / 100));
  }

  function onPointerDown(event: PointerEvent) {
    frameElement?.setPointerCapture(event.pointerId);
    dragFrom = { x: event.clientX, y: event.clientY };
  }

  function onPointerMove(event: PointerEvent) {
    if (!dragFrom) return;
    move(event.clientX - dragFrom.x, event.clientY - dragFrom.y);
    dragFrom = { x: event.clientX, y: event.clientY };
  }

  function onPointerUp() {
    dragFrom = null;
  }

  function onFrameKeydown(event: KeyboardEvent) {
    const moves: Record<string, [number, number]> = {
      ArrowLeft: [-moveStep, 0],
      ArrowRight: [moveStep, 0],
      ArrowUp: [0, -moveStep],
      ArrowDown: [0, moveStep],
    };
    if (moves[event.key]) {
      event.preventDefault();
      move(...moves[event.key]);
    } else if (event.key === '+' || event.key === '=') {
      event.preventDefault();
      setZoom(zoom + zoomStep);
    } else if (event.key === '-') {
      event.preventDefault();
      setZoom(zoom - zoomStep);
    }
  }

  function onDialogKeydown(event: KeyboardEvent) {
    event.stopPropagation();
    if (event.key === 'Escape') oncancel();
  }

  function save() {
    try {
      onsave(renderPhoto(image, { x: imageWidth / 2 + shownX - visible / 2, y: imageHeight / 2 + shownY - visible / 2, size: visible }));
    } catch {
      error = t('photo.error_unreadable');
    }
  }
</script>

<div class="scrim" role="presentation" {...closeOnBackdrop(oncancel)}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="{uid}-title" tabindex="-1" onkeydown={onDialogKeydown}>
    <h2 id="{uid}-title">{t('photo.crop_title')}</h2>
    <p class="muted hint" id="{uid}-hint">{t('photo.crop_hint')}</p>
    <button
      type="button"
      class="frame"
      aria-label={t('photo.frame')}
      aria-describedby="{uid}-hint"
      style:width="{frame}px"
      style:height="{frame}px"
      bind:this={frameElement}
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={onPointerUp}
      onpointercancel={onPointerUp}
      onkeydown={onFrameKeydown}
    >
      <img src={image.src} alt="" draggable="false" style:width="{imageWidth * scale}px" style:height="{imageHeight * scale}px" style:left="{left}px" style:top="{top}px" />
    </button>
    <label class="field zoom">{t('photo.zoom')}
      <input type="range" min={minZoom} max={maxZoom} step={zoomStep} value={zoom} oninput={(e) => setZoom(Number(e.currentTarget.value))} />
    </label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="dialog-actions" data-dialog-footer>
      <button class="btn" type="button" onclick={oncancel}>{t('common.cancel')}</button>
      <button class="btn primary" type="button" onclick={save}>{t('photo.save')}</button>
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: var(--scrim);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 60;
    padding: 24px;
  }

  .dialog {
    width: 360px;
    max-width: 100%;
    max-height: 100%;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 24px;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 14px;
    text-align: left;
  }

  .dialog h2 {
    font-size: 20px;
    margin: 0;
  }

  .hint {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
  }

  .frame {
    position: relative;
    align-self: center;
    flex: none;
    overflow: hidden;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: var(--bg);
    box-shadow: 0 0 0 2px var(--line);
    cursor: grab;
    touch-action: none;
    user-select: none;
  }

  .frame:active {
    cursor: grabbing;
  }

  .frame:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 3px;
  }

  .frame img {
    position: absolute;
    max-width: none;
    pointer-events: none;
  }

  .zoom input {
    width: 100%;
    accent-color: var(--accent);
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
