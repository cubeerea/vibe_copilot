<script lang="ts">
  import { onMount } from 'svelte';
  import { LazyStore } from '@tauri-apps/plugin-store';
  import { snapshot, sessionPct, weeklyPct, contextPct, tokensPm, costUsd, contextInfoBadge, weeklyAlertLevel } from './store.svelte';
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
    if (snapshot) {
      // Append to rolling sparkline buffer (keep last 60 values)
      tokensHistory = [...tokensHistory, tokensPm].slice(-60);
    }
  });
</script>

<div class="dashboard">
  <SessionBar pct={sessionPct} />
  <WeeklyBar pct={weeklyPct} alertLevel={weeklyAlertLevel} />
  <ContextBar pct={contextPct} {contextInfoBadge} />
  <Sparkline values={tokensHistory} label="Tokens/min" />
  <PhaseLabel
    phaseId={snapshot?.metrics.current_phase_id ?? null}
    phaseName={snapshot?.metrics.current_phase_name ?? null}
  />
  <ToolInFlight tool={snapshot?.metrics.active_tool ?? null} />
  <CostPanel costUsd={costUsd} visible={apiMode} />
  <MemoryGraph />
</div>

<style>
  .dashboard { padding: 12px; display: flex; flex-direction: column; gap: 4px; }
</style>
