<script lang="ts">
  import { onMount } from 'svelte';
  import { LazyStore } from '@tauri-apps/plugin-store';

  let { costUsd, visible }: { costUsd: number | null; visible: boolean } = $props();
  const formatted = $derived(costUsd !== null ? `$${costUsd.toFixed(2)}` : '$0.00');

  let alertUsd80 = $state<number>(5.0);
  let alertUsd90 = $state<number>(10.0);

  const store = new LazyStore('settings.json');

  // Load saved thresholds on mount
  onMount(async () => {
    alertUsd80 = (await store.get<number>('cost_alert_usd_80')) ?? 5.0;
    alertUsd90 = (await store.get<number>('cost_alert_usd_90')) ?? 10.0;
  });

  async function saveThresholds() {
    await store.set('cost_alert_usd_80', alertUsd80);
    await store.set('cost_alert_usd_90', alertUsd90);
    await store.save();
  }
</script>

{#if visible}
  <div class="panel cost-panel">
    <div class="label">Cost <span class="value">{formatted}</span></div>
    <div class="thresholds">
      <label>Alert at $<input type="number" step="0.5" bind:value={alertUsd80} onchange={saveThresholds} /></label>
      <label>Critical at $<input type="number" step="0.5" bind:value={alertUsd90} onchange={saveThresholds} /></label>
    </div>
  </div>
{/if}

<style>
  .panel { margin-bottom: 8px; }
  .label { font-size: 11px; color: #999; }
  .value { font-size: 13px; color: #34d399; font-weight: 600; }
  .thresholds { margin-top: 4px; font-size: 10px; color: #666; display: flex; gap: 8px; }
  .thresholds input { width: 50px; background: #222; border: 1px solid #444; color: #ccc; border-radius: 3px; padding: 2px 4px; }
</style>
