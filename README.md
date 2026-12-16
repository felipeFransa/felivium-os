# Felivium OS

Interface leve para consoles portáteis Linux, com foco inicial no **R36H Pro Max**. O Felivium organiza a biblioteca, dá acesso rápido aos jogos e oferece uma interface consistente para controle físico. Usa um firmware compatível e emuladores existentes: não é um emulador, um kernel próprio nem um fork de todos os núcleos.

**Estado: 0.0.1 experimental.** A interface e a integração foram exercitadas no Ubuntu; os binários e os núcleos do firmware também passaram por verificações isoladas em ARM/QEMU. A gravação e o teste no R36H físico ainda não foram concluídos. Modelos com nome parecido podem usar placas ou telas diferentes.

## O que a versão de teste inclui

- Biblioteca e navegação por controle, favoritos, jogos recentes e importação local de catálogos do EmulationStation.
- [Pausa personalizada no RetroArch](retroarch-felivium/MENUS-0.0.1.md) para GBA, GB, GBC, NES, SNES e PS1, mantendo o nome e os créditos do RetroArch. A pausa traz retomar, estados, FPS e saída; no PS1, controle de discos quando suportado. As seis plataformas têm captura assinada no menu de pausa e acesso aos PNGs na Galeria, quando o núcleo fornece quadros de software.
- Tocador local WAV PCM e temas Grafite e Original. Sem player de vídeo e sem downloads pela loja demonstrativa.
- Conquistas offline: seis por versão para **Pokémon FireRed e LeafGreen** nas duas ROMs PT-BR validadas pelo piloto, com progresso guardado no cartão e sem conta. As regras foram testadas com estados simulados no mGBA. **The Minish Cap** ainda é um piloto sem desbloqueios ativos. Importação de pacotes pelo futuro site não está implementada.
- **Felivium Connect**, ferramenta experimental de terminal que verifica e prepara um pacote de teste. Não grava uma imagem bruta no cartão.

## Testar no Ubuntu sem jogo nem emulador

Com Rust (edição 2024), Cargo, compilador C, `pkg-config` e SDL2 de desenvolvimento instalados:

```sh
cd launcher
cargo run --locked
```

Use **←/→** para navegar no carrossel, **Q/E** para trocar de aba, **Enter** para confirmar e **Esc** para voltar. Com controle, use o direcional, **L1/R1** para trocar de aba e **A/B** para confirmar/voltar. A demonstração não requer ROMs.

```sh
# Dentro de launcher/
SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy cargo run --locked -- --smoke-test
cargo test --locked
```

No portátil, use apenas um cartão de teste depois de confirmar a revisão e verificar o backup integral do original. O primeiro boot pode expandir a partição de dados e reiniciar. Os guias em [launcher](launcher/README.md) e [Felivium Connect](felivium-connect/README.md) documentam o desenvolvimento local. Não há uma imagem pública pronta para qualquer aparelho.

## Projetos, autores e componentes usados

