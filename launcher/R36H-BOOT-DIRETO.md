# Felivium OS — candidato para boot direto

- Base oficial dArkOSen 11112026, verificada por SHA-256. O gerador não grava cartões.
- O primeiro boot conserva a expansão do firmware, que pode reiniciar mais de uma vez.
  Só depois abre o Felivium automaticamente pelo serviço original, sem passo pelo Ports.
- O EmulationStation original fica intacto. Voltar ao menu original encerra o Shell
  e passa o controle ao EmulationStation. Uma falha de abertura também retorna ao original.
  Para forçar o menu original no próximo boot de teste, crie o arquivo vazio
  `FELIVIUM-STOCK` na partição BOOT. Remova o marcador para voltar ao Felivium.
- O catálogo real ficará em `/roms/felivium/catalogo.json`. Prepare-o a partir
  da cópia privada dos jogos com `tools/preparar_catalogo_darkosen.py`.
  Copie os jogos e o catálogo **após** a primeira expansão de EASYROMS,
  que formata essa partição. Sem o catálogo local, a imagem abre o catálogo demonstrativo.
- Wi-Fi: Configurações → Internet ou Acesso rápido → Wi-Fi. Lista redes,
  permite usar perfis já salvos, redes abertas e WPA2/WPA3 pessoal.
  Uma nova senha é enviada ao NetworkManager por um pipe, sem argumento ou log;
  o perfil de senha nova é temporário, não persiste após reiniciar.
  Se o firmware tiver desligado o adaptador/driver por completo, primeiro
  habilite-o pelo gerenciador original; o Shell não força módulos, OTG ou rfkill.
  Redes ocultas, corporativas e portal cativo não estão integrados.
- RetroArch: PS1 (RetroArch32), GBA (mGBA), GB/GBC (Gambatte), NES (Nestopia)
  e SNES (Snes9x). O Quick Menu nativo ainda é usado em jogo. O menu próprio
  exige validar a transferência de tela/controle no hardware.
- Reiniciar/desligar pedem confirmação e dependem da autorização do sistema
  existente para o usuário do serviço. Não adicionamos sudo nem permissões;
  se o sistema recusar, o Shell informa e fica aberto.
- **Não gravar a candidata antes de confirmar o perfil da placa/tela** com a
  cópia BOOT do aparelho. A candidata não altera o DTB pré-selecionado da base.
  Boot, vídeo, controles, rede e retorno/saves precisam de teste físico.
- Guardar separadamente no Drive privado: imagem completa original e, após
  validar, imagem Felivium, cada uma com SHA-256. Não confundir a imagem original
  com a cópia das pastas de jogos. Conferir limites do Drive e espaço temporário
  antes de ler o cartão inteiro pelo Mac.

O gerador valida a imagem de origem, o ELF e o conteúdo inserido na FAT,
e compara byte a byte tudo que está fora da FAT. Não publica a imagem
nem inclui ROMs pessoais.
