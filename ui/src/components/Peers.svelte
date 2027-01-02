<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { collab } from '../lib/collab.svelte';
  import { initials, whereIs } from '../lib/where';

  let { onclick }: { onclick: () => void } = $props();
  const shown = $derived(collab.peers.filter((p) => p.online || !p.me).slice(0, 6));
  const extra = $derived(Math.max(0, collab.peers.filter((p) => p.online || !p.me).length - shown.length));
</script>

{#if collab.sharing || collab.guest}
  <button class="peers" {onclick} aria-label={t('Pessoas no projeto')} title={t('Pessoas no projeto')}>
    {#each shown as p (p.id)}
      <span class="avatar" class:offline={!p.online} class:me={p.me} style:--c={p.color} title={`${p.name}${p.me ? ' ' + t('(tu)') : ''} · ${whereIs(p)}`}>{initials(p.name)}</span>
    {/each}
    {#if extra}<span class="avatar more">+{extra}</span>{/if}
  </button>
{/if}
