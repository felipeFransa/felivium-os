# Identidade do sistema Felivium

Este gerador prepara oito bitmaps nos quatro perfis do seletor de modelos,
uma cópia do expansor em português e o título Plymouth. Usa as duas artes
Felivium já aprovadas e não muda as dimensões exigidas pelo bootloader. Nos
arquivos de 1024 × 768 (perfil atual), preserva as artes byte a byte. No
expansor muda só cinco mensagens, não comandos, tempo, partições ou progresso.
A identificação Debian, os créditos do firmware, kernel e DTBs ficam como estão.

É uma saída de preparação, não um instalador. A expansão original não deve
voltar a rodar em um cartão em uso. As artes e o título preparados aqui ainda
não foram gravados no microSD. A integração futura deve conferir o perfil e
trocar só os arquivos autorizados; o título do Plymouth fica no sistema Linux
e não pode ser instalado pela atualização V1 do launcher.
