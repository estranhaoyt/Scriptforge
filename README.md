# ScriptForge (nome provisório)

Aplicação de escrita de guiões, offline primeiro, modular de raiz. Arquitetura no documento "Arquitetura da aplicação de guiões".

## Estado: Fase 4 concluída

| Parte | O que faz |
|---|---|
| `crates/domain` | Entidades, IDs, comandos, invariantes, perfis de guião, backlinks. Sem I/O. |
| `crates/store` | Estado único, transações, undo/redo, eventos. Define a porta de persistência. |
| `crates/persist-fs` | Projeto em pasta: JSON por entidade, escrita atómica, imagens por SHA-256. |
| `crates/fountain` | Exportação Fountain (filme e série). |
| `crates/app-core` | `Session` (um projeto) e `Host` (criar, abrir, fechar e lembrar projetos). API JSON única. |
| `crates/dev-server` | Mesma API por HTTP (127.0.0.1) para desenvolver e testar a interface num browser. |
| `ui/` | Svelte 5 + TipTap: lançador de projetos, editor contínuo, personagens, galeria, tutorial. |
| `src-tauri/` | Shell desktop Tauri 2 (expõe `api`, o diálogo de pastas e serve as imagens). |
| `e2e/` | Testes de ponta a ponta com Playwright. |

## O que já funciona
- Vários projetos: lista, criar, abrir pasta, voltar à lista (← Projetos). O último reabre sozinho.
- Editor contínuo com todas as cenas; Tab muda o tipo, Enter segue a convenção do tipo de guião.
- Cada tipo de guião tem os seus nomes: BD (Vinheta, Personagem, Fala, Pensamento, Legenda, Onomatopeia), vídeo (Imagem, Quem fala, Fala, Voz off, Texto no ecrã...), teatro, rádio, dobragem, filme e série.
- Ctrl+Z / Ctrl+Shift+Z: histórico único para texto e projeto, em passos pequenos (escrever e apagar são ações separadas).
- `@nome` menciona uma personagem (cria-a se não existir). A menção guarda só o ID.
- Personagens com descrição, arco e galeria; "Aparece em"; lixo com desfazer.
- Locais (com galeria) e Notas, usados como as personagens: `@` no guião cria/menciona locais (cor própria), "Aparece em" mostra cenas e mapas.
- Mapa mental (SVG): põe personagens, locais e notas existentes ou ideias soltas; liga com setas e legendas; promove uma ideia a personagem, local ou nota. Nomes e imagens vêm das fichas.
- Guiões podem ser renomeados e movidos para o lixo. O separador Lixo restaura ou apaga para sempre; as referências ficam "em falta" até restaurares.
- Mapa mental também com toque (arrastar com o dedo, pinça para zoom, duplo toque para criar), grupos de nós (mover, redimensionar, mudar o nome; mover o grupo leva os nós de dentro) e ligações com ou sem seta.
- Etiquetas em personagens, locais e notas: filtram as listas e entram na pesquisa.
- Ctrl+K: pesquisa global por nome, etiqueta e texto do guião; Enter abre o resultado.
- Quadro de cenas: cartões e linha do tempo, reordenar por arrastar (um passo de histórico), destacar onde aparece uma personagem ou local.
- Apresentações e moodboards: slides com fichas, imagens e texto; disposições Título, Grelha e Destaque; modo apresentar (setas, Esc). Os slides apontam para as fichas por ID, por isso acompanham as mudanças; "Aparece em" mostra as apresentações.
- Estatísticas calculadas a partir do estado: quem fala mais, onde se passa a ação, palavras e tempo estimado.
- Importar (botão **Importar** na barra de cima, ou **Importar ficheiro…** no lançador, que cria um projeto novo):
  - **Starc** (`.starc`): guiões de filme/série, BD, rádio e teatro, personagens e locais (com descrição e fotos, que vão para as galerias) e notas. Mapas mentais, galerias, apresentações e mundos do Starc não são importados (o diálogo avisa).
  - **Fountain** (`.fountain`) e **texto** (`.txt`, UTF-8 ou Windows-1252).
  - Os nomes nos diálogos e os locais dos cabeçalhos ligam-se às fichas **por ID**; se já existir uma «Maria», é reutilizada. Tudo entra numa só transação: um Desfazer reverte a importação inteira.
- Exportar **PDF** (A4, Courier, acentos, folha de rosto, numeração) e `.fountain`.
- Tutorial interativo no primeiro arranque.

## Correr
```
cargo test --workspace
cd ui && npm install && npm run build && cd ..
cargo run -p dev-server -- --root ./projetos --static ui/dist     # http://127.0.0.1:8787
node e2e/e2e3.js     # projetos, rótulos, escrita, undo (porta 8788, --root vazio)
node e2e/e2e4.js     # fase 2: locais, notas, mapa mental, lixo (porta 8789, projeto novo)
node e2e/e2e5.js     # mapa mental: toque, grupos, setas opcionais (porta 8790, projeto novo)
node e2e/e2e6.js     # fase 3: etiquetas, Ctrl+K, quadro, estatísticas, apresentações (porta 8791, projeto novo)
node e2e/e2e7.js     # fase 4: importar Starc/Fountain/txt, PDF (porta 8792, `--root` novo; correr com LC_ALL=C.UTF-8)
node e2e/tour.js     # tutorial (porta 8787, projeto novo)
cd src-tauri && cargo install tauri-cli --version "^2" && cargo tauri dev
```
Os projetos novos do desktop ficam em Documentos/ScriptForge (`SCRIPTFORGE_ROOT` muda a pasta).

## Compilar no GitHub (Windows)
Faz push do repositório para o GitHub. Em **Actions → Build Windows → Run workflow**. O workflow compila a interface e depois corre `tauri build`; no fim descarrega o instalador `.exe`/`.msi` em Artifacts.

## Limites conhecidos
- O diálogo nativo de "Abrir pasta…" abre no desktop, mas só foi verificado até à janela (sem sessão gráfica completa); se falhar, o lançador mostra um campo para colar o caminho.
- Mapa mental: sem undo separado para o zoom/posição da vista; sem agrupar por seleção múltipla.
- O importador de Starc foi escrito a partir do código-fonte do Starc 0.8 e testado com um projeto sintético que segue esse formato; ainda **não foi testado com um `.starc` real**. Se algo vier errado, envia o ficheiro.
- PDF: só Courier e sem folha de rosto configurável; o layout é o mesmo para todos os tipos de guião (indentação por tipo de bloco).
- Campos próprios de cada perfil (timecode, sílabas por segundo), exportação para Final Draft/FDX e sincronização cloud ainda não existem.
