# Pausa do Felivium no RetroArch — segundo teste da 0.0.1

## Plano aplicado

1. Usar a pausa do mGBA/GBA como referência e manter o nome RetroArch visível.
2. Habilitar o painel de pausa para cada rota já existente: GB, GBC, NES,
   SNES e PS1. Não trocar núcleos nem copiar, converter ou mover saves.
3. Testar com cartuchos e executável sintéticos, sem ROMs comerciais nem BIOS
   proprietária para as cinco novas rotas.
4. Reunir o launcher e os dois frontends (AArch64 e ARMHF) no BOOT da mesma
   imagem de teste, com manifesto e checksum verificados.

## Como fica

- Start + Select abre a pausa; A executa o item e B retoma diretamente.
- Plataforma e crédito RetroArch no cabeçalho. Atalhos de busca/ajuda não
  mandam o usuário acidentalmente à interface genérica partindo da pausa.
- Retomar, Salvar estado, Carregar estado, contador de FPS e Sair do jogo.
  O PS1 conserva o submenu original de discos onde o núcleo o oferece.
  Captura de tela e painel de conquistas do piloto de Pokémon não mudam.
- O launcher usa o núcleo e os caminhos originais dos cinco sistemas, com
  um overlay temporário por sessão. O perfil do mGBA/GBA permanece isolado.
  As configurações globais do RetroArch não são editadas.
- Para diagnóstico, a marca `FELIVIUM-STOCK-RA` na partição BOOT continua
  desabilitando os frontends de teste e selecionando os originais. O submenu
  de discos e diálogos nativos conservam a identidade do RetroArch.

## Verificações

| Sistema | Núcleo no firmware | Verificação isolada |
| --- | --- | --- |
| GB | Gambatte AArch64 | Painel Grafite, quadro congelado, B, reabertura e execução no núcleo ARM original. |
| GBC | Gambatte AArch64 | Mesmo fluxo, com cartucho sintético GBC e rota de catálogo independente. |
| NES | Nestopia AArch64 | Mesmo fluxo, com cartucho sintético NES; núcleo ARM original executado. |
| SNES | Snes9x AArch64 | Mesmo fluxo, com cartucho sintético SNES; núcleo ARM original executado. |
| PS1 | PCSX-ReARMed Rumble ARMHF | Painel e retorno B no Ubuntu com a variante PCSX-ReARMed x86; QEMU com o núcleo ARMHF exato executou a amostra HLE, pausou, retomou, salvou/carregou e terminou sessão limitada normalmente. |

Visual 1024 × 768 no Ubuntu/Xvfb; ARM sem vídeo físico no QEMU. Teste também
cobriu as rotas e a preservação dos caminhos de save na configuração,
a navegação do launcher e a regressão dos doze troféus de Pokémon.
O teste físico, incluindo controles, vídeo, áudio, troca real de disco do
PS1 e desempenho, continua necessário. Uma caixa de diálogo nativa ou o
menu de recuperação pode mostrar o visual original por intenção.

No SNES, o teste artificial com vídeo nulo e sem thread caiu também no
RetroArch original. Com vídeo em thread, como no perfil normal do firmware,
ambos terminaram 100 quadros com saída limpa. O teste visual no Ubuntu ainda
confirmou B, salvar/carregar e sair para GB, GBC, NES e SNES.
O RetroArch ARMHF é compactado na partição BOOT por espaço; na primeira
inicialização, ele é descompactado para o executável original validado.

## Captura nas seis plataformas

Capturar tela aparece imediatamente acima de Sair do jogo. O launcher
usa a mesma pasta examinada em Aplicativos > Galeria. O RetroArch grava
um PNG do quadro do núcleo com a pequena assinatura Felivium, sem o
menu em cima, e confirma o resultado após salvar o arquivo. O modo
limpo depende do buffer de software; se ele não estiver disponível,
o menu avisa que não conseguiu capturar, em vez de salvar o overlay.

GB, GBC, NES, SNES e PS1 produziram dois PNGs distintos no teste visual
com conteúdo sintético; as cinco capturas foram abertas na Galeria.
O PS1 ARMHF original também teve um PNG 640×480 confirmado em QEMU.
O GBA conserva o caminho de captura que já foi validado no piloto.
O teste físico do botão, da tela e do aviso ainda não foi feito.