| Componente | Papel no Felivium |
| --- | --- |
| [dArkOSen R36](https://github.com/djparentx/dArkOSen-R36S/releases/tag/11112026), de djparentx | Firmware da imagem experimental, release 11112026. O repositório tem licença MIT; a imagem agrega componentes com licenças próprias. |
| [dArkOS](https://github.com/christianhaitian/dArkOS), de Christian Haitian e colaboradores; [ArkOS](https://github.com/christianhaitian/arkos) | Linhagem e documentação da base. [dArkOSRE](https://github.com/southoz/dArkOSRE-R36), de southoz, é creditado pelo dArkOSen pelo seletor de DTBs. |
| [Debian Trixie](https://www.debian.org/releases/trixie/), [Linux](https://www.kernel.org/), [U-Boot](https://source.denx.de/u-boot/u-boot) e [DeviceTree](https://www.devicetree.org/) | Sistema e cadeia de boot herdados do firmware, não reimplementados pelo Felivium. |
| [EmulationStation](https://github.com/Aloshi/EmulationStation) e [EmulationStation-fcamod](https://github.com/christianhaitian/EmulationStation-fcamod) | Frontend de recuperação herdado e referência para a leitura de `es_systems.cfg` e `gamelist.xml`. |
| [RetroArch v1.22.2](https://github.com/libretro/RetroArch/releases/tag/v1.22.2) e [libretro](https://www.libretro.com/) | RetroArch é o frontend de emulação, sob GPLv3. A integração personalizada altera a experiência visível, preserva o nome e os créditos e reutiliza os núcleos existentes. **Não é um núcleo novo.** |
| [mGBA](https://github.com/mgba-emu/mgba), [Gambatte](https://github.com/libretro/gambatte-libretro), [Nestopia UE/libretro](https://github.com/libretro/nestopia), [Snes9x](https://github.com/snes9xgit/snes9x) / [port libretro](https://github.com/libretro/snes9x) e [PCSX-ReARMed](https://github.com/libretro/pcsx_rearmed) | Núcleos GBA, GB/GBC, NES, SNES e PS1, respectivamente. No PS1, o perfil de teste usa a variante `pcsx_rearmed_rumble` ARMHF do firmware. |
| [Rust](https://www.rust-lang.org/), [Cargo](https://doc.rust-lang.org/cargo/), [SDL2](https://www.libsdl.org/), [rust-sdl2](https://github.com/Rust-SDL2/rust-sdl2), [fontdue](https://github.com/mooman219/fontdue), [Serde](https://serde.rs/), [serde_json](https://github.com/serde-rs/json) e [png/image-png](https://github.com/image-rs/image-png) | Launcher, renderização, entrada, fontes, leitura de catálogos e imagens. A lista de dependências Rust exatas está no fim deste README. |
| [systemd](https://systemd.io/), [NetworkManager](https://networkmanager.dev/), [PipeWire](https://pipewire.org/) / [WirePlumber](https://pipewire.pages.freedesktop.org/wireplumber/) | Serviços de Linux reutilizados para início/energia, Wi-Fi e volume, quando disponíveis. |
| [RetroAchievements](https://retroachievements.org/) / [rcheevos](https://github.com/RetroAchievements/rcheevos), [pret/pokefirered](https://github.com/pret/pokefirered) e [zeldaret/tmc](https://github.com/zeldaret/tmc) | Referências técnicas para conquistas. O diagnóstico de Zelda usa rcheevos (MIT); o piloto Pokémon usa regras locais próprias e a estrutura de dados documentada por pret. Não há serviço RetroAchievements em execução nem cópia de seus conjuntos de conquistas. |
| [Inter](https://github.com/rsms/inter) e [DejaVu Fonts](https://dejavu-fonts.github.io/) | Fontes da interface. Os textos de licença acompanham os arquivos locais. |
| [OpenGameArt](https://opengameart.org/) e [Libretro Thumbnails](https://github.com/libretro-thumbnails/Nintendo_-_Game_Boy_Advance) | Créditos das trilhas de demonstração e fonte das capas de teste. As capas não são tratadas como arte livre para redistribuição. |

As trilhas de demonstração são **Synth Wave** e **Space Synth Wave**, de Alex McCulloch (Pro Sensory), e **Nova**, de SpringySpringo. O [arquivo de créditos](CREDITOS.md) traz as faixas, as licenças das fontes, as ferramentas de desenvolvimento e as ressalvas para uma publicação aberta.

## Publicação e licenças

O projeto está sendo preparado para publicação de código-fonte. O código original do Felivium está sob a [licença MIT](LICENSE), exceto as modificações do RetroArch, que seguem a [licença do RetroArch (GPLv3 ou posterior)](retroarch-felivium/COPYING). Este README não altera a licença de nenhum terceiro. O RetroArch modificado deve manter seu aviso de licença e os créditos; uma distribuição de binários pede, entre outras verificações, o código-fonte correspondente às versões publicadas e as instruções de compilação aplicáveis.

Este repositório distribui o código, scripts, documentação e recursos selecionados; não contém a imagem de cartão, ROMs, BIOS ou saves. Não deve importar a pasta de trabalho inteira: ela tem imagens locais de firmware, cópias de testes, ROMs e outros arquivos fora do escopo público. Não publicar ROMs, BIOS, saves, firmware extraído, capas ou ilustrações de jogos sem autorização verificada, nem drivers proprietários por padrão. Para uma imagem distribuível, revisar as licenças de **cada** componente, incluindo as restrições do Snes9x e dos arquivos herdados do firmware.

Mantenedor: **Felipe França**. Felivium é um projeto independente, sem afiliação com os projetos e marcas citados.


<details>
<summary>Dependências Rust (exatas no Cargo.lock)</summary>

Licenças abaixo conforme os metadados publicados das respectivas versões. Consulte também os avisos dos repositórios.

| Crate | Versão | Licença declarada |
| --- | --- | --- |
| [adler2](https://github.com/oyvindln/adler2) | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| [allocator-api2](https://github.com/zakarumych/allocator-api2) | 0.2.22 | MIT OR Apache-2.0 |
| [bitflags](https://github.com/bitflags/bitflags) | 1.3.2 | MIT/Apache-2.0 |
| [bitflags](https://github.com/bitflags/bitflags) | 2.13.2 | MIT OR Apache-2.0 |
| [cfg-if](https://github.com/rust-lang/cfg-if) | 1.0.5 | MIT OR Apache-2.0 |
| [core_maths](https://github.com/robertbastian/core_maths) | 0.1.1 | MIT |
| [crc32fast](https://github.com/srijs/rust-crc32fast) | 1.5.6 | MIT OR Apache-2.0 |
| [equivalent](https://github.com/indexmap-rs/equivalent) | 1.0.3 | Apache-2.0 OR MIT |
| [fdeflate](https://github.com/image-rs/fdeflate) | 0.3.7 | MIT OR Apache-2.0 |
| [flate2](https://github.com/rust-lang/flate2-rs) | 1.1.11 | MIT OR Apache-2.0 |
| [foldhash](https://github.com/orlp/foldhash) | 0.1.5 | Zlib |
| [fontdue](https://github.com/mooman219/fontdue) | 0.9.5 | MIT OR Apache-2.0 OR Zlib |
| [hashbrown](https://github.com/rust-lang/hashbrown) | 0.15.5 | MIT OR Apache-2.0 |
| [itoa](https://github.com/dtolnay/itoa) | 1.0.19 | MIT OR Apache-2.0 |
| [lazy_static](https://github.com/rust-lang-nursery/lazy-static.rs) | 1.5.1 | MIT OR Apache-2.0 |
| [libc](https://github.com/rust-lang/libc) | 0.2.191 | MIT OR Apache-2.0 |
| [libm](https://github.com/rust-lang/compiler-builtins) | 0.2.16 | MIT |
| [memchr](https://github.com/BurntSushi/memchr) | 2.8.4 | Unlicense OR MIT |
| [miniz_oxide](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide) | 0.8.9 | MIT OR Zlib OR Apache-2.0 |
| [miniz_oxide](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide) | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| [pkg-config](https://github.com/rust-lang/pkg-config-rs) | 0.3.34 | MIT OR Apache-2.0 |
| [png](https://github.com/image-rs/image-png) | 0.18.1 | MIT OR Apache-2.0 |
| [proc-macro2](https://github.com/dtolnay/proc-macro2) | 1.0.107 | MIT OR Apache-2.0 |
| [quote](https://github.com/dtolnay/quote) | 1.0.47 | MIT OR Apache-2.0 |
| [sdl2](https://github.com/Rust-SDL2/rust-sdl2) | 0.38.1 | MIT |
| [sdl2-sys](https://github.com/rust-sdl2/rust-sdl2) | 0.38.1 | MIT AND Zlib |
| [serde](https://github.com/serde-rs/serde) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_core](https://github.com/serde-rs/serde) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_derive](https://github.com/serde-rs/serde) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_json](https://github.com/serde-rs/json) | 1.0.157 | MIT OR Apache-2.0 |
| [simd-adler32](https://github.com/mcountryman/simd-adler32) | 0.3.10 | MIT |
| [syn](https://github.com/dtolnay/syn) | 3.0.10 | MIT OR Apache-2.0 |
| [ttf-parser](https://github.com/harfbuzz/ttf-parser) | 0.25.1 | MIT OR Apache-2.0 |
| [unicode-ident](https://github.com/dtolnay/unicode-ident) | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| [version-compare](https://gitlab.com/timvisee/version-compare) | 0.1.1 | MIT |
| [zlib-rs](https://github.com/trifectatechfoundation/zlib-rs) | 0.6.10 | Zlib |
| [zmij](https://github.com/dtolnay/zmij) | 1.0.23 | MIT |

</details>
