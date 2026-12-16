# Conquistas Felivium: The Minish Cap

Três medalhas próprias, sem rede ou conta: Idioma de bolso (Jabber Nut),
Vento na garrafa (Gust Jar) e O coração da floresta (Elemento Terra).

O detector usa o rcheevos da cópia local do RetroArch e observa somente
a RAM. bash validar.sh testa transições, bits vizinhos, menu, restauração
de estado, ausência de acesso fora do bloco e medalhas já salvas (perfil
simulado). O motor devolve medalhas pendentes até a confirmação do
chamador. Nenhum jogo nem save pessoal foi aberto; imagem intacta.

python3 identificar_rom.py ARQUIVO.gba reconhece hashes de referência,
não habilita nada. A tradução ZMC v1.0 tem hash registrado publicamente,
mas isso não valida seu mapa de memória nem prova que é a versão do Felipe.
Falta verificar a ROM exata em partida, conectar o mapeamento do mGBA e
a gravação de progresso, e ligar a tela, som e aviso. Antes de empacotar,
validar com jogo e save de teste, Wi-Fi desligado, reinício e reabertura.

Fontes: [RAM](https://github.com/zeldaret/tmc/blob/master/linker.ld),
[save](https://github.com/zeldaret/tmc/blob/master/include/save.h),
[itens](https://github.com/zeldaret/tmc/blob/master/include/item.h),
[inventário](https://github.com/zeldaret/tmc/blob/master/src/playerUtils.c#L4097),
[hashes](https://retroachievements.org/game/559/hashes).
