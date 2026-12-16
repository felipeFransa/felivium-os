# Felivium OS — imagem de teste: pausa e FPS

A imagem de teste nova mantém a base oficial dArkOSen 11112026 e a abertura
direta no Felivium. O arquivo anterior permanece como referência. Não é um
backup do cartão do Felipe e não contém seus jogos.

## O que muda

- Launcher com limite de renderização de até 60 quadros por segundo e sem
  redesenho contínuo quando o menu está parado.
- Configurações → Áudio → Sons de navegação, ligados por padrão: três sinais curtos e originais para mover, confirmar e voltar. Só o launcher emite esses sinais e libera a saída de áudio antes do jogo.
- Configurações → Tela → Contador de FPS, ligado por padrão. A opção do
  Shell fica salva e é aplicada na próxima sessão RetroArch.
- Pausa nativa Felivium em GBA com mGBA no ARM64: Retomar, Salvar estado,
  Carregar estado, Contador de FPS, Sair do jogo. O menu usa o mesmo processo
  gráfico do RetroArch, e o launcher libera a tela antes de iniciar o jogo.
- O menu nativo também é limitado a até 60. O contador compacto aparece
  somente durante o jogo; o menu mantém o botão ligado/desligado.
- O GBA continua na cadência original do núcleo; o perfil usa sincronização
  de áudio e vídeo e não força o jogo a 30 FPS.
- A execução experimental usa saves e estados separados em
  `/home/ark/.local/share/felivium/retroarch-teste`. Não mistura com os
  saves importados do RetroArch original.

## Recuperação e teste

- No primeiro boot, não interromper a expansão normal da base. Ela pode
  reiniciar. Só carregar jogos na partição EASYROMS depois disso.
- Para usar o RetroArch original mantendo o Felivium, crie um arquivo vazio
  `FELIVIUM-STOCK-RA` na partição BOOT e reinicie. Em uma falha com saída
  de erro, o launcher também tenta o RetroArch original automaticamente.
- Para voltar a iniciar no EmulationStation, crie `FELIVIUM-STOCK` na BOOT.
- Confirmar placa/DTB com a cópia do cartão antes de gravar qualquer mídia.
- No R36H: testar FireRed ou LeafGreen → Start + Select → confirmar que a
  imagem do jogo ficou congelada → salvar → retomar → carregar → desligar
  o FPS → Sair → confirmar retorno e passagem a outro jogo.
- Se falhar: anotar a etapa e guardar logs; o primeiro comportamento de
  recuperação deve ser voltar ao RetroArch original, não regravar tudo.

O menu foi ensaiado com RetroArch v1.22.2 nativo no Ubuntu e cópias locais
de jogo. Os ELF ARM foram conferidos contra a base. Emulação no QEMU e
comparação da imagem não substituem o teste de áudio, tela, controle e
ritmo no console real. Não medir bateria pelo FPS da tela virtual.
