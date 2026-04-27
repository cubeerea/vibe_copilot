<script lang="ts">
  import { onMount } from 'svelte';
  import { LazyStore } from '@tauri-apps/plugin-store';
  import { appStore } from './store.svelte';
  import SessionBar from './panels/SessionBar.svelte';
  import WeeklyBar from './panels/WeeklyBar.svelte';
  import ContextBar from './panels/ContextBar.svelte';
  import Sparkline from './panels/Sparkline.svelte';
  import PhaseLabel from './panels/PhaseLabel.svelte';
  import ToolInFlight from './panels/ToolInFlight.svelte';
  import CostPanel from './panels/CostPanel.svelte';
  import MemoryGraph from './graph/MemoryGraph.svelte';

  let apiMode = $state(false);
  let tokensHistory = $state<number[]>([]);

  onMount(async () => {
    const store = new LazyStore('settings.json');
    apiMode = (await store.get<boolean>('api_mode')) ?? false;
  });

  $effect(() => {
    if (appStore.snapshot) {
      // Append to rolling sparkline buffer (keep last 60 values)
      tokensHistory = [...tokensHistory, appStore.tokensPm].slice(-60);
    }
  });
</script>

<div class="dashboard">
  <div class="drag-handle" data-tauri-drag-region>
    <span class="grip" data-tauri-drag-region>⠿</span>
  </div>
  <SessionBar pct={appStore.sessionPct} />
  <WeeklyBar pct={appStore.weeklyPct} alertLevel={appStore.weeklyAlertLevel} />
  <ContextBar pct={appStore.contextPct} contextInfoBadge={appStore.contextInfoBadge} />
  <Sparkline values={tokensHistory} label="Tokens/min" />
  <PhaseLabel
    phaseId={appStore.snapshot?.metrics.current_phase_id ?? null}
    phaseName={appStore.snapshot?.metrics.current_phase_name ?? null}
  />
  <ToolInFlight tool={appStore.snapshot?.metrics.active_tool ?? null} />
  <CostPanel costUsd={appStore.costUsd} visible={apiMode} />
  <MemoryGraph />
</div>

<style>
  .dashboard { padding: 12px; display: flex; flex-direction: column; gap: 4px; }

  .drag-handle {
    display: flex;
    justify-content: center;
    align-items: center;
    height: 20px;
    margin: -4px -12px 4px;
    cursor: grab;
    user-select: none;
  }
  .drag-handle:active { cursor: grabbing; }

  .grip {
    font-size: 16px;
    color: #4b5563;
    line-height: 1;
    pointer-events: none;
  }
  .drag-handle:hover .grip { color: #9ca3af; }
</style>
