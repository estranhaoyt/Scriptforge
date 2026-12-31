#!/usr/bin/env bash
# Corre todos os testes de interface, cada um com um servidor novo e uma pasta vazia.
# Pré-requisitos: `cargo build -p dev-server`, `npm --prefix ui run build`, `npm i playwright` em e2e/.
cd "$(dirname "$0")"
BIN=../target/debug/dev-server
STATIC=../ui/dist
fail=0
run() { # nome, porta, modo (proj|root), ficheiro
  local name=$1 port=$2 mode=$3 file=$4 dir="/tmp/sf-run-$2"
  pkill -f "dev-server.*--port $port" 2>/dev/null; rm -rf "$dir"; sleep 0.2
  if [ "$mode" = proj ]; then ($BIN "$dir/projeto" --port "$port" --static $STATIC >/tmp/dev-$port.log 2>&1 &)
  else ($BIN --root "$dir" --port "$port" --static $STATIC >/tmp/dev-$port.log 2>&1 &); fi
  sleep 1.3
  if out=$(LC_ALL=C.UTF-8 timeout 280 node "$file" 2>&1); then echo "ok     $name"
  else echo "FALHOU $name"; echo "$out" | tail -6 | sed 's/^/         /'; fail=1; fi
  pkill -f "dev-server.*--port $port" 2>/dev/null
}
node unit-ui.mjs >/dev/null 2>&1 && echo "ok     funções puras (unit-ui)" || { echo "FALHOU funções puras"; fail=1; }
run "escrita e histórico"        8787 proj e2e.js
run "tutorial"                   8787 proj tour.js
run "fase 2: mapa mental"        8788 root e2e3.js
run "fase 2b"                    8789 proj e2e4.js
run "fase 3: quadro, pesquisa"   8790 proj e2e5.js
run "fase 3b: apresentações"     8791 proj e2e6.js
run "fase 4: importar/PDF"       8792 root e2e7.js
run "fase 5: editar em conjunto" 8793 root e2e8.js
exit $fail
