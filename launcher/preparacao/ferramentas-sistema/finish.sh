#!/bin/bash
# Atalho do firmware: solicita ação de energia sem matar launcher/emuladores.
# systemd faz a parada ordenada e desmonta os volumes no desligamento.
set -u
felivium_energia() {
    local mark=$1 mode=poweroff
    [ ! -e "$mark" ] || mode=suspend
    sync || return 1
    timeout 5 systemctl --no-ask-password --no-block "$mode"
    local status=$?
    # Não emitir uma segunda ação se a primeira expirou e pode ter sido aceita.
    case "$status" in
        0) return 0 ;;
        124|137) return "$status" ;;
    esac
    timeout 5 sudo -n -- /usr/bin/systemctl --no-ask-password --no-block "$mode"
}
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
    PATH=/usr/sbin:/usr/bin:/sbin:/bin
    export PATH
    [ "$(uname -m)" = aarch64 ] || exit 1
    felivium_energia /home/ark/.config/.SWAPPOWERANDSUSPEND
    status=$?
    if [ "$status" -ne 0 ]; then
        printf '%s\n' 'Felivium: não foi possível confirmar a ação de energia.' >&2
    fi
    exit "$status"
fi
