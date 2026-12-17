# Troca do frontend herdado

Auditoria e protótipo, não instalados. Não exclua o frontend herdado antes
de testar as rotas equivalentes num cartão de teste físico.

## Onde entra hoje

- Imagem dArkOSen 11112026: inclui a unidade de serviço e o binário do
  frontend. O aplicativo não os baixa quando abre um jogo.
- Preparador antigo do Felivium: instala um redirecionamento de
  inicialização na unidade herdada. Primeiro boot, saída ou falha e resgate
  ainda podem ir ao frontend do firmware. A prova está nos scripts da
  imagem e no supervisor RC3.
- Funções do firmware: inicialização/ordenação de volume, recuperação da
  placa, troca de cartão, temas e PortMaster contêm referências ao
  serviço anterior. Núcleos RetroArch e emuladores não são esse frontend.
- As ferramentas de importação leem catálogos XML em disco. Não iniciam o
  frontend nem devem executar comandos provenientes desses catálogos.

## Sete superfícies, sem contar variantes de cada uma

Novas: primeira inicialização, gerenciador de Ports e revarredura/importação.
Completar: recuperação, armazenamento/SD2, controles e manutenção.

Esta pasta contém só o protótipo de recuperação, sem chamar o menu antigo.
A experiência de primeira inicialização, migração de boot e escolha física
de cartão ainda requerem integração e ensaio no aparelho.

## Critério para retirada

Confirmar em cartão de teste: primeira inicialização, liga/desliga,
falha e travamento do launcher, recuperação sem teclado, volta à versão
anterior, abrir jogo e voltar, um port real, escolha de cartão, mudanças
de controles reversíveis e restauração autenticada. Depois desativar o
serviço herdado e verificar que ele nunca abre. Só então retirar os
arquivos herdados da próxima imagem, preservando um backup separado e
as atribuições exigidas por licença. Não mexer em jogos, BIOS ou saves.

## Duas primeiras telas

- A interface gráfica isolada é o binário `felivium-boot-ui`. Usa a
  paleta Original. Compilar no Ubuntu com
  `cargo build --offline --bin felivium-boot-ui`.
- A inicialização mostra quatro estados verificáveis, nunca uma
  porcentagem calculada no escuro. `abrir-preparo.sh` consulta o
  verificador somente leitura. Não executa a expansão do firmware.
- A recuperação é um processo separado do launcher. `abrir-recuperacao.sh`
  usa o gráfico quando disponível e cai para o terminal se necessário.
  Só retorna o código correspondente à escolha confirmada.
- Os dois scripts e o supervisor permanecem nesta preparação separada.
  Nenhum serviço atual, partição ou cartão recebe esses arquivos agora.
- Para auditar o tema da categoria Ports, usar o preview do launcher
  `--preview-ports-original` com catálogo sintético. A categoria é
  uma aba da Biblioteca, não um menu de firmware.

Teste gráfico: quatro estados do preparo e tela de recuperação em
1024×768 no Ubuntu, confirmação de ações com eventos SDL sintéticos.
Teste do launcher: catálogo/categorias e preview com os arquivos locais
da compilação de referência. O material privado de arte não foi
incluído no Git.

## Composição independente (somente em cópia extraída)

1. Compile e valide os binários ARM64 `felivium-launcher` e
   `felivium-boot-ui`. Faça uma pasta local de pacote com esses executáveis,
   `felivium.service` e os sete scripts usados em runtime desta pasta.
   Não inclua arquivos de jogo, chave privada ou credenciais.
2. Use uma raiz de trabalho extraída de uma cópia descartável, nunca um
   ponto de montagem, o cartão, a raiz ativa ou a única imagem guardada.
3. Execute `python3 preparar_boot_independente.py --rootfs-offline <copia>
   --pacote-local-validado <pacote> --confirmar-copia-descartavel`.
   A composição habilita só Felivium, mascara o serviço anterior, preserva
   firstboot e recuperação da placa e reponta a ordem do ajuste de volume.
   A unidade anterior fica guardada para diagnóstico. Nenhum processo é iniciado.
4. `python3 testar_cli.py` verifica as alterações de unidade, preservação e
   rejeição de raiz ativa. `sh testar.sh` verifica os fluxos do supervisor.

Isso prepara a árvore de uma imagem, não uma imagem pronta para gravação
nem o atualizador assinado do cartão. Os binários herdados só deverão ser
removidos da distribuição após o teste físico de boot e resgate.

## Cópia gravável para testar boot e resgate

`launcher/tools/montar_imagem_independente.py` monta uma imagem NOVA a
partir da 0.0.1 auditada e do pacote ARM64 exato de `e138de8`. O fluxo
substitui o instalador do primeiro boot na FAT e retira dele o antigo
launcher, o wrapper antigo e o redirecionamento para o serviço herdado.
No primeiro boot, o serviço legado é bloqueado e a unidade independente é
preparada. O instalador confere o manifesto e o pacote; não volta para o
menu anterior se esses dados estiverem inválidos. O preparo original de
EASYROMS e os reinícios do firmware continuam sendo do firmware.

O montador aceita só arquivos comuns, exige saída nova e compara todos os
bytes fora da FAT, além do inventário e hashes internos da própria FAT. Não
muda kernel, DTB, emuladores, saves ou partições na imagem de origem. A
imagem de teste não é uma atualização instalável sobre o cartão atual:
**usar apenas um microSD de teste sem dados**, pois gravar a imagem e o
preparo inicial de EASYROMS apagam dados no cartão escolhido.

Os scripts de sistema que ainda referenciam o frontend antigo, a troca
de SD2 e a marca do assistente do firmware não são alterados nesta etapa.
O resgate gráfico e os controles ainda precisam ser provados no R36H.
