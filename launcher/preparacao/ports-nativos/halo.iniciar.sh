#!/bin/bash
# Distinct from the upstream wrapper: no root, clock changes or EmulationStation.
set -euo pipefail
here=$(cd -- "$(dirname -- "$0")" && pwd -P)
cd -- "$here"
if ! sha256sum --status --strict -c <<'HASHES'
@PAYLOAD_HASHES@
HASHES
then
    printf '%s\n' 'Arquivos do port alterados ou incompletos.' >&2
    exit 43
fi
if [[ -L maps || -L maps/ui.map || -L config.toml || -L save ]]; then
    printf '%s\n' 'O port requer arquivos e pastas locais.' >&2
    exit 43
fi
shopt -s nullglob nocaseglob
discs=()
for disk in ./*.iso ./*.xiso; do
    [[ -f "$disk" && ! -L "$disk" && -s "$disk" ]] && discs+=("$disk")
done
if [[ ! -s maps/ui.map && ${#discs[@]} -ne 1 ]]; then
    printf '%s\n' 'Halo precisa de uma única imagem ISO/XISO do disco original de Xbox.' >&2
    exit 42
fi
[[ ${1:-} != --conferir ]] || exit 0
if [[ $(uname -m) != aarch64 ]]; then
    printf '%s\n' 'Este port roda no R36H ARM64, não no Ubuntu x86-64.' >&2
    exit 44
fi
exec 9<"$here/halo"
flock -n 9 || exit 45
export SDL_VIDEODRIVER="${SDL_VIDEODRIVER:-kmsdrm}"
export SDL_AUDIODRIVER="${SDL_AUDIODRIVER:-alsa}"
if [[ -r /opt/inttools/gamecontrollerdb.txt ]]; then
    export SDL_GAMECONTROLLERCONFIG_FILE="${SDL_GAMECONTROLLERCONFIG_FILE:-/opt/inttools/gamecontrollerdb.txt}"
fi
export HALO_GL_THREAD="${HALO_GL_THREAD:-1}" HALO_ASYNC_PROGRAMS="${HALO_ASYNC_PROGRAMS:-1}"
if [[ ! -s maps/ui.map ]]; then
    python3 -B halo_extract.py --screen "${discs[0]}" "$here" || exit 46
fi
if [[ ! -e config.toml ]]; then
    cp -n -- config.default.toml config.toml
fi
exec ./halo
