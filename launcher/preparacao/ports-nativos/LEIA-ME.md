# Ports nativos do firmware

Halo é o primeiro piloto. A preparação extrai os arquivos do commit fixado do dArkOSen para um candidato local, registra Halo na mesma categoria Ports dos consoles e preserva o catálogo recebido. Não instala no cartão, não distribui conteúdo do disco e não altera a inicialização. Use o catálogo do destino como entrada no dia de instalar; o catálogo resultante conserva os mesmos caminhos relativos e deve ficar no mesmo diretório do anterior. Na mídia do R36H, a pasta do port vai em /roms/ports/felivium/halo-ce.

O adaptador não importa o script de abertura do firmware: preserva o limite de clocks escolhido para o aparelho e não chama EmulationStation, sudo ou PortMaster. O mapeamento usa SDL e o banco do hardware, a confirmar fisicamente. Com uma única imagem própria ISO/XISO de Xbox, o extrator prepara os mapas; não remove a imagem. Use o modo offline no primeiro teste. Créditos e avisos vão com o candidato: [dArkOSen](https://github.com/djparentx/dArkOSen-R36S) e [port ARM64/OpenCE](https://github.com/kirklandsig/halo-ce-anbernic-rg35xx).

Outros pacotes no mesmo firmware:
- Super Mario Galaxy usa Petari e precisa do disco de Wii EUA rev. 0 convertido para RVZ e do runtime de controles. É o próximo candidato nativo.
- Bully precisa do APK Android ARM64 1.4.311. O script herdado altera zram, swap e clocks; portar a entrada sem aplicar esses ajustes globais.
- Minecraft Bedrock precisa de APK Android próprio. O script de origem lê configurações antigas e toma controle de serviços e permissões; não copiar esse script para o Felivium.
