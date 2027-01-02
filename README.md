# ScriptForge (nome provisório)

Aplicação de escrita de guiões, offline primeiro, modular de raiz. Arquitetura no documento "Arquitetura da aplicação de guiões".

## Estado: Fase 5b concluída (definições, campos por tipo, Final Draft, interface em inglês); falta a cloud (Fase 6)

| Parte | O que faz |
|---|---|
| `crates/domain` | Entidades, IDs, comandos, invariantes, perfis de guião, backlinks. Sem I/O. |
| `crates/store` | Estado único, transações, undo/redo, eventos. Define a porta de persistência. |
| `crates/persist-fs` | Projeto em pasta: JSON por entidade, escrita atómica, imagens por SHA-256. |
| `crates/fountain` | Exportação Fountain (filme e série). |
| `crates/fdx` | Exportação Final Draft (`.fdx`: filme, série e teatro). A importação está em `crates/importers`. |
| `crates/pdf-export` | PDF configurável (papel, tamanho da letra, folha de rosto, numeração). |
| `crates/app-core` | `Session` (um projeto) e `Host` (criar, abrir, fechar e lembrar projetos). API JSON única. |
| `crates/collab-server` | Servidor HTTP da partilha: convites, chaves por pessoa, papéis (dono, editor, leitor), cabeçalhos de segurança. |
| `scripts/` | `set-version.mjs` (versão da tag) e `make-latest-json.mjs` (o ficheiro que a app lê para se atualizar). |
| `crates/dev-server` | Mesma API por HTTP para desenvolver e testar a interface num browser (`--share` abre-a à rede). |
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
- Exportar **PDF** (A4 ou Letter, Courier, acentos, folha de rosto, numeração, tamanho da letra 8 a 16), `.fountain` e **Final Draft** (`.fdx`, só filme, série e teatro). Importar `.fdx` também.
- **Definições** (botão na barra de cima e no lançador), guardadas fora do projeto e válidas para todos:
  - **Geral:** língua da interface (português ou inglês), língua do guião (conta as sílabas da dobragem e estima a duração), tipo de guião sugerido ao criar, procurar atualizações ao abrir.
  - **Por tipo de guião:** língua própria, palavras por minuto, nome de cada bloco, que blocos entram no Tab, timecode e fotogramas por segundo, limite de sílabas por segundo e, na BD, vinhetas por página (a página que passa do limite fica assinalada na lista).
  - **PDF:** papel, tamanho da letra, folha de rosto e números de página; também mudam a contagem de páginas e a duração estimada.
- **Timecode por bloco** (quando ligado no tipo de guião): início e fim de cada fala, com as sílabas por segundo calculadas e um aviso acima do limite. Entra na duração estimada.
- **Interface em inglês:** todo o texto dos ecrãs, do tutorial, dos nomes dos tipos de bloco e das unidades (Cena/Scene, Página/Page...). Os nomes das fichas e o texto do guião são teus e não se traduzem. As mensagens de erro que vêm do motor em Rust continuam em português.
- Tutorial interativo no primeiro arranque.
- **Duração estimada** do guião (barra de cima, Quadro e Estatísticas): combina páginas, palavras, caracteres, sílabas e timecodes, com pesos por tipo de guião.
- **Editar em conjunto, em tempo real:** botão **Partilhar**. Cria convites de editor ou leitor (um link por pessoa, até 16 pessoas); cada pessoa vê quem está em que bloco, e as edições fundem-se sem perder texto (fusão a três vias, histórico de desfazer por pessoa). O dono pode expulsar pessoas e parar a partilha.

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
node e2e/e2e8.js     # fase 5: três browsers a editar em conjunto (porta 8793, `--root` novo)
node e2e/e2e9.js     # atualizações: shell Tauri simulado (porta 8794, projeto novo)
node e2e/e2e10.js    # definições, timecode, PDF das definições, Final Draft (porta 8795, projeto novo)
node e2e/e2e11.js    # interface em inglês e aviso de vinhetas (porta 8797, projeto novo)
node e2e/unit-i18n.mjs     # todas as chaves de tradução existem em inglês e não sobra texto solto
node e2e/unit-release.mjs  # scripts de release (versão da tag, latest.json)
node e2e/tour.js     # tutorial (porta 8787, projeto novo)
e2e/run-all.sh       # corre tudo, cada teste com servidor novo
cd src-tauri && cargo install tauri-cli --version "^2" && cargo tauri dev
```
Os projetos novos do desktop ficam em Documentos/ScriptForge (`SCRIPTFORGE_ROOT` muda a pasta).

## Atualizações pelo GitHub
No desktop, a app procura versões novas no GitHub ao abrir (desligável com a definição `auto_check_updates`) e só instala quando confirmas. Cada versão sai de uma tag `v1.2.3` e é assinada. Passos para a preparar (chaves, segredos, publicar): [UPDATES.md](UPDATES.md).

## Partilhar para editar em conjunto
No desktop: **Partilhar → Começar a partilhar**, e envia o link de cada pessoa. A outra pessoa abre-o no browser, sem instalar nada.
- A ligação é **HTTP sem cifra**: usa-a numa rede de confiança ou por VPN (Tailscale, ZeroTier...). Não a exponhas à internet.
- O Windows pede para permitir a rede na primeira vez; tem de ser aceite para as outras pessoas se ligarem.
- Só quem tem o link entra; o dono pode revogar. Parar a partilha ou mudar de projeto invalida todas as chaves.
- No dev-server: `cargo run -p dev-server -- --root ./projetos --static ui/dist --share`.

## Compilar no GitHub (Windows)
Faz push do repositório para o GitHub. Em **Actions → Build Windows → Run workflow**. O workflow compila a interface e depois corre `tauri build`; no fim descarrega o instalador `.exe`/`.msi` em Artifacts.

## Limites conhecidos
- O diálogo nativo de "Abrir pasta…" abre no desktop, mas só foi verificado até à janela (sem sessão gráfica completa); se falhar, o lançador mostra um campo para colar o caminho.
- Mapa mental: sem undo separado para o zoom/posição da vista; sem agrupar por seleção múltipla.
- O importador de Starc foi escrito a partir do código-fonte do Starc 0.8 e testado com um projeto sintético que segue esse formato; ainda **não foi testado com um `.starc` real**. Se algo vier errado, envia o ficheiro.
- PDF: só Courier; o layout é o mesmo para todos os tipos de guião (indentação por tipo de bloco). O Final Draft só descreve filme, série e teatro.
- Tradução: só português e inglês. Se acrescentares texto novo, envolve-o em `t('…')` e põe a versão inglesa em `ui/src/lib/i18n.en.ts` (o teste `unit-i18n.mjs` avisa do que falta).
- A sincronização cloud (Fase 6) ainda não existe; a secção «Cloud» das definições vem com ela.
- Edição em conjunto: testada em loopback e com três browsers na mesma máquina, não numa rede real nem no desktop Tauri em execução (só compila). O leitor e o editor veem as mudanças por consulta repetida (cerca de 4 vezes por segundo), não por websocket. O texto fundido pode juntar duas alterações no mesmo sítio do mesmo bloco; nunca perde letras, mas a ordem pode surpreender.
