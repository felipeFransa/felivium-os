#!/bin/sh
# Consulta o estado; nunca executa o expansor do firmware nem muda a montagem.
set -u
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd) || exit 72
saida=$("$here/primeira-inicializacao.py" --verificar)
status=$?
case "$status" in
    0) fase=pronto ;;
    10) fase=aguardando ;;
    11) fase=preparando ;;
    *) fase=erro ;;
esac
if [ -x "$here/felivium-boot-ui" ]; then
    "$here/felivium-boot-ui" --preparo "$fase" && exit "$status"
fi
printf '%s\n' "$saida"
exit "$status"
