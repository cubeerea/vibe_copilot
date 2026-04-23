<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { SvelteFlow, Background } from '@xyflow/svelte';
  import '@xyflow/svelte/dist/style.css';
  import PhaseNode from './PhaseNode.svelte';
  import ArtifactNode from './ArtifactNode.svelte';
  import ArtifactViewer from './ArtifactViewer.svelte';

  const nodeTypes = { phaseGroup: PhaseNode, artifact: ArtifactNode };

  let nodes = $state<any[]>([]);
  let edges = $state<any[]>([]);
  let viewerContent = $state<string | null>(null);
  let viewerFilename = $state<string>('');

  onMount(async () => {
    // get_planning_dir resolves the project .planning dir using VIBE_PLANNING_DIR
    // env var or walk-up search from CWD — reliable in both dev and app bundle.
    const planningDir = await invoke<string>('get_planning_dir').catch(() => '');
    if (!planningDir) return;
    const graph = await invoke<{ nodes: any[]; edges: any[] }>('build_graph', { planningDir });
    nodes = graph.nodes;
    edges = graph.edges;
  });

  async function handleNodeClick(event: CustomEvent) {
    const node = event.detail?.node;
    if (!node || node.type !== 'artifact') return;
    const path = node.data?.path;
    if (!path) return;
    try {
      const content = await invoke<string>('read_artifact_file', { path });
      viewerContent = content;
      viewerFilename = node.data.label;
    } catch (e) {
      viewerContent = `Error loading file: ${e}`;
      viewerFilename = node.data?.label ?? 'unknown';
    }
  }
</script>

<div class="memory-graph-panel">
  <div class="panel-header">Memory Graph</div>
  <div class="graph-container">
    <SvelteFlow {nodes} {edges} {nodeTypes} on:nodeclick={handleNodeClick} fitView>
      <Background />
    </SvelteFlow>
  </div>
  {#if viewerContent !== null}
    <ArtifactViewer
      content={viewerContent}
      filename={viewerFilename}
      onClose={() => { viewerContent = null; }}
    />
  {/if}
</div>

<style>
  .memory-graph-panel { display: flex; flex-direction: column; height: 400px; }
  .panel-header { font-size: 12px; font-weight: 600; padding: 8px; border-bottom: 1px solid #333; }
  .graph-container { flex: 1; }
</style>
