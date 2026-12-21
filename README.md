# ScriptForge (nome provisório)

Aplicação de escrita de guiões, offline primeiro, modular de raiz. Arquitetura no documento "Arquitetura da aplicação de guiões".

## Estado: Fase 1 (MVP em curso)

| Parte | O que faz |
|---|---|
| `crates/domain` | Entidades, IDs, comandos, invariantes, perfis de guião, backlinks. Sem I/O. |
| `crates/store` | Estado único, transações, undo/redo, eventos. Define a porta de persistência. |
| `crates/persist-fs` | Projeto em pasta: JSON por entidade, escrita atómica, imagens por SHA-256. |
| `crates/fountain` | Exportação Fountain (filme e série). |
| `crates/app-core` | API JSON única entre interface e Rust (`Session::handle_json`). |
| `crates/dev-server` | Mesma API por HTTP (127.0.0.1) para desenvolver e testar a interface num browser. |
| `ui/` | Svelte 5 + TipTap: guião com menção `@`, personagens, galeria, painel de espreitar. |
| `src-tauri/` | Shell desktop Tauri 2 (só expõe `api` e serve as imagens). |
| `e2e/` | Teste de ponta a ponta com Playwright. |

## O que já funciona
- Escrever guião por blocos; Tab muda o tipo, Enter segue a convenção (cena, ação, personagem, diálogo).
- `@nome` menciona uma personagem; se não existe, cria-a na hora. A menção guarda só o ID: renomear a ficha muda-a no guião.
- Clicar numa menção abre a ficha rápida sem sair do texto.
- Personagens com descrição, arco e galeria (referências, expressões, guarda-roupa), arrastar e largar, sem duplicar ficheiros.
- "Aparece em": cenas onde a personagem é mencionada, calculado pelo Rust.
- Lixo com "Desfazer": menções ficam "em falta" até restaurares.
- Exportar `.fountain`; gravar/abrir projeto em pasta.

## Correr
```
# testes Rust
cargo test --workspace

# interface no browser
cd ui && npm install && npm run build && cd ..
cargo run -p dev-server -- ./meu-projeto --static ui/dist      # http://127.0.0.1:8787

# teste de ponta a ponta (com o dev-server a correr)
node e2e/e2e.js          # requer o pacote `playwright`

# app desktop (Linux precisa de libwebkit2gtk-4.1-dev e libgtk-3-dev)
cd src-tauri && cargo install tauri-cli --version "^2" && cargo tauri dev
```
`SCRIPTFORGE_PROJECT=/caminho` abre uma pasta concreta no desktop.

## Limites conhecidos
- O editor trabalha uma cena de cada vez (vista contínua do guião fica para depois).
- Dentro do editor Ctrl+Z usa o histórico do texto; o botão "Desfazer" usa o do projeto.
- Locais, ideias, mapa mental e apresentações: Fase 2 e 3.
- Importadores (Starc, Fountain, txt) e exportação PDF: Fase 4.
- Só filme e série exportam Fountain; os outros perfis só têm blocos, sem campos próprios (timecode, sílabas por segundo...).
