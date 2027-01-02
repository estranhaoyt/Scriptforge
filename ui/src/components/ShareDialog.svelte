<script lang="ts">
  import { translated } from '../lib/labels';
  import { t } from '../lib/i18n.svelte';
  import { collab } from '../lib/collab.svelte';
  import { host } from '../lib/host.svelte';
  import { project } from '../lib/project.svelte';
  import { initials, whereIs } from '../lib/where';
  import type { Role } from '../lib/types';

  const NAME_KEY = 'sf_owner_name';
  let name = $state('');
  try {
    name = localStorage.getItem(NAME_KEY) ?? '';
  } catch {
    /* sem armazenamento */
  }
  let addr = $state<string | undefined>(undefined);
  let copied = $state<string | null>(null);
  let working = $state(false);
  let confirmStop = $state(false);

  const owner = $derived(!collab.guest);
  const addrs = $derived(collab.net?.addrs ?? []);
  const link = (token: string) => collab.linkFor(token, addr ?? addrs[0]);
  const roleLabel = translated({ owner: 'Anfitrião', editor: 'Edita', viewer: 'Só lê' }) as Record<Role, string>;

  async function start(e: Event) {
    e.preventDefault();
    working = true;
    try {
      localStorage.setItem(NAME_KEY, name.trim());
    } catch {
      /* ignorar */
    }
    await collab.shareStart(name.trim());
    working = false;
  }
  async function copy(token: string, label: string) {
    const text = link(token);
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      // sem permissão para a área de transferência: seleciona-se o texto para copiar à mão
      const el = document.querySelector<HTMLInputElement>(`input[data-link="${label}"]`);
      el?.select();
    }
    copied = label;
    setTimeout(() => (copied = null), 2000);
  }
  async function stop() {
    working = true;
    await collab.shareStop();
    working = false;
    confirmStop = false;
  }
  const close = () => (host.sharePanel = false);
  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') close();
  }
</script>

<svelte:window onkeydown={key} />

<div class="search-backdrop" role="presentation" onclick={close}>
  <div class="import-box share-box" role="dialog" aria-label={t('Partilhar')} tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <header class="import-head">
      <h2>{owner ? t('Partilhar') : t('Pessoas no projeto')}</h2>
      <button class="btn ghost-solid" aria-label={t('Fechar')} onclick={close}>✕</button>
    </header>

    {#if owner && !collab.sharing}
      <form onsubmit={start} class="stack">
        <p>{t('Quem tiver a ligação escreve contigo, ao mesmo tempo. Vês as alterações dos outros enquanto acontecem, e cada pessoa desfaz só o que fez.')}</p>
        <label class="stack">
          <span class="muted">{t('O teu nome')}</span>
          <input bind:value={name} maxlength="32" placeholder={t('Como os outros te vão ver')} />
        </label>
        <button class="btn primary" type="submit" disabled={working}>{working ? t('A abrir…') : t('Começar a partilhar')}</button>
        <p class="muted small-print">
          {t('Funciona na mesma rede (Wi-Fi ou cabo) ou por VPN. A ligação não é cifrada, por isso não a uses na internet aberta. Na primeira vez o Windows pergunta se deixas a app comunicar na rede: aceita para redes privadas.')}
        </p>
      </form>
    {:else}
      {#if owner}
        {#if addrs.length > 1}
          <label class="stack">
            <span class="muted">{t('Endereço desta máquina')}</span>
            <select bind:value={addr}>
              {#each addrs as a}<option value={a}>{a}</option>{/each}
            </select>
          </label>
        {:else if addrs.length === 0}
          <p class="import-warn">{t('Não consegui descobrir o endereço desta máquina na rede. Troca o endereço na ligação pelo que aparece nas definições de rede.')}</p>
        {/if}

        <h3>{t('Ligações de convite')}</h3>
        {#each collab.invites as inv}
          <div class="invite">
            <span class="role-tag" class:viewer={inv.role === 'viewer'}>{inv.role === 'viewer' ? t('Só lê') : t('Edita')}</span>
            <input readonly value={link(inv.token)} data-link={inv.role} aria-label={inv.role === 'viewer' ? t('Ligação para leitores') : t('Ligação para editores')} onfocus={(e) => e.currentTarget.select()} />
            <button class="btn small" onclick={() => copy(inv.token, inv.role)}>{copied === inv.role ? t('Copiado') : t('Copiar')}</button>
          </div>
        {/each}
        <p class="muted small-print">{t('Quem recebe a ligação entra com o nome que escolher. Podes remover alguém a qualquer momento.')}</p>
      {/if}

      <h3>{t('Pessoas ({n})', { n: collab.peers.length })}</h3>
      <ul class="people">
        {#each collab.peers as p (p.id)}
          <li>
            <span class="avatar" class:offline={!p.online} style:--c={p.color}>{initials(p.name)}</span>
            <span class="who">
              <strong>{p.name}{p.me ? ' (tu)' : ''}</strong>
              <span class="muted">{roleLabel[p.role]} · {whereIs(p)}</span>
            </span>
            {#if owner && p.role !== 'owner'}
              <select aria-label={t('Função de {name}', { name: p.name })} value={p.role} onchange={(e) => collab.setRole(p.id, e.currentTarget.value as Role)}>
                <option value="editor">{t('Edita')}</option>
                <option value="viewer">{t('Só lê')}</option>
              </select>
              <button class="btn small danger-ghost" onclick={() => collab.kick(p.id)}>{t('Remover')}</button>
            {/if}
          </li>
        {/each}
      </ul>

      {#if owner}
        <footer class="import-foot share-foot">
          <button class="btn" onclick={() => collab.regenerate()} title={t('As ligações antigas deixam de funcionar; quem já entrou continua')}>{t('Gerar novas ligações')}</button>
          {#if confirmStop}
            <span class="muted">{t('Todos são desligados.')}</span>
            <button class="btn danger-ghost" onclick={stop} disabled={working}>{t('Parar mesmo')}</button>
            <button class="btn" onclick={() => (confirmStop = false)}>{t('Cancelar')}</button>
          {:else}
            <button class="btn danger-ghost" onclick={() => (confirmStop = true)}>{t('Parar de partilhar')}</button>
          {/if}
        </footer>
      {:else}
        <footer class="import-foot"><button class="btn" onclick={() => host.leave()}>{t('Sair do projeto')}</button></footer>
      {/if}
    {/if}
    {#if project.error}<p class="import-warn" role="alert">{project.error}</p>{/if}
  </div>
</div>
