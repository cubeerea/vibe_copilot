<script lang="ts">
  import type { ActiveTool } from '../types';
  let { tool }: { tool: ActiveTool | null } = $props();
</script>

<div class="panel tool-inflight">
  <div class="label">Tool</div>
  <div class="value">{tool?.name ?? '—'}</div>
</div>

<style>
  .panel { margin-bottom: 8px; }
  .label { font-size: 11px; color: #999; }
  .value { font-size: 12px; color: #e5e7eb; font-style: italic; }
</style>
