# Pausa de jogo do Felivium

A primeira integração roda no Ubuntu (SDL em X11/XWayland), em jogos GBA abertos
pelo próprio Felivium com RetroArch. No controle, Start + Select abre; no teste
de teclado, P. No painel: direcional ou analógico, A seleciona no momento de
soltar e B retorna. Sair e substituir o estado existente pedem confirmação.

- O painel só aparece depois que o RetroArch informa que o jogo pausou.
- O RetroArch recebe comandos por stdin de um processo filho, sem serviço
  de rede. O perfil é temporário e não grava configurações globais.
- Salvar e carregar usam um único slot do Felivium separado dos estados do
  RetroArch. O menu só confirma a gravação quando o arquivo aparece ou muda.
  O RetroArch 1.22.2 não confirma o resultado final do carregamento pelo pipe:
  o menu indica que a solicitação foi enviada, não que o núcleo concluiu.
  O perfil protege o SRAM de sobrescrita ao carregar um estado.
- Durante a pausa o jogo não avança; o início da combinação Start + Select
  ainda pode chegar ao jogo antes de a pausa ser reconhecida. O controle
  físico não foi validado neste teste virtual.
- No dArkOSen/R36H, permanece o menu nativo do RetroArch. A sessão do portátil
  usa a tela pelo DRM/KMS; sobrepor uma janela de desktop por fora do emulador
  não é seguro nesse caminho. Para a pausa própria no portátil, o próximo
  passo é implementá-la no processo gráfico do RetroArch e testar no aparelho.
  Esta alteração não atualiza a imagem candidata anterior.

Teste local:
```sh
SDL_VIDEODRIVER=x11 cargo run --offline
```

Teste automatizado: `tools/testar_pausa_x11.py` abre o launcher e o RetroArch
reais numa tela virtual isolada. Usa cópias de FireRed e LeafGreen, cada uma
com config, saves e estados temporários. Exercita abrir o jogo, pausar,
gravar, confirmar que o RetroArch leu o estado, retomar e sair pelo painel.
