<script lang="ts">
  import { project } from '../lib/project.svelte';
</script>

<div class="toasts" aria-live="polite">
  {#if project.error}
    <div class="toast error" role="alert">
      <span>{project.error}</span>
      <button class="btn small" onclick={() => (project.error = null)}>Fechar</button>
    </div>
  {/if}
  {#if project.notice}
    <div class="toast">
      <span>{project.notice.text}</span>
      {#if project.notice.undo}
        <button class="btn small" onclick={() => { project.notice = null; project.undo(); }}>Desfazer</button>
      {/if}
    </div>
  {/if}
</div>
