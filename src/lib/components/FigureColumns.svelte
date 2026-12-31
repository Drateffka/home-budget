<script lang="ts">
  let { lead = 1, months }: { lead?: number; months: number } = $props();
</script>

<colgroup>
  <col class="lead-col" />
  {#each { length: lead - 1 + months + 2 }, i (i)}<col />{/each}
</colgroup>
