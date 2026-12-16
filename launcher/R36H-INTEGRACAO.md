# Integração do Felivium como port no dArkOSen

Referência local inspecionada: `dArkOSen-R36S`, commit `28f5427`.
O clone contém a entrada systemd de EmulationStation, o script intermediário
do RetroArch, um executável RetroArch AArch64 e um núcleo armGBA AArch64.
O catálogo atual do Ubuntu usa mGBA x86-64. Não copiar esse núcleo nem as
configurações de tentativa do PC para o portátil. O conteúdo do Git não é uma
imagem inicializável do cartão e não confirma o firmware instalado no aparelho.

## Contrato do pacote

- A árvore de teste é criada em uma pasta nova no PC com
  `python3 tools/preparar_port_r36h.py --binario /caminho/felivium-arm64 --saida /caminho/pasta-nova`.
- Ela contém uma entrada de menu Ports e o binário Felivium. O teste inicial
  usa o catálogo de demonstração embutido e não precisa de jogos do backup.
- A entrada executa apenas o Felivium, sem comandos de energia, sudo, alteração
  de clocks, inicialização automática ou chamadas a scripts vindos do cartão.
- Um catálogo criado para o aparelho fica ao lado do binário e aponta para os
  caminhos reais dos jogos e núcleos. O catálogo de desenvolvimento permanece
  no Ubuntu. Os jogos e saves existentes não devem ser movidos ou renomeados.
- Primeiro: obter um build AArch64 compatível com a glibc, SDL e drivers da imagem
  de teste. Depois: checar se a janela abre e retorna ao EmulationStation;
  para abrir jogos, confirmar quem controla a tela e os caminhos da configuração
  nativa do RetroArch. Se a cópia de firmware usar outro layout, o inventário
  identifica as diferenças antes de definir o catálogo final.
- Somente depois dos testes físicos, transformar o Felivium no menu padrão.
