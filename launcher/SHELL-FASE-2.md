# Felivium Shell | Fase 2

A base é o launcher Rust/SDL2 que já roda no Ubuntu. O trabalho do Shell
começa no PC agora, sem aguardar o backup. O teste físico é uma validação
das funções do portátil, não uma condição para começar. Não existe
migração de projeto, fork obrigatório do RetroArch ou mudança de boot nesta fase.

## Estado verificado

- Pronto no PC: navegação por controle, Biblioteca GBA, capas opcionais,
  abertura de Pokémon via RetroArch e retorno ao launcher.
- Pronto nesta etapa: o Acesso rápido amostra carga total de CPU, RAM em uso
  e um sensor de CPU quando disponível. A leitura é passiva e só atualiza a
  cada segundo enquanto o painel estiver aberto. Valor indisponível é '—'.
- Pronto no Ubuntu: preferência de animações persistente e volume da saída
  padrão integrado ao PipeWire. Testes usam saída virtual e perfil temporário.
- Brilho: integração Linux pronta para um único backlight com permissão.
  Ajuste e limite verificados em tela simulada. Não há backlight exposto
  neste PC; falta validar nível, permissões e legibilidade no R36H.
- Bateria de leitura: cabeçalho, Acesso rápido e Sistema → Energia mostram
  porcentagem e estado do Linux, sem estimar autonomia. Falta teste físico.
- Interface presente, integração pendente: ações de Energia (exceto reiniciar
  o launcher), rede, armazenamento, Loja e apps.
- Pausa: o painel visual funciona na demo. O RetroArch confirmou pausa e
  retomada dos Pokémon separadamente; o painel em jogo, a propriedade da
  tela e o bloqueio de entrada para o emulador ainda não foram combinados.

## Ordem de trabalho

1. Configurações reais: salvar animações e conectar volume já foi testado
   no Ubuntu. O controle de brilho já usa o backlight do Linux: falta
   validar no aparelho e ler energia/bateria. O Ubuntu
   deste PC não expõe backlight nem bateria em /sys/class; não simular
   leitura real e não supor que os caminhos do PC servem no R36H.
2. Sessão de jogo: ligar Retomar/Sair ao emulador quando o caminho for
   validado. Confirmar que D-pad, analógico e os botões do menu não agem no
   jogo enquanto o painel está aberto. Testar saves em diretório de teste
   e guardar o Menu Rápido do RetroArch como alternativa.
3. Energia e armazenamento: mostrar dados reais, testar confirmação com
   Cancelar como padrão e ligar reiniciar/desligar somente no portátil
   validado. No Ubuntu, manter as ações de energia do sistema simuladas.
   Voltar ao menu original deve continuar possível no R36H.
4. Na cópia do microSD: testar vídeo, controle, áudio, brilho, saves e saída
   com o ARM64 compilado para a base do console, sem substituir a
   inicialização de fábrica. Só a fase do OS empacota a imagem de boot.
5. Rede, downloads, Loja e apps ficam para depois do fluxo essencial.

O Felivium Core começa como uma camada pequena dentro do Rust. Um serviço
separado só vale se houver uma necessidade concreta de isolamento,
permissões ou comunicação externa.

## Repetir

- Abre o painel: Select no controle com o launcher em execução.
- Smoke sem tela: SDL_VIDEODRIVER=dummy cargo run --offline -- --smoke-test
- Amostra do Linux: cargo run --offline -- --inspect-shell

## Paridade com o menu original

Ver EMULATIONSTATION-PARIDADE.md para o inventário e a ordem de integração.
