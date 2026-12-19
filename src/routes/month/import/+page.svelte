<script lang="ts">
  import { goto } from '$app/navigation';
  import BankImport from '$lib/components/BankImport.svelte';
</script>

<BankImport onclose={() => goto('/month')} />
