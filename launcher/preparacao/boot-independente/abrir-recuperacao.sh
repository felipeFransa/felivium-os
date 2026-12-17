#!/bin/sh
# Exibe a interface separada ou, se o gráfico estiver indisponível, o resgate por TTY.
set -u
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd) || exit 72
if [ -x "$here/felivium-boot-ui" ]; then
    if command -v timeout >/dev/null 2>&1; then
        timeout --foreground 130 "$here/felivium-boot-ui" --recuperacao "$@"
    else
        "$here/felivium-boot-ui" --recuperacao "$@"
    fi
    status=$?
    case "$status" in 0|65|67|68|69) exit "$status";; esac
    printf '%s\n' 'Felivium: usando recuperação de texto.' >&2
fi
exec "$here/recuperacao.py" "$@"
