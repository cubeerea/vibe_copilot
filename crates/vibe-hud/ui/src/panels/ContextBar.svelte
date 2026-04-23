<script lang="ts">
  let { pct, contextInfoBadge }: { pct: number; contextInfoBadge: boolean } = $props();
</script>

<div class="panel context-bar">
  <div class="label">
    Context {Math.round(pct)}%
    {#if contextInfoBadge}
      <span class="info-badge" title="Context window is over 50% — consider next phase boundary">●</span>
    {/if}
  </div>
  <div class="bar-track"><div class="bar-fill" style="width: {Math.min(pct, 100)}%"></div></div>
</div>

<style>
  .panel { margin-bottom: 8px; }
  .bar-track { background: #333; border-radius: 3px; height: 6px; }
  .bar-fill { background: #a78bfa; height: 100%; border-radius: 3px; transition: width 0.5s; }
  .info-badge { color: #fbbf24; font-size: 10px; }
</style>
