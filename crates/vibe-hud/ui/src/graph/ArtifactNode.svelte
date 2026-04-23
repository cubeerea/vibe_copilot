<script lang="ts">
  let { data }: { data: { path: string; label: string } } = $props();
</script>
<div class="artifact-node" title={data.path}>
  {data.label}
</div>
<style>
  .artifact-node {
    background: rgba(255,255,255,0.1);
    border: 1px solid rgba(255,255,255,0.2);
    border-radius: 3px;
    padding: 2px 6px;
    font-size: 10px;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 260px;
  }
</style>
