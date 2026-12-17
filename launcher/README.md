# Felivium Launcher

## Guia principal

Veja o [README principal](../README.md) para o estado da 0.0.1 e os [créditos e licenças](../CREDITOS.md). Os detalhes de protótipos anteriores abaixo são mantidos como notas de desenvolvimento; não são a lista de recursos da imagem atual.
Protótipo do launcher para Ubuntu. Requer Rust, Cargo, pkg-config e SDL2 (libsdl2-dev).
```sh
cargo run
```
Use ← para Mario Kart, → para Sonic e Esc para sair. O catálogo inicial tem demonstrações locais, não os jogos comerciais.
Teste sem precisar abrir uma janela na sessão gráfica:
```sh
SDL_VIDEODRIVER=dummy cargo run -- --smoke-test
```

A tela inicial tem quatro cartões demonstrativos. Em Detalhes, Jogar demo abre a sessão de teste.

## Navegação entre telas
- M ou Tab abre/fecha o menu lateral; ↑/↓ escolhe e Enter confirma.
- F1/F2/F3 vão para Início/Biblioteca/Aplicativos.
- Na biblioteca, Z/C alterna filtros, / abre a busca, Enter abre detalhes.
- Nos detalhes, F alterna favorito nesta sessão; Esc volta. Jogos, aplicativos,
  desligamento e dados de tempo/conquistas ainda não estão integrados.

## Sistema (protótipo)
- F4 abre Configurações, F5 abre Felivium Store e F6 alterna Acesso rápido.
- No Acesso rápido, ↑/↓ escolhe e ←/→ ajusta. No Ubuntu com PipeWire e wpctl,
  Volume controla a saída padrão em passos de 5%, sem desmutar nem amplificar
  acima de 100%. Sem saída, aparece Indisponível.
- Brilho lê o backlight Linux e ajusta a tela só se houver um único controle
  e o usuário tiver permissão. Nas reduções, há piso de 10% (arredondado
  para cima no hardware); o Shell nunca manda apagar a tela. Sem suporte,
  o valor é Indisponível; sem permissão, fica Somente leitura.'
- O Acesso rápido mostra CPU, RAM e temperatura quando disponíveis.
  Bateria é de leitura no cabeçalho, Acesso rápido e Sistema → Energia.
  Atualiza a cada 15 s; não estima autonomia. Wi-Fi e ações de energia
  no sistema continuam sem integração.
- Em Sistema → Geral → Animações, A alterna e salva a preferência em
  felivium/settings.json no diretório de configuração do usuário
  (XDG_CONFIG_HOME ou ~/.config). Ela é reaplicada ao reabrir o launcher.
- Teste de volume sem afetar a saída real: dbus-run-session -- python3 tools/testar_shell_isolado.py.
- Na loja, ←/→ alterna abas, / busca no catálogo de exemplo e ↑/↓ navega.
  Não há downloads, fontes de pacotes ou instalações conectados.

L1/R1 no controle SDL2 ou Q/E no teclado alternam Início, Biblioteca, Apps e Sistema. As setas continuam selecionando os jogos no Início.

## Controle no PC
- Direcional e analógico esquerdo navegam; A confirma e B volta. B no Início não encerra o launcher.
- Start + Select abre o Menu lateral; Select sozinho abre o Acesso rápido ao soltar.
- L2/LT e R2/RT alternam categorias na Biblioteca; X marca favorito nos Detalhes.
- L1/R1 continuam trocando de aba.

## Catálogo local, demo e RetroArch
- Edite `catalogo.json` ou passe outro arquivo com `cargo run -- --catalog /caminho/catalogo.json`.
- `home` lista os quatro IDs em destaque; `games` tem nome, plataforma, categoria, capa em RGB e tipo de execução.
- As entradas iniciais usam `"launch": {"kind":"demo"}`. Abra um cartão e pressione A no botão Jogar demo. **B** (ou Esc) encerra a demo e retorna à mesma seleção.
- Para um jogo próprio com RetroArch instalado como executável `retroarch`, use `"launch": {"kind":"retroarch","rom":"jogos/exemplo.zip","core":"/caminho/core_libretro.so"}`. O core precisa ser compatível com o jogo e com a arquitetura. Caminhos relativos partem da pasta do catálogo.
- Para entrada sem execução, use `"launch": {"kind":"unconfigured"}`. O Felivium não baixa ROM, não instala núcleo, não lê o Drive e não executa comandos arbitrários do JSON.

