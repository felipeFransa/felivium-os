# Felivium Connect: instalar o sistema

A primeira instalação consiste em gravar uma base dArkOSen compatível num
cartão separado, iniciar a base no aparelho e acrescentar o Felivium como
entrada do menu Ports. O cartão de fábrica não é destino de instalação.
Não incluímos jogos, capas, BIOS, saves ou instalador USB nesta etapa.

## 1. Inspecionar e preparar no PC

Escolha a imagem de release e perfil de hardware (placa, tela e DTB).
Descompacte a imagem para .img e obtenha o SHA-256 da fonte confiável para
esse arquivo descompactado. Se o publicador só oferece o hash do .xz/.zip,
verifique o arquivo publicado antes de extrair e registre separadamente o
hash da imagem produzida. Verificar um hash não prova a autenticidade
de uma origem que não se conhece.

    cargo run --offline -- verificar-sistema --imagem BASE.img --sha256-imagem HASH

O Connect confere o hash e inspeciona a tabela de partições, sem montar
nada. Não trata imagem válida como prova de boot ou compatibilidade.
Com o binário ARM64 pronto, use o gerador Ports do launcher para produzir
o pacote e passe o resultado ao Connect:

    cargo run --offline -- preparar-sistema --imagem BASE.img --sha256-imagem HASH --pacote PACOTE_ARM64 --saida KIT_NOVO

O kit mantém a imagem base inalterada, guarda uma cópia verificada do
pacote-shell e um relatório de verificação. A saída é uma pasta local nova,
não um cartão montado. Considere espaço suficiente para copiar a imagem.

## 2. Gravar a base é uma ação separada

    cargo run --offline -- listar-discos

A lista mostra dispositivos e pontos de montagem; não seleciona nada.
Confirme fisicamente a identidade do leitor e do cartão de teste antes
de escrever. Na primeira versão, a gravação da imagem usa uma ferramenta
externa compatível, com confirmação própria. O Connect não tem comando
de formatação ou gravação bruta e não usa sudo.

## 3. Instalar o Shell depois do primeiro boot da cópia

Depois de inicializar a base na cópia, desligue com segurança e conecte
a partição de jogos dessa cópia ao PC. Confirme que é a cópia, não o
cartão original. Em seguida veja a prévia (não copia nada):

    cargo run --offline -- instalar-shell --kit KIT_NOVO --roms ROMS_DA_COPIA

A instalação requer um arquivo .felivium-cartao-teste na pasta de jogos,
com o conteúdo exato FELIVIUM-COPIA-DE-TESTE seguido de uma quebra de linha.
Esse marcador é intencional e só deve ser criado depois de identificar
o cartão descartável. Ele não atesta por si só a identidade do dispositivo.

    cargo run --offline -- instalar-shell --kit KIT_NOVO --roms ROMS_DA_COPIA --confirmar-cartao-teste

A operação não substitui arquivos existentes: copia apenas o executável
do Shell e a entrada do menu Ports, confere SHA-256, não altera partições
nem troca o menu padrão. Em seguida, ejete o cartão com segurança
e execute Felivium pelo menu Ports. O pacote atual abre a demo caso não
tenha catálogo configurado; os dados de jogos serão outra etapa.

## Verificação que já foi feita

    cargo test --offline

Testes passaram com uma imagem MBR e diretórios fictícios. Foram verificadas
a criação do kit, a recusa de hash incorreto, imagem sem partições, caminho
especial, instalação sem marcação e tentativa de sobrepor uma instalação
existente. Ainda faltam a imagem real selecionada, o launcher ARM64
compatível com ela e o teste em um cartão separado. Interface gráfica,
gravação bruta integrada e USB direto ficam para depois do primeiro fluxo.
