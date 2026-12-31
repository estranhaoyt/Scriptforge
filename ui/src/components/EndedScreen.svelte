<script lang="ts">
  import { collab } from '../lib/collab.svelte';
</script>

<main class="launcher">
  <div class="launch-card" role="alert">
    <h1>Sessão terminada</h1>
    <p>{collab.ended}</p>
    <p class="muted">O que escreveste ficou gravado no projeto do anfitrião.</p>
    <button class="btn primary" onclick={() => (location.href = location.pathname)}>Fechar</button>
  </div>
</main>
