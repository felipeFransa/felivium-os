#!/bin/sh
set -eu
home=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
. "$home/supervisor.sh"
work=$(mktemp -d "${TMPDIR:-/tmp}/felivium-recovery-fixture.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
mkdir "$work/boot" "$work/opt"
export out="$work/log"
for x in active previous recovery power; do
    cat > "$work/$x" <<'SCRIPT'
#!/bin/sh
name=${0##*/}; case "$name" in felivium-launcher) name=active;; felivium-launcher.anterior) name=previous;; esac
case "$name" in
 active) printf 'active\n' >> "$out"; exit "${c_active:-11}" ;;
 previous) printf 'previous\n' >> "$out"; exit "${c_prev:-12}" ;;
 power) printf '%s\n' "$1" >> "$out"; exit "${c_power:-0}" ;;
 recovery) printf 'rec%s\n' "$*" >> "$out"; exit "${c_rec:-0}" ;;
esac
SCRIPT
    chmod +x "$work/$x"
done
mv "$work/active" "$work/opt/felivium-launcher"
mv "$work/previous" "$work/opt/felivium-launcher.anterior"
run() {
    : > "$out"
    (set +e; supervisionar "$work/boot" "$work/opt" "$work/recovery" "$work/catalog" "$work/power")
    result=$(paste -sd, "$out")
    [ "$result" = "$1" ] || { printf 'esperado [%s], obtido [%s]\n' "$1" "$result" >&2; exit 1; }
}
run 'active,rec11 1'
export c_rec=65
run 'active,rec11 1,previous,rec12 0 --rescue-only'
export c_rec=67
run 'active,rec11 1,active,rec11 0 --rescue-only'
export c_rec=68
run 'active,rec11 1,reboot'
export c_rec=69 c_power=1
run 'active,rec11 1,poweroff,rec127 0 --rescue-only --sem-energia'
export c_rec=66
run 'active,rec11 1' # código legado ignorado.
export c_active=0
run 'active'
touch "$work/boot/FELIVIUM-RECUPERACAO"
run 'rec64 1'
mv "$work/boot/FELIVIUM-RECUPERACAO" "$work/boot/FELIVIUM-STOCK"
run 'rec64 1'
touch "$work/boot/firstboot.sh"
run ''
printf '%s\n' '10/10 fluxos de processo, sem executar launcher real, energia ou legado.'
