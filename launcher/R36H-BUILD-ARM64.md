# Build offline para o R36H Pro Max

O clone dArkOSen não é um sysroot. Separe uma cópia de trabalho da imagem
selecionada, com glibc, cabeçalhos/linkagem ARM64 de desenvolvimento e
SDL2 de desenvolvimento compatíveis com essa imagem. Não use a glibc
de desktop ou aponte para o cartão original. Links absolutos do sysroot
devem ser convertidos para links relativos válidos na cópia de trabalho.

Pré-requisitos: Cargo/Rust e sua biblioteca padrão para
`aarch64-unknown-linux-gnu`, GCC cruzado AArch64, GNU readelf e pkg-config.
Este projeto não instala pacotes, não baixa nada e não grava cartão.

Exemplo (ajuste caminhos a partir da imagem):
```sh
python3 tools/compilar_r36h.py \
  --sysroot /tmp/r36h-rootfs \
  --sdl-pc-dir /tmp/r36h-rootfs/usr/lib/aarch64-linux-gnu/pkgconfig \
  --sdl-library /tmp/r36h-rootfs/usr/lib/aarch64-linux-gnu/libSDL2.so \
  --libc /tmp/r36h-rootfs/usr/lib/aarch64-linux-gnu/libc.so.6
```

Sem `--saida` apenas verifica pré-requisitos. Acrescente
`--saida /tmp/felivium-port-arm64` (pasta nova) para compilar em
diretório temporário isolado, comparar versões GLIBC requeridas com
as disponíveis no alvo e gerar a entrada de teste Ports. Isso não valida
o carregamento dinâmico de todas as dependências indiretas nem
DRM/EGL, controles, áudio ou execução real no portátil. O menu original
continua sendo o padrão.
