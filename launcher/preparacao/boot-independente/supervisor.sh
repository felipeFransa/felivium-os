#!/bin/sh
# Recuperação independente. Nunca aceita comandos via cartão.
set -u
PATH=/usr/sbin:/usr/bin:/sbin:/bin
export PATH

supervisionar() {
    # Parâmetros são fornecidos somente por bloco fixo de produção ou fixtures.
    boot=$1
    opt=$2
    recovery=$3
    catalog=$4
    power=$5
    shift 5
    launcher=$opt/felivium-launcher
    previous=$opt/felivium-launcher.anterior
    export FELIVIUM_RUNTIME=r36h FELIVIUM_SUPERVISOR=1 TERM=linux
    export FELIVIUM_RECOVERY_INDEPENDENT=1
    if [ -r /opt/inttools/gamecontrollerdb.txt ] && [ -z "${SDL_GAMECONTROLLERCONFIG_FILE:-}" ]; then
        export SDL_GAMECONTROLLERCONFIG_FILE=/opt/inttools/gamecontrollerdb.txt
    fi
    if [ -z "${XDG_RUNTIME_DIR:-}" ] && [ -d "/run/user/$(id -u)" ]; then
        export XDG_RUNTIME_DIR="/run/user/$(id -u)"
    fi
    executar_felivium() {
        target=$1
        [ -f "$target" ] && [ ! -L "$target" ] && [ -x "$target" ] || return 126
        set -- "$target"
        if [ -r "$catalog" ]; then set -- "$@" --catalog "$catalog"; fi
        # Preserve one explicit trial of an older rollback without falsely
        # requiring the readiness byte from a version that predates it.
        if [ -x "$opt/iniciar-com-limite.py" ] &&
           grep -aFq FELIVIUM-RECOVERY-PROTO-1 "$target"; then
            set -- "$opt/iniciar-com-limite.py" 20 "$@"
        fi
        (cd "$opt" || exit 126; "$@")
    }

    # Não concorra com o serviço de expansão. O firmware fará o reboot.
    if [ -e "$boot/firstboot.sh" ]; then
        printf '%s\n' 'felivium-supervisor: aguardando a preparação inicial do cartão' >&2
        return 0
    fi
    status=64 # 64 = pediu recuperação explicitamente
    if [ ! -e "$boot/FELIVIUM-RECUPERACAO" ] && [ ! -e "$boot/FELIVIUM-STOCK" ]; then
        executar_felivium "$launcher"
        status=$?
    fi
    if [ "$status" -eq 0 ]; then return 0; fi

    anterior=0
    if [ -f "$previous" ] && [ ! -L "$previous" ] && [ -x "$previous" ]; then anterior=1; fi
    # recovery é uma interface independente com comandos limitados; uma chamada.
    "$recovery" "$status" "$anterior"
    escolha=$?
    printf "felivium-supervisor: status=%s escolha=%s\n" "$status" "$escolha" >&2
    solicitar_energia() {
        case "$1" in 68) "$power" reboot ;; 69) "$power" poweroff ;; *) return 1 ;; esac
    }
    recuperar_sem_repetir() {
        "$recovery" "$1" 0 --rescue-only
        escolha=$?
        case "$escolha" in
            68|69) solicitar_energia "$escolha" ||
                   "$recovery" 127 0 --rescue-only --sem-energia ;;
        esac
    }
    case "$escolha" in
        65|67)
            if [ "$escolha" -eq 65 ] && [ "$anterior" -eq 0 ]; then return 0; fi
            candidato=$launcher
            [ "$escolha" -ne 65 ] || candidato=$previous
            executar_felivium "$candidato"
            status=$?
            if [ "$status" -ne 0 ]; then
                recuperar_sem_repetir "$status"
            fi
            ;;
        68|69) solicitar_energia "$escolha" ||
               "$recovery" 127 0 --rescue-only --sem-energia ;;
    esac
    return 0
}

# Arquivo carregado por fixtures não acessa nenhuma rota real.
if [ "${0##*/}" = supervisor.sh ]; then
    supervisionar /boot /opt/felivium /opt/felivium/abrir-recuperacao.sh \
        /roms/felivium/catalogo.json /opt/felivium/energia-recuperacao.sh "$@"
fi
