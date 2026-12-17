# Felivium Connect via Wi-Fi

O Ubuntu e o portátil precisam estar na mesma rede privada: o PC também pode
estar ligado por Ethernet ao mesmo roteador. Não abra portas no roteador nem
publique o receptor na internet. Esta é uma transferência local, sem conta
ou serviços de nuvem.

1. No **Felivium compatível**, abra Aplicativos → Ferramentas → Receber por Wi-Fi.
   Deixe a tela aberta. O receptor só inicia nessa tela, sem acesso de root.
2. No Ubuntu, rode `./Conectar-Ubuntu.sh` (Python 3 e Tkinter) e informe
   o endereço mostrado no console. Use a porta mostrada, normalmente 8743.
3. Os dois lados mostram o mesmo código temporário ou a sessão não deve
   prosseguir. Confirme com A no console e depois confirme no PC que viu
   o mesmo código. Aceite apenas o pedido do seu PC.
4. Escolha e envie um arquivo de até 2 GiB. O console recebe em
   `/roms/felivium/recebidos`, sem executar ou importar o arquivo.
   Pode criar uma subpasta de recibo em exFAT antigo para nunca sobrescrever.
   Na volta, B encerra o receptor. Também fecha sozinho após dez minutos.

O receptor vem embutido no launcher ARM64 via Python 3/OpenSSL da base.
A versão normal já instalada não tem essa opção. Sem um launcher
compatível instalado, o app de PC pode abrir, mas não tem a quem enviar.
Não grava imagens, não ativa SSH, não mexe em jogos/saves existentes e
não depende de USB. O aceite e a comparação dos códigos são necessários
mesmo quando os dois dispositivos estão na mesma rede.

Testes no Ubuntu: `python3 -B test_connect_e2e.py` usa loopback,
certificados temporários e arquivo fictício. `python3 -B test_connect_gui.py`
requer uma sessão gráfica. O teste físico de Wi-Fi, exFAT e controle no
R36H é separado.
