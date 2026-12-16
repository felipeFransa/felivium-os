# Emuladores nativos do dArkOSen 11112026

A imagem oficial foi inspecionada offline com btrfs restore, sem montar nem executar seus binários. Em /etc/emulationstation/es_systems.cfg e nos arquivos ELF da própria imagem:

| Plataforma | Pasta da base | Núcleo escolhido | ABI |
|---|---|---|---|
| PS1 | /roms/psx | pcsx_rearmed_rumble | ARMHF, RetroArch32 |
| GBA | /roms/gba | mgba | AArch64 |
| GB | /roms/gb | gambatte | AArch64 |
| GBC | /roms/gbc | gambatte | AArch64 |
| NES | /roms/nes | nestopia | AArch64 |
| SNES | /roms/snes | snes9x | AArch64 |

mGBA é uma escolha presente na lista da release, não o primeiro item dessa lista (mGBA Rumble). ArmGBA também existe, mas não foi selecionado. SuFami Turbo não é importado como Super Nintendo; embora compartilhe o identificador SNES, a pasta é diferente.

RetroArch e RetroArch32 são, respectivamente, /opt/retroarch/bin/retroarch e /opt/retroarch/bin/retroarch32. Os arquivos oficiais lidos ficam em /home/ark/.config/retroarch/retroarch.cfg e /home/ark/.config/retroarch32/retroarch.cfg. Os dois usam gl, alsathread, udev, /roms/bios e resolvem saves/estados em ~/.config/retroarch/{saves,states}, organizados por núcleo e pelo diretório do conteúdo. O perfil não grava as configurações nativas e preserva os atalhos do sistema. Os scripts /usr/local/bin/retroarch e /usr/local/bin/retroarch32 da imagem contêm operações de terminal, netplay e/ou sudo; o Felivium chama o executável real diretamente, com os argumentos separados, sem copiar comandos do XML.

## Preparar o catálogo offline

Use a raiz já extraída, exclusivamente como fonte de verificação dos executáveis/núcleos. Use XML e biblioteca de uma **cópia**, e indique em --map qual caminho ela terá no aparelho:

    python3 tools/preparar_catalogo_darkosen.py \
       --runtime ../arm64-work/darkosen-11112026/runtime-emuladores \
       --sistemas ../arm64-work/darkosen-11112026/runtime-emuladores/etc/emulationstation/es_systems.cfg \
       --map /roms=/copia/jogos \
       --saida /pasta/nova/felivium-catalogo

O diretório acima guarda a extração verificada desta sessão. Para reproduzir a extração do arquivo Btrfs local, inclua na restauração os diretórios: /etc/emulationstation; /opt/retroarch/bin; /home/ark/.config/retroarch; /home/ark/.config/retroarch32. O importador valida SHA-256 das rotas escolhidas, lê exclusivamente dados, e escreve o catálogo, capas quando disponíveis e o pequeno arquivo de preferência da sessão. Para uma instalação de dois cartões, use o es_systems.cfg ativo e a pasta de origem correspondente; é possível fornecer --map /roms2=/copia/jogos2. Nunca renomeie ou mova jogos para fazer os caminhos encaixarem. Sem Pillow ou sem querer artes, use --sem-capas.

No pacote **novo** do Felivium, coloque o conteúdo dessa pasta ao lado do executável em ports/felivium. A entrada Ports lê catalogo.json nesse diretório. Não inclua ROMs, saves, BIOS ou arquivos privados em ZIP compartilhável. Não substitua arquivos do sistema nem grave o cartão original. Caso se use um catálogo simultaneamente no PC e portátil, gere dois arquivos distintos: estes caminhos são do aparelho.

Foi testado com seis jogos fictícios e o XML/binários reais extraídos: seis rotas, PS1 ARMHF, cinco AArch64, caminhos do portátil no JSON, e rejeição de uma raiz sem o runtime. Só no aparelho será possível validar compatibilidade do vídeo, controles, BIOS disponíveis, áudio e retorno ao launcher; saves reais não foram migrados.
