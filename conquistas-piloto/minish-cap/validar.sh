#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
common=../../retroarch-felivium/codigo/libretro-common
rcheevos=../../retroarch-felivium/codigo/deps/rcheevos
target=$(mktemp -d); trap 'rm -rf -- "$target"' EXIT
cc -std=c11 -O2 -Wall -Wextra -DRC_STATIC -I"$rcheevos/include" -I"$rcheevos/src" -I"$common/include" \
    minish_cap.c test_minish.c "$rcheevos/src/rcheevos/"*.c \
    "$rcheevos/src/rc_compat.c" "$rcheevos/src/rc_util.c" "$common/utils/md5.c" -lm -o "$target/teste"
"$target/teste"
