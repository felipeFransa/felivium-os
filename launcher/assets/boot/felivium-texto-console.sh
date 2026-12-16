#!/bin/sh
# Felivium: only display text; systemd continues to perform power-off.
mode=${1:-boot}
case "$mode" in
    boot) message='Bem vindo Felivium OS' ;;
    poweroff|halt) message='Adeus, Felivium OS' ;;
    *) exit 0 ;;
esac

tty=/dev/tty1
[ -c "$tty" ] || exit 0
exec 3>"$tty" || exit 0
size=$(stty -F "$tty" size 2>/dev/null) || size=
set -- $size
rows=${1:-24}
columns=${2:-80}
case "$rows" in ''|*[!0-9]*) rows=24;; esac
case "$columns" in ''|*[!0-9]*) columns=80;; esac
[ "$rows" -ge 4 ] || rows=24
[ "$columns" -ge 24 ] || columns=80
row=$((rows / 2))
column=$(((columns - ${#message}) / 2 + 1))
[ "$column" -gt 0 ] || column=1
printf '\033[2J\033[%d;%dH%s\n' "$row" "$column" "$message" >&3
case "$mode" in
    boot) sleep 0.45; printf '\033[2J\033[H' >&3 ;;
    poweroff|halt) sleep 0.65 ;;
esac
exit 0
