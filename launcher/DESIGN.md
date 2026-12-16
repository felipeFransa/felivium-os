# Design do Felivium

- Área lógica: 1024 × 768, 4:3 horizontal.
- Fundo #10151E, painel #1B2532, primária #8ED3FF, texto #F1F5F9, secundária #91A5B1.
- Inter regular e negrito. DejaVu Sans cobre símbolos que faltam na Inter.
- Alvos de tipografia: títulos 32–48 px, texto 22–28 px, apoio 18–20 px.
- Alvos de layout: margens de 32 px, grade de 8 px, raios de 8–12 px.
  A tela inicial e as primeiras telas ainda mantêm parte da geometria da primeira versão.
- Transições em 180 ms, desativáveis na sessão; gradientes leves.
- O padrão futuro de ícones é Lucide. Os símbolos atuais são provisórios.
- Renderização SDL2. Meta de 60 FPS no portátil, não medida no hardware.

### Cor da ação de jogo

\`Jogar\` e \`Continuar jogando\` usam o verde \`#73CA8B\`, com texto escuro \`#12291B\`, independentemente do tema. \`Abrir\` mantém a cor do tema porque só abre a ficha do jogo.

### Temas do sistema
Sistema → Geral → Tema contém exatamente Original e Grafite. Grafite é o
padrão; a escolha fica em settings.json. A pausa nativa Felivium usa a mesma
paleta na próxima sessão GBA. O verde de Jogar não depende do tema.
