import { project } from './project.svelte';
import { settings } from './settings.svelte';
import { estimateDuration, type Duration } from './duration';
import type { Id, Script } from './types';

/**
 * Duração estimada de um guião, sempre atualizada. As páginas vêm do Rust (mesmo motor do PDF) e são
 * pedidas pouco depois de o projeto mudar, para não fazer um pedido por cada tecla.
 * Tem de ser criada durante a inicialização de um componente.
 */
export class ScriptDuration {
  pages = $state<number | null>(null);
  #get: () => { id: Id; script: Script } | null;

  constructor(get: () => { id: Id; script: Script } | null) {
    this.#get = get;
    $effect(() => {
      const sc = get();
      void project.snap?.seq; // qualquer alteração ao projeto refaz o pedido
      const pdf = settings.value.pdf; // mudar o papel ou o corpo da letra muda as páginas
      void [pdf.paper, pdf.font_size, pdf.title_page, pdf.page_numbers];
      if (!sc) {
        this.pages = null;
        return;
      }
      const id = sc.id;
      const handle = setTimeout(async () => {
        const r = await project.send<{ pages: number }>({ op: 'page_count', script: id });
        if (r.ok && r.data) this.pages = r.data.pages;
      }, 450);
      return () => clearTimeout(handle);
    });
  }

  value = $derived.by((): Duration | null => {
    const sc = this.#get();
    if (!sc) return null;
    const ks = settings.forKind(sc.script.kind);
    return estimateDuration(sc.script, project.nameOf, { lang: settings.langFor(sc.script.kind), wpm: ks.reading_wpm, pages: this.pages, fps: ks.fps });
  });
}
