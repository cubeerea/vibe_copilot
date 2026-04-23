<script lang="ts">
  let { costUsd, visible }: { costUsd: number | null; visible: boolean } = $props();
  const formatted = $derived(costUsd !== null ? `$${costUsd.toFixed(2)}` : '$0.00');
</script>

{#if visible}
  <div class="panel cost-panel">
    <div class="label">Cost</div>
    <div class="value">{formatted}</div>
  </div>
{/if}

<style>
  .panel { margin-bottom: 8px; }
  .label { font-size: 11px; color: #999; }
  .value { font-size: 13px; color: #34d399; font-weight: 600; }
</style>
