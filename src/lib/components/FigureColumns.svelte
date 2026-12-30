<script lang="ts">
  let {
    lead = 1,
    months,
    month = undefined,
    summary = undefined,
    summaries = 2,
    trailing = 0,
  }: { lead?: number; months: number; month?: string; summary?: string; summaries?: number; trailing?: number } = $props();
</script>

<colgroup>
  <col class="lead-col" />
  {#each { length: lead - 1 }, i (i)}<col />{/each}
  {#each { length: months }, i (i)}<col style:width={month} />{/each}
  {#each { length: summaries }, i (i)}<col style:width={summary} />{/each}
  {#each { length: trailing }, i (i)}<col />{/each}
</colgroup>
