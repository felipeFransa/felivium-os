# Créditos e avisos de terceiros

Este arquivo complementa o [README](README.md). Uma referência técnica, um link ou um crédito não é autorização para distribuir o software, as imagens ou os jogos citados.

## Firmware e frontend

- **djparentx e contribuidores:** [dArkOSen R36, release 11112026](https://github.com/djparentx/dArkOSen-R36S/releases/tag/11112026), ponto de partida do protótipo. A [licença MIT do repositório](https://github.com/djparentx/dArkOSen-R36S/blob/master/LICENSE) se aplica ao seu conteúdo próprio; a distribuição do firmware agrega software com licenças diversas. O README de origem também credita **southoz** pelo seletor de DTBs vindo do dArkOSRE e identifica [PortMaster](https://portmaster.games/) e [ThemeMaster](https://github.com/JohnIrvine1433/ThemeMaster) como componentes herdados; não são implementações do Felivium.
- **Christian Haitian e contribuidores:** [dArkOS](https://github.com/christianhaitian/dArkOS), [ArkOS](https://github.com/christianhaitian/arkos) e [EmulationStation-fcamod](https://github.com/christianhaitian/EmulationStation-fcamod). **Aloshi e contribuidores** pelo [EmulationStation original](https://github.com/Aloshi/EmulationStation).
- **Debian Project e mantenedores:** Debian 13 (Trixie), glibc e pacotes de sistema no ambiente de referência. Para distribuição de uma imagem, inventariar as versões e consultar os arquivos de copyright dos pacotes daquela imagem em `/usr/share/doc`; não presumir que uma licença cobre toda a imagem. O mesmo vale para Linux, U-Boot, DeviceTree e bibliotecas gráficas do aparelho (incluindo libdrm e drivers do firmware).
- **Equipe Libretro e contribuidores do RetroArch:** [código-fonte oficial, v1.22.2](https://github.com/libretro/RetroArch/releases/tag/v1.22.2), commit `69a4f0e`; [GPLv3 e créditos no upstream](https://github.com/libretro/RetroArch). O [menu Ozone, os assets upstream do RetroArch](https://github.com/libretro/retroarch-assets) e a API libretro permanecem reconhecidos. No checkout local, o arquivo `retroarch-felivium/codigo/COPYING` acompanha o código. Preservar esse arquivo e os avisos de copyright, e publicar a fonte correspondente ao binário se a distribuição for adiante; a tag original sozinha não contém as modificações do Felivium.

### Núcleos selecionados

| Sistema | Fonte de referência / autores e contribuidores | Licença de referência |
| --- | --- | --- |
| GBA | [mGBA](https://github.com/mgba-emu/mgba), endrift e contribuidores | MPL-2.0 no upstream; consultar avisos da versão usada. |
| GB/GBC | [Gambatte/libretro](https://github.com/libretro/gambatte-libretro), sinamas e contribuidores | GPL-2.0 no upstream; conferir o texto da revisão. |
| NES | [Nestopia UE/libretro](https://github.com/libretro/nestopia), Martin Freij e contribuidores | GPL-2.0 no upstream; conferir o texto da revisão. |
| SNES | [Snes9x](https://github.com/snes9xgit/snes9x) e [integração libretro](https://github.com/libretro/snes9x), equipe Snes9x e contribuidores | Licença própria com condições não comerciais. Não presumir autorização para redistribuir o núcleo num release público. |
| PS1 | [PCSX-ReARMed](https://github.com/libretro/pcsx_rearmed), notaz e contribuidores da linhagem PCSX | GPL-2.0 no upstream; a variante `pcsx_rearmed_rumble` da imagem tem revisão/build a identificar antes de publicar binários. |

[Inventário de emuladores da versão de teste](launcher/R36H-EMULADORES-11112026.md) e [quadro de licenças do Libretro](https://docs.libretro.com/development/licenses/). Os nomes dos projetos e as licenças da tabela não substituem o texto e os avisos do código exato que gerou cada binário.

## Conquistas e formatos

- **RetroAchievements.org:** projeto [rcheevos](https://github.com/RetroAchievements/rcheevos), MIT, Copyright (c) 2018 RetroAchievements.org, usado pelo [diagnóstico local de Zelda](conquistas-piloto/minish-cap/LEIA-ME.md). A licença está em `retroarch-felivium/codigo/deps/rcheevos/LICENSE` no checkout local. Os conjuntos públicos de conquistas serviram de referência, não são redistribuídos nem são necessários para jogar offline.
- **pret e colaboradores:** [documentação técnica de FireRed/LeafGreen](https://github.com/pret/pokefirered), incluindo [estrutura de save](https://github.com/pret/pokefirered/blob/master/include/global.h) e [marcadores do jogo](https://github.com/pret/pokefirered/blob/master/include/constants/flags.h). O piloto Pokémon implementa regras próprias no Felivium; não inclui código de jogo, ROM ou a tradução.
- **zeldaret e colaboradores:** [The Minish Cap decompilation](https://github.com/zeldaret/tmc), referência de memória e inventário do piloto Zelda. Não inclui o jogo nem a ROM para recompilação.

## Fontes, arte e trilhas

| Recurso | Crédito e origem | Condição |
| --- | --- | --- |
| Inter | [The Inter Project Authors / Rasmus Andersson](https://github.com/rsms/inter) | SIL Open Font License 1.1; [texto local](launcher/assets/Inter-LICENSE.txt). |
| DejaVu Sans | [DejaVu Fonts](https://dejavu-fonts.github.io/), Stepan Roh, colaboradores e Bitstream | Avisos Bitstream Vera e alterações DejaVu em domínio público, conforme [texto local](launcher/assets/DejaVu-LICENSE.txt). |
| Synth Wave | [Alex McCulloch / Pro Sensory](https://opengameart.org/content/synth-wave) | CC0 1.0, conforme créditos da faixa na imagem. |
| Space Synth Wave | [Alex McCulloch / Pro Sensory](https://opengameart.org/content/space-synth-wave) | CC0 1.0, conforme créditos da faixa na imagem. |
| Nova | [SpringySpringo](https://opengameart.org/content/nova) | A distribuição de teste selecionou CC0 1.0 entre as opções indicadas nos créditos locais. |
| Capas FireRed e LeafGreen | [Libretro Thumbnails para GBA](https://github.com/libretro-thumbnails/Nintendo_-_Game_Boy_Advance), como fonte; artes e marcas dos respectivos titulares | Somente referência de testes. Excluir do pacote público até confirmar direitos específicos. |
| Ilustrações e referências de jogos | Ficha de Zelda, mockups e capturas locais de teste | Não presumir licença livre por serem recursos de um protótipo. Substituir por arte própria/licenciada ou excluir na primeira publicação. |
| Logo de boot | Marca Felivium é própria do projeto; o BMP original do dArkOSen foi mantido como referência local | Não publicar o logo de terceiros como se fosse arte original. |

As três faixas foram convertidas para **WAV PCM mono de 22,05 kHz e 16 bits**, sem cortes. [Texto CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). A atribuição aqui preserva os créditos originais. Rever as páginas e arquivos de origem na hora de publicar; a listagem foi conferida no `MUSIC.TXT` da imagem de teste.

## Ferramentas, bibliotecas auxiliares e testes

- **Rust / Cargo**, **SDL2** (licença zlib) e crates registrados no [manifesto](launcher/Cargo.toml) e [resolução](launcher/Cargo.lock). O [README](README.md) lista as dependências diretas e transitivas. Felivium Connect usa a biblioteca padrão do Rust, sem dependências Rust externas.
- [Python](https://www.python.org/) e [Pillow](https://python-pillow.org/): importadores, verificação da imagem e preparação opcional de capas/testes. [GNU GCC](https://gcc.gnu.org/), [pkg-config](https://www.freedesktop.org/wiki/Software/pkg-config/) e [GNU Binutils](https://www.gnu.org/software/binutils/): compilação e inspeção ELF.
- [QEMU](https://www.qemu.org/), [X.Org/Xvfb](https://www.x.org/), [xdotool](https://github.com/jordansissel/xdotool): testes locais de ARM, layout e navegação. Ferramentas de teste, não funcionalidades incluídas no console.
- [GNU mtools](https://www.gnu.org/software/mtools/) e [btrfs-progs](https://btrfs.readthedocs.io/): manipulação da partição FAT em cópias e inspeção offline do firmware. [FFmpeg](https://ffmpeg.org/): preparação de mídia e testes; **mpg123** ([projeto](https://www.mpg123.de/)) apenas no caminho experimental para MP3, não habilitado na imagem 0.0.1.
- [systemd](https://systemd.io/), [NetworkManager](https://networkmanager.dev/) e [WirePlumber/PipeWire](https://pipewire.pages.freedesktop.org/wireplumber/): ferramentas e serviços externos reaproveitados quando presentes, não inclusos como código próprio.

A licença MIT aplica-se ao código original do Felivium; o patch do RetroArch e os demais recursos de terceiros mantêm as respectivas licenças. Antes de distribuir binários, identifique o código-fonte correspondente. Não enviar o checkout de trabalho inteiro ao GitHub. A imagem de teste atual é local e não foi revisada para redistribuição geral.