## Energia

Abra o menu lateral com Start + Select e escolha **Energia**. Reiniciar e
desligar pedem confirmação. **Avançado → Abrir recuperação Felivium** só
fica disponível sob o serviço independente; não abre outro frontend.
No Ubuntu, as ações de energia são simulações.

- **Biblioteca → Reexaminar** pré-visualiza arquivos avulsos de rotas conhecidas.
  Após confirmar, inclui os resultados só na sessão, sem alterar o catálogo.
- **Configurações → Controles → Testar controle** mostra botões e analógicos,
  sem gravar mapeamentos. **Armazenamento** consulta o cartão montado.
- **Aplicativos → Atualizações → Manutenção** verifica o pacote local sem instalar.
- **Ports** fica junto dos consoles. O catálogo só abre entradas locais
  previamente cadastradas e verificadas.

## Pausa lateral (demonstração)

Em qualquer jogo marcado como demo, **Start + Select** abre o menu do Felivium OS
sobre o jogo, com Retomar, Salvar estado, Carregar estado e Sair do jogo.
A demo guarda um estado apenas em memória, descartado ao encerrar.
Sair pede confirmação com Cancelar selecionado. No RetroArch, o atalho
ainda abre o menu do próprio emulador; este painel não controla ROMs reais.

## Continuar jogando

Depois de sair normalmente do RetroArch, o último jogo real fica em primeiro no
Início. Com ele selecionado, pressione **A** para reabrir direto. O Felivium
guarda só o identificador em `catalogo.felivium-recentes.json`, ao lado do
catálogo. Isso não cria nem carrega save states: o save continua sendo o do jogo
ou do emulador. As demonstrações não substituem o último jogo real.

## Capas locais
O campo opcional `artwork` aponta para um PNG relativo à pasta do catálogo,
por exemplo `assets/capas/gba/firered.png`. PNGs estáticos de até 512 × 512
são carregados localmente. Se a capa faltar, a interface mostra o cartão de cor.
As duas capas de Pokémon são do acervo Libretro Thumbnails para Game Boy Advance.

No Ubuntu, Start + Select também abre o Menu Rápido do RetroArch em sessões iniciadas pelo Felivium. A configuração extra não substitui retroarch.cfg. Use Retomar ou Sair do RetroArch; fechar só o conteúdo não encerra o emulador. No R36H, a meta é Menu/Fn + Select, ainda a validar no aparelho.

### Importação local de GBA (primeira etapa)

Com o lançador fechado, coloque arquivos .gba em jogos/gba/ e abra novamente.
O catálogo do Ubuntu varre essa pasta na inicialização, não copia nem modifica os jogos,
e não precisa de internet. Detecta Pokémon FireRed/LeafGreen pelo código GBA;
para outros, usa o nome do arquivo. Traduções e hacks não são identificados automaticamente.
O importador aceita arquivos soltos com cabeçalho GBA válido, não ZIPs ou links simbólicos.
Outras plataformas continuam no catálogo manual até a integração com o backup.

As capas locais ficam em assets/capas/gba/. Para outro jogo, use um PNG com
o mesmo nome da ROM, trocando .gba por .png. Sem PNG válido, o cartão mostra o nome
e o jogo continua disponível. As duas capas Pokémon existentes são associadas automaticamente.
As demonstrações da Biblioteca continuam sendo demonstrações, não jogos importados.

Teste local: compile com cargo build --offline e execute python3 tools/testar_biblioteca_gba.py.
O teste Ubuntu usa cópias temporárias do FireRed e LeafGreen, compara a Biblioteca
com e sem capa e checa o estado do RetroArch em execução, pausado e retomado.
A pausa de teste usa stdin, sem porta de rede e sem configuração global. A confirmação
usa os metadados mGBA instalados: GET_STATUS falhou quando esses metadados não foram
resolvidos em uma sessão isolada. O atalho físico, o overlay sobre jogos reais e o R36H
ainda não foram validados por esse teste; o Menu Rápido do RetroArch continua inalterado.
