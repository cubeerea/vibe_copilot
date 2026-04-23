<script lang="ts">
  let { phaseId, phaseName }: { phaseId: string | null; phaseName: string | null } = $props();
</script>

<div class="panel phase-label">
  <div class="label">Phase</div>
  <div class="value">{phaseName ?? 'No active phase'}</div>
</div>

<style>
  .panel { margin-bottom: 8px; }
  .label { font-size: 11px; color: #999; }
  .value { font-size: 12px; color: #e5e7eb; font-weight: 500; }
</style>
