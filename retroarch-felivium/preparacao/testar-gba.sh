#!/bin/sh
# Rodar apenas manualmente no ambiente de teste. Não é chamado no boot.
set -eu
[ "$(uname -m)" = aarch64 ] || { echo 'Este executável requer Linux ARM64' >&2; exit 2; }
[ "${HOME:-}" = /home/ark ] || { echo 'Execute como o usuário ark, sem sudo' >&2; exit 2; }
mode="${1:-}"
[ "$#" -eq 2 ] || { echo 'Uso: testar-gba.sh ligado|desligado /caminho/jogo.gba' >&2; exit 2; }
case "$mode" in ligado) fps=true ;; desligado) fps=false ;; *) exit 2 ;; esac
rom=$2
case "$rom" in /*.[gG][bB][aA]) ;; *) echo 'Escolha um arquivo GBA absoluto' >&2; exit 2 ;; esac
[ -f "$rom" ] || { echo 'Jogo não encontrado' >&2; exit 2; }
core=/home/ark/.config/retroarch/cores/mgba_libretro.so
[ -f "$core" ] || { echo 'Núcleo mGBA do dArkOSen não encontrado' >&2; exit 2; }
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
[ -x "$here/retroarch-felivium" ] || exit 2
root=/home/ark/.local/share/felivium/retroarch-teste
umask 077
mkdir -p "$root/saves" "$root/estados" "$root/remaps" "$root/config" "$root/cache"
profile=$(mktemp "$root/config/gba.XXXXXX")
trap 'rm -f -- "$profile"' EXIT
cat > "$profile" <<EOF
menu_driver = "ozone"
menu_pause_libretro = "true"
menu_mouse_enable = "false"
menu_show_sublabels = "false"
menu_framebuffer_opacity = "0.54"
user_language = "7"
config_save_on_exit = "false"
quit_press_twice = "true"
input_menu_toggle_gamepad_combo = "4"
input_quit_gamepad_combo = "0"
audio_driver = "alsathread"
input_driver = "udev"
input_joypad_driver = "udev"
joypad_autoconfig_dir = "/home/ark/.config/retroarch/autoconfig"
video_driver = "gl"
video_context_driver = "kms"
video_threaded = "true"
video_fullscreen = "true"
video_font_enable = "true"
gfx_widgets_enable = "true"
fps_show = "$fps"
fps_update_interval = "60"
framecount_show = "false"
libretro_info_path = "/home/ark/.config/retroarch/cores"
assets_directory = "/home/ark/.config/retroarch/assets"
savefile_directory = "$root/saves"
savestate_directory = "$root/estados"
rgui_config_directory = "$root/config"
input_remapping_directory = "$root/remaps"
cache_directory = "$root/cache"
playlist_directory = "$root/config"
content_history_dir = "$root/config"
core_options_path = "$root/config/opcoes.cfg"
block_sram_overwrite = "true"
history_list_enable = "false"
stdin_cmd_enable = "false"
network_cmd_enable = "false"
EOF
export FELIVIUM_QUICK_MENU=1 SDL_VIDEO_EGL_DRIVER=libEGL.so
"$here/retroarch-felivium" --config "$profile" -L "$core" "$rom"
