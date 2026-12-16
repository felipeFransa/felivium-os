# Primeiro lote de plataformas: Felivium no R36H

Direção do Felipe: focar no básico conhecido antes de abrir a lista completa.
O perfil público RK3326 é uma referência de formatos e emuladores, não uma
garantia de que todos os sistemas ou jogos estão instalados no cartão dele.

| Prioridade | Plataforma | Integração no Felivium | O que falta fora do PC |
|---|---|---|---|
| 1 | GBA | Importa XML e capas; usa mGBA no Ubuntu. FireRed e LeafGreen executados em sessões isoladas. | Selecionar o núcleo ARM da imagem. O checkout de referência contém armGBA; não usar o mGBA x86-64 no portátil. The Minish Cap PT-BR é um exemplo que Felipe já jogou no R36H. |
| 2 | PS1 | Importa arquivos de disco e agrupamentos CUE/M3U; tem rota para RetroArch com núcleo explícito ou DuckStation escolhido, sem executar comandos da lista antiga. | Identificar o emulador, BIOS e caminho de saves que já funcionam na unidade. A presença do DuckStation ARM64 no clone não valida a sessão no aparelho. |
| 3 | SNES | Importa metadados e arquivos do sistema, inclusive com origem em SD2; núcleo selecionado explicitamente. | Vincular o núcleo instalado na imagem. A Link to the Past é o exemplo já visto no aparelho; não confundir sua versão SNES com o port GBA. |
| 4 | GB, GBC, NES | O importador aceita essas plataformas no lote básico; usa a mesma rota RetroArch com núcleos explicitamente fornecidos. | Confirmar as pastas, núcleos e jogos presentes nas fotos/XMLs. Sem núcleo indicado o jogo aparece como “Emulador pendente”. |

Neo Geo / KOF 2003 fica anotado como exemplo jogado no R36H, mas fora
deste lote até a próxima lista. Também ficam de fora N64, PSP, Dreamcast,
DS e outros; não instalar emuladores novos nem ampliar a lista por conta própria.

## Como usar no Ubuntu ao receber os dados

- Exemplo de importação de uma cópia de dados (o caminho do XML é de exemplo):
  python3 tools/importar_emulationstation.py --sistemas /copia/es_systems.cfg --map /roms=/copia/roms --map /roms2=/copia/roms2 --saida /copia/importado-felivium
- Acrescente --metadata-only para pré-visualização por XML sem ROMs; nada pode ser executado nesse modo.
- No perfil Ubuntu, para GBA pode-se indicar explicitamente:
  --retroarch-core gba=/usr/lib/x86_64-linux-gnu/libretro/mgba_libretro.so
- Abra: cargo run --offline -- --catalog /copia/importado-felivium/catalogo.json
- O importador não copia jogos, não altera o backup e não executa comandos do XML. Favoritos novos são salvos ao lado do catálogo Felivium.
- Referências: [perfil público dArkOS RK3326](https://github.com/christianhaitian/dArkOS/blob/master/Emulationstation/es_systems.cfg.rk3326), [formatos de ROM e BIOS no ArkOS](https://github.com/christianhaitian/arkos/wiki/ArkOS-Emulators-and-Ports-information).
