<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke, Channel } from '@tauri-apps/api/core';
  import { initAudio, playChime } from './alerts/audio';
  import './alerts/alert.css';
  import Dashboard from './Dashboard.svelte';
  import { snapshot, alertLevel, weeklyAlertLevel, muted } from './store.svelte';

  let displayMode = $state('menubar');
  let prevAlertLevel = $state('normal');
  let prevWeeklyAlertLevel = $state('normal');

  // Chime on alert level transitions (ALRT-04)
  $effect(() => {
    if (alertLevel !== prevAlertLevel) {
      if (alertLevel === 'warning') playChime('amber', muted);
      if (alertLevel === 'critical') playChime('red', muted);
      prevAlertLevel = alertLevel;
    }
  });

  $effect(() => {
    if (weeklyAlertLevel !== prevWeeklyAlertLevel) {
      if (weeklyAlertLevel === 'warning') playChime('amber', muted);
      if (weeklyAlertLevel === 'critical') playChime('red', muted);
      prevWeeklyAlertLevel = weeklyAlertLevel;
    }
  });

  onMount(async () => {
    // initAudio called here — onMount fires after user navigates to window (user gesture)
    initAudio();
    const channel = new Channel();
    channel.onmessage = (snap) => { snapshot = snap; };
    await invoke('subscribe_metrics', { channel });
  });
</script>

<main
  class="hud-root"
  class:alert-80={alertLevel === 'warning'}
  class:alert-90={alertLevel === 'critical'}
  data-mode={displayMode}
>
  <Dashboard />
</main>

<style>
  .hud-root { font-family: system-ui, sans-serif; }
</style>
