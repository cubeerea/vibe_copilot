<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke, Channel } from '@tauri-apps/api/core';
  import Dashboard from './Dashboard.svelte';
  import { snapshot } from './store.svelte';

  let displayMode = $state('menubar');

  // Start metrics streaming on mount
  onMount(async () => {
    const channel = new Channel();
    channel.onmessage = (snap) => { snapshot = snap; };
    await invoke('subscribe_metrics', { channel });
  });
</script>

<main class="hud-root" data-mode={displayMode}>
  <Dashboard />
</main>

<style>
  .hud-root { font-family: system-ui, sans-serif; }
</style>
