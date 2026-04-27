<script lang="ts">
  import { appStore } from '../store.svelte';
  let { data, id }: { data: { label: string; phaseId: string }; id: string } = $props();
  const isActive = $derived(appStore.currentPhaseId !== null && data.phaseId.startsWith(appStore.currentPhaseId));
</script>
<div class="phase-node" class:active={isActive}>
  <div class="phase-header">{data.label}</div>
</div>
<style>
  .phase-node {
    background: rgba(255,255,255,0.05);
    border: 1px solid rgba(255,255,255,0.15);
    border-radius: 6px;
    padding: 8px;
    height: 100%;
    box-sizing: border-box;
  }
  .phase-node.active {
    border-color: #4ade80;
    background: rgba(74, 222, 128, 0.08);
  }
  .phase-header { font-size: 11px; font-weight: 600; color: #9ca3af; }
</style>
