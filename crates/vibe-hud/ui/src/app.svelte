<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke, Channel } from '@tauri-apps/api/core';
  import type { SessionSnapshot } from './types';
  import { initAudio, playChime } from './alerts/audio';
  import './alerts/alert.css';
  import Dashboard from './Dashboard.svelte';
  import { appStore } from './store.svelte';

  let displayMode = $state('menubar');
  let prevAlertLevel = $state('normal');
  let prevWeeklyAlertLevel = $state('normal');

  // Chime on alert level transitions (ALRT-04)
  $effect(() => {
    if (appStore.alertLevel !== prevAlertLevel) {
      if (appStore.alertLevel === 'warning') playChime('amber', appStore.muted);
      if (appStore.alertLevel === 'critical') playChime('red', appStore.muted);
      prevAlertLevel = appStore.alertLevel;
    }
  });

  $effect(() => {
    if (appStore.weeklyAlertLevel !== prevWeeklyAlertLevel) {
      if (appStore.weeklyAlertLevel === 'warning') playChime('amber', appStore.muted);
      if (appStore.weeklyAlertLevel === 'critical') playChime('red', appStore.muted);
      prevWeeklyAlertLevel = appStore.weeklyAlertLevel;
    }
  });

  onMount(async () => {
    // initAudio called here — onMount fires after user navigates to window (user gesture)
    initAudio();
    const channel = new Channel<SessionSnapshot>();
    channel.onmessage = (snap) => { appStore.snapshot = snap; };
    await invoke('subscribe_metrics', { channel });
  });
</script>

<main
  class="hud-root"
  class:alert-80={appStore.alertLevel === 'warning'}
  class:alert-90={appStore.alertLevel === 'critical'}
  data-mode={displayMode}
>
  <Dashboard />
</main>

<style>
  .hud-root {
    font-family: system-ui, sans-serif;
    background: #111827;
    color: #e5e7eb;
    height: 100vh;
    overflow-y: auto;
    border-radius: 8px;
  }
</style>
