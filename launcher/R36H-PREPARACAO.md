# R36H Pro Max: da cópia ao primeiro teste do Felivium

## No Mac

- Se a unidade tiver mais de um cartão, identificar o de sistema e copiar separadamente o de jogos. Antes de copiar, desligar o R36H corretamente.
- Preservar uma **imagem bruta do cartão de sistema inteiro**, incluindo tabela de partições, boot e raiz Linux. Arrastar só os arquivos que o Finder mostra não é suficiente. Não aceitar ofertas de inicializar, formatar ou reparar o cartão.
- Guardar a imagem original no Mac (ou disco externo) e enviar uma cópia para uma pasta privada no Drive. Sem link público. Uma imagem inteira pode conter configurações pessoais; não mandar credenciais nem publicar o backup.
- Opcional, recomendado: anotar o SHA-256 com `shasum -a 256 "/caminho/R36H-original.img"`, e manter o .img com seu nome estável.
- Se os jogos estiverem em outro cartão, mandar a cópia desse conteúdo também, com pastas, saves, capas e gamelists. Não misturar arquivos de cartões diferentes antes do inventário.

## No Ubuntu

Auditar primeiro a cópia recebida. Não montar para escrita. O comando de inventário aceita arquivos e diretórios existentes; não monta nem grava cartão:

```sh
python3 tools/auditar_backup_r36h.py --imagem /caminho/R36H-original.img
python3 tools/auditar_backup_r36h.py --sistema /copia/rootfs --boot /copia/boot --jogos /copia/roms
```

Se houver hash do Mac, acrescentar `--sha256 HASH_DE_64_CARACTERES` ao primeiro comando. Confirmar a versão do sistema, partições e caminhos do RetroArch, núcleos e saves antes de definir o alvo da compilação. O inventário conta arquivos e não garante que todos sejam jogos válidos.

## Primeira versão do portátil

1. Preparar build ARM64 usando o conjunto de bibliotecas que o firmware real oferece. Não copiar bibliotecas, núcleos ou binários x86-64 do Ubuntu.
2. Manter a base que já dá boot e preservar as ROMs, capas, configurações por plataforma e saves. Não substituir o conteúdo por demos. Importar a biblioteca por caminhos reais e incluir só entradas de execução validadas.
3. Adicionar Felivium como opção na seção Ports da **cópia de trabalho**, com retorno ao EmulationStation. Nada muda no boot padrão inicialmente.
4. Testar exibição, áudio, D-pad, analógico, atalhos físicos (inclusive Menu/Fn + Select), abrir jogo, salvar, sair, reabrir e reiniciar. Avaliar desempenho e bateria direto no aparelho.
5. Só depois habilitar o menu de energia real e discutir Felivium como interface padrão e recuperação. A imagem original permanece fora das experiências.

O código do launcher já é executável no Ubuntu. Este procedimento não cria hoje uma imagem de distribuição nem substitui o firmware original.
