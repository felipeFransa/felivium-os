#!/bin/sh
# Dispositivo somente. Usa a mesma autorização existente do perfil R36H.
set -eu
[ "$(/usr/bin/uname -m)" = aarch64 ] && [ "${FELIVIUM_RUNTIME:-}" = r36h ] || exit 1
case "${1:-}" in reboot|poweroff) verb=$1 ;; *) exit 1 ;; esac
/usr/bin/timeout 5 /usr/bin/systemctl --no-ask-password --no-block "$verb" ||
    /usr/bin/timeout 5 /usr/bin/sudo -n -- /usr/bin/systemctl --no-ask-password --no-block "$verb"
