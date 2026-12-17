# Ferramentas do sistema independentes

O launcher oferece Aplicativos → Ferramentas: continuar o último jogo por
ID validado do catálogo, teste de controle, Wi-Fi, armazenamento e manutenção.
Não executa nenhum script fornecido pelo catálogo ou pelo Quick Mode antigo.
Continuar não força carregar estados nem grava autosave. Durante um jogo,
usar o menu de pausa do Felivium para salvar/carregar.

O Quick Mode antigo pode reutilizar a unidade firstboot para executar
lastgame.sh, e cria quickmode.sh; são caminhos distintos de simplesmente
desativar a interface antiga. Antes de instalar qualquer migração, rode
`python3 quick-mode.py --copia-do-sistema <cópia>`. Se houver um gancho
ou a leitura não for verificável, pare. Não apagar arquivos de jogo, histórico,
estados ou scripts à força. Não reativar o firstboot de expansão em cartão em
uso.

O gerador `preparar_tools.py` só produz em pasta nova (não instala) versões
dos atalhos de energia, Wi-Fi e Gerenciador Bluetooth a partir do firmware
exato identificado por SHA-256. A energia mantém a preferência original entre
suspender e desligar e não desmonta mídia no caminho de suspender. Wi-Fi e
Bluetooth mantêm a lógica de hardware, sem mandar reiniciar a interface antiga.
Ainda requer ensaio físico. Mapeamentos de compatibilidade dos emuladores não
são removidos.

O ZIP V1 do cartão instala apenas o launcher. Não incluir os scripts acima
como anexos esperando que atualizem o firmware. A parte privilegiada exige
instalação assinada separada, com pré-verificação e volta conjunta. Nenhuma
aplicação, alteração em fstab, permissões ou gravação do cartão está incluída
nestas ferramentas de preparação.
