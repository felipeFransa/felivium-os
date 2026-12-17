#!/bin/bash
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
tmp=$(mktemp -d /tmp/felivium-test-tools.XXXX)
trap 'rm -rf -- "$tmp"' EXIT
orig=/tmp/felivium-deps-audit.Ddrkpf/usr/local/bin
python3 "$here/preparar_tools.py" --originais "$orig" --saida-nova "$tmp/depois"
for file in "$tmp"/depois/*.sh; do bash -n "$file"; done
if bash -n "$orig/toggle_wifi.sh" 2>/dev/null; then printf '%s\n' 'Esperava o erro de sintaxe presente na base exata.'; exit 1; fi
cp -a "$orig/finish.sh" "$orig/toggle_wifi.sh" "$orig/BT Manager.sh" "$tmp/"
printf '\n# edição desconhecida\n' >> "$tmp/toggle_wifi.sh"
if python3 "$here/preparar_tools.py" --originais "$tmp" --saida-nova "$tmp/invalido" 2>/dev/null; then exit 1; fi
test ! -e "$tmp/invalido"
source "$tmp/depois/finish.sh"
sync() { printf 'sync\n' >> "$tmp/log"; return "${MOCK_SYNC:-0}"; }
timeout() {
    printf '%s\n' "$*" >> "$tmp/log"
    if [ "$2" = sudo ]; then return "${MOCK_SUDO:-0}"; fi
    return "${MOCK_CTL:-0}"
}
run() {
   local expect="$1"; shift; local result=0
   : > "$tmp/log"
   "$@" || result=$?
   [ "$result" -eq "$expect" ]
}
run 0 felivium_energia "$tmp/swap"
grep -Fx '5 systemctl --no-ask-password --no-block poweroff' "$tmp/log"
touch "$tmp/swap"
run 0 felivium_energia "$tmp/swap"
grep -Fx '5 systemctl --no-ask-password --no-block suspend' "$tmp/log"
MOCK_CTL=1
run 0 felivium_energia "$tmp/swap"
grep -Fx '5 sudo -n -- /usr/bin/systemctl --no-ask-password --no-block suspend' "$tmp/log"
MOCK_CTL=124
run 124 felivium_energia "$tmp/swap"
! grep -q sudo "$tmp/log"
MOCK_SYNC=1
run 1 felivium_energia "$tmp/swap"
[ "$(cat "$tmp/log")" = sync ]
printf '%s\n' '5/5 mocks de energia e 3/3 scripts com bash -n; hash desconhecido rejeitado.'
