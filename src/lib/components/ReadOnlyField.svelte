<script lang="ts">
  let { label, value, labelHidden = false, amount = false }: { label: string; value: string; labelHidden?: boolean; amount?: boolean } = $props();
</script>

<label class="field" title={value}>
  {#if !labelHidden}{label}{/if}
  <textarea class="input" class:num={amount} aria-label={labelHidden ? label : undefined} {value} rows="1" readonly></textarea>
</label>

<style>
  .field {
    min-width: 0;
  }

  textarea {
    field-sizing: content;
    display: block;
    height: auto;
    min-height: 40px;
    max-height: 100px;
    padding: 9px 12px;
    resize: none;
    overflow-y: auto;
    scrollbar-width: thin;
    overflow-wrap: anywhere;
    line-height: 20px;
    background: var(--surface-2);
  }

  textarea.num {
    padding: 9px 8px;
    text-align: right;
  }
</style>
