# Integração com RetroArch

O patch é baseado no RetroArch v1.22.2, commit `69a4f0ea1e8aaf442ae4858f2e7f2b31a1776576`.
Ele contém o menu, captura, conquistas Pokémon e alterações de integração do
checkout de teste. Não contém binários, núcleos ou recursos de jogos. A licença
do RetroArch e destas modificações é GPLv3 ou posterior: veja [COPYING](COPYING).

Em um checkout separado do [RetroArch oficial](https://github.com/libretro/RetroArch),
posicionado no commit acima, execute `git apply /caminho/para/felivium-menu-nativo.patch`.
As notas de configuração estão em [MENUS-0.0.1.md](MENUS-0.0.1.md).
