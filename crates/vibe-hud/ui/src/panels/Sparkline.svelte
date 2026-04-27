<script lang="ts">
  import { Sparkline as SparklineLib } from 'sparkline-svelte';
  let { values, label }: { values: number[]; label: string } = $props();
</script>

<div class="panel sparkline">
  <div class="label">{label}</div>
  <SparklineLib data={values} />
</div>

<style>
  .panel { margin-bottom: 8px; }
  .label { font-size: 11px; color: #999; margin-bottom: 2px; }
</style>
