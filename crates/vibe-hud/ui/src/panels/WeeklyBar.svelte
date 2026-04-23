<script lang="ts">
  let { pct, alertLevel = 'normal' }: { pct: number | null; alertLevel?: string } = $props();
  const label = $derived(pct !== null ? `${Math.round(pct)}%` : '–');
  const width = $derived(pct !== null ? `${Math.min(pct, 100)}%` : '0%');
</script>

<div class="panel weekly-bar" class:alert-80={alertLevel === 'warning'} class:alert-90={alertLevel === 'critical'}>
  <div class="label">Weekly <span class="value">{label}</span></div>
  <div class="bar-track"><div class="bar-fill" style="width: {width}"></div></div>
</div>

<style>
  .panel { margin-bottom: 8px; }
  .bar-track { background: #333; border-radius: 3px; height: 6px; }
  .bar-fill { background: #60a5fa; height: 100%; border-radius: 3px; transition: width 0.5s; }
</style>
