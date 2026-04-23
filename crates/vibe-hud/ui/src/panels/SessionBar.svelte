<script lang="ts">
  let { pct }: { pct: number | null } = $props();
  const label = $derived(pct !== null ? `${Math.round(pct)}%` : '–');
  const width = $derived(pct !== null ? `${Math.min(pct, 100)}%` : '0%');
</script>

<div class="panel session-bar">
  <div class="label">Session <span class="value">{label}</span></div>
  <div class="bar-track"><div class="bar-fill" style="width: {width}"></div></div>
</div>

<style>
  .panel { margin-bottom: 8px; }
  .bar-track { background: #333; border-radius: 3px; height: 6px; }
  .bar-fill { background: #4ade80; height: 100%; border-radius: 3px; transition: width 0.5s; }
</style>
