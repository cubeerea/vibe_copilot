<script lang="ts">
  // Display mode: 'menubar' | 'sidebar' | 'overlay'
  let displayMode = $state('menubar');
</script>

<main class="hud-root" data-mode={displayMode}>
  <!-- Dashboard panels rendered here in Plan 04 -->
  <slot />
</main>

<style>
  .hud-root { font-family: system-ui, sans-serif; }
</style>
