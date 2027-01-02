# Atualizações pelo GitHub

A app (versão desktop) procura sozinha, ao abrir, se há uma versão nova no GitHub e, se houver, mostra
**Atualizar para X.Y.Z** na barra de cima (e no lançador). Só instala quando carregas em
**Instalar e reiniciar**: grava o que estás a escrever, descarrega, confirma a assinatura e reinicia.
A verificação automática pode ser desligada na definição `auto_check_updates` (e há sempre o botão
da versão para procurar à mão).

## Como funciona
1. Crias uma tag `v1.2.3` e fazes push.
2. O workflow **Build Windows app** compila, assina o instalador e cria uma **Release** com o instalador,
   a assinatura e um `latest.json`.
3. A app lê `https://github.com/<dono>/<repo>/releases/latest/download/latest.json`, compara a versão e,
   ao instalar, verifica a assinatura com a **chave pública** que leva embutida. Sem assinatura válida
   nada é instalado.

## Preparar (uma vez)
1. **O repositório tem de ser público.** A app pede o `latest.json` sem iniciar sessão; num repositório
   privado o GitHub responde 404 e as atualizações não funcionam.
2. **Gerar o par de chaves** (no teu computador, com Node instalado):
   ```
   npx @tauri-apps/cli signer generate -w %USERPROFILE%\.tauri\scriptforge.key
   ```
   Escolhe uma palavra-passe. Isto cria `scriptforge.key` (**privada**) e `scriptforge.key.pub` (pública).
3. No GitHub: **Settings → Secrets and variables → Actions → New repository secret**, três segredos:

   | Nome | Valor |
   |---|---|
   | `TAURI_SIGNING_PRIVATE_KEY` | o conteúdo do ficheiro `scriptforge.key` |
   | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | a palavra-passe que escolheste |
   | `TAURI_UPDATER_PUBKEY` | o conteúdo do ficheiro `scriptforge.key.pub` |

4. **Guarda a chave privada em segurança e nunca a coloques no repositório.** Se a perderes, as
   instalações existentes deixam de poder atualizar-se (têm de ser reinstaladas à mão com uma chave nova).

## Publicar uma versão
```
git tag v0.1.0
git push origin v0.1.0
```
Espera o workflow terminar (Actions). Aparece em **Releases** como a última versão. A primeira instalação
é sempre manual (descarrega o `*-setup.exe` da Release); a partir daí a app atualiza-se sozinha.

- Cada versão nova tem de ter um número **maior** que o anterior (`v0.1.1`, `v0.2.0`...). A versão do
  instalador e da app vem da tag, não precisas de editar nenhum ficheiro.
- Tags com hífen (`v0.2.0-beta.1`) saem como **pré-lançamento** e não são oferecidas a quem tem uma versão estável.
- Sem o segredo `TAURI_SIGNING_PRIVATE_KEY` o workflow compila o instalador na mesma, mas avisa e não
  publica Release: a app compilada assim diz «atualizações não configuradas».
- O workflow «Run workflow» à mão (sem tag) só compila e guarda o instalador nos artefactos.

## Compilar à mão com atualizações
As variáveis entram na compilação da app:
```
set SCRIPTFORGE_UPDATE_REPO=dono/repo
set SCRIPTFORGE_UPDATER_PUBKEY=<conteúdo do .key.pub>
cd src-tauri && cargo tauri build
```
Sem elas a app corre normalmente e o botão da versão diz que as atualizações não estão configuradas.

## Segurança
- A app só instala ficheiros assinados com a tua chave privada; um `latest.json` forjado não consegue
  instalar nada. O download é feito por HTTPS.
- O instalador **não** está assinado com um certificado de código do Windows: o SmartScreen pode avisar
  na primeira instalação manual. Não afeta as atualizações feitas pela própria app.
- O repositório que a app consulta fica fixo na compilação (não se muda por definições nem por ficheiros do projeto).
