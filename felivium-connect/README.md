# Felivium Connect

Primeiro núcleo do instalador no Linux, em Rust e separado do launcher do
console. Ainda é uma ferramenta local de terminal, não um aplicativo gráfico
nem gravador de imagens. Não requer SDL2, bibliotecas Rust externas ou sudo.

    cargo build --release --offline
    cargo run --offline -- verificar --pacote /pasta/pacote-arm64
    cargo run --offline -- preparar --pacote /pasta/pacote-arm64 --saida /pasta/local-nova

O pacote-fonte é a pasta criada por ../launcher/tools/preparar_port_r36h.py.
O Connect verifica o tipo/arquitetura declarados no ELF, calcula SHA-256,
pode conferir um SHA-256 conhecido (opção --sha256) e confere o arquivo
copiado. A saída inclui apenas o executável, a entrada de teste por Ports
gerada pelo Connect e SHA256SUMS. Não copia ROMs nem saves, não roda
scripts do pacote, não sobrescreve uma pasta existente e não inicia o
launcher do console no PC. A verificação não substitui uma assinatura nem
demonstra compatibilidade de SDL, glibc, permissões, vídeo ou controle.

O cartão original fica fora. O próximo insumo para uso real é o build
Felivium AArch64 compatível com a imagem dArkOSen escolhida. O fluxo de
gravação/instalação num cartão de teste é uma etapa separada, com destino
explicitamente escolhido e confirmação. Não exportar a partição usada
pelo console como armazenamento gravável via USB. Uma interface visual
pode usar Rust/SDL2 depois, mantendo este núcleo independente.

## Fluxo de instalação do sistema
Veja [INSTALAR-SISTEMA.md](INSTALAR-SISTEMA.md) para validar uma imagem,
montar o kit local e instalar a entrada Ports numa cópia explicitamente
marcada após o primeiro boot. A gravação bruta continua fora do Connect.
