<script lang="ts">
  let { content, filename, onClose }: {
    content: string;
    filename: string;
    onClose: () => void;
  } = $props();
</script>
<div class="viewer">
  <div class="viewer-header">
    <span>{filename}</span>
    <button onclick={onClose}>&#x2715;</button>
  </div>
  <pre class="viewer-content">{content}</pre>
</div>
<style>
  .viewer {
    position: fixed; right: 0; top: 0; bottom: 0;
    width: 400px; background: #1a1a1a;
    border-left: 1px solid #333;
    overflow: hidden; display: flex; flex-direction: column;
    z-index: 100;
  }
  .viewer-header {
    display: flex; justify-content: space-between; align-items: center;
    padding: 8px 12px; border-bottom: 1px solid #333;
  }
  .viewer-content {
    flex: 1; overflow-y: auto; padding: 12px;
    font-size: 12px; line-height: 1.5;
    white-space: pre-wrap; word-break: break-word;
    margin: 0;
  }
</style>
