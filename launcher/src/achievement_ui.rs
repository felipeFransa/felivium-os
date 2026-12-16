use super::*;

const TROPHIES:[(&str,&str,&str,Color);3]=[
    ("Idioma de bolso","Pegue o Jabber Nut para entender os Minish.","Bronze",Color::RGB(215,157,122)),
    ("Vento na garrafa","Encontre o Gust Jar no primeiro templo.","Prata",Color::RGB(183,203,216)),
    ("O coração da floresta","Obtenha o Elemento Terra.","Ouro",Color::RGB(230,202,121)),
];

pub(super) struct View{list:bool,selected:usize,detail:bool,game:usize, progress:[Option<u8>;2]}
impl Default for View {
    fn default()->Self{
        Self{list:false,selected:0,detail:false,game:0,progress:[
            load_progress("firered.trofeus"),load_progress("leafgreen.trofeus")
        ]}
    }
}
fn load_progress(name:&str)->Option<u8>{
    use std::io::Read;
    let file=std::fs::File::open(crate::media_dir("conquistas")?.join(name)).ok()?;
    parse_progress(file.bytes().take(3).collect::<Result<Vec<_>,_>>().ok()?.as_slice())
}
fn parse_progress(bytes:&[u8])->Option<u8>{
    match bytes { [b'1',bits] if *bits<=63 => Some(*bits), _=>None }
}
const P_NAMES:[&str;2]=["Pokémon FireRed","Pokémon LeafGreen"];
const P_TIERS:[(&str,Color);3]=[
    ("Bronze",Color::RGB(215,157,122)),("Prata",Color::RGB(183,203,216)),("Ouro",Color::RGB(230,202,121)),
];
const P_ROWS:[(&str,&str,usize);6]=[
    ("Primeiro parceiro","Receba o Pokémon inicial.",0),
    ("Começo de Pedra","Vença Brock e ganhe a primeira insígnia.",0),
    ("Caderno de Campo","Registre 30 espécies de Kanto como obtidas.",1),
    ("Marca da Versão","",1),
    ("Rumo à Liga","Reúna as oito insígnias.",1),
    ("Campeão de Kanto","Vença a Liga e chegue ao Hall da Fama.",2),
];
fn poke_description(game:usize,row:usize)->&'static str {
    if row==3 { ["Registre Growlithe na Pokédex.","Registre Vulpix na Pokédex."][game] } else {P_ROWS[row].1}
}
impl View {
    pub(super) fn list()->Self{Self{list:true,..Self::default()}}
    pub(super) fn key(&mut self,key:Keycode)->bool{
        match key {
            Keycode::Escape if self.detail=>self.detail=false,
            Keycode::Escape if self.list=>self.list=false,
            Keycode::Escape=>return false,
            Keycode::Return|Keycode::KpEnter if !self.list=>self.list=true,
            Keycode::Return|Keycode::KpEnter=>self.detail=!self.detail,
            Keycode::Left if !self.list=>{self.game=(self.game+2)%3;self.selected=0;},
            Keycode::Right if !self.list=>{self.game=(self.game+1)%3;self.selected=0;},
            Keycode::Up if self.list && !self.detail=>self.selected=self.selected.saturating_sub(1),
            Keycode::Down if self.list && !self.detail=>self.selected=(self.selected+1).min(if self.game==0{TROPHIES.len()-1}else{P_ROWS.len()-1}),
            _=>{},
        }
        true
    }
}
fn trophy(c:&mut Canvas<Window>,x:i32,y:i32,k:u32,tone:Color)->Result<(),String>{
    const ROWS:[u16;13]=[0x0ff8,0x7fff,0x4ff9,0x4ff9,0x2ff2,0x1ffc,0x07f0,0x03e0,0x01c0,0x01c0,0x03e0,0x0ff8,0x0ff8];
    c.set_draw_color(tone);
    for (row,bits) in ROWS.iter().enumerate(){
        for col in 0..15 {
            if bits & (1 << (14-col)) !=0 {
                c.fill_rect(Rect::new(x+col*k as i32,y+row as i32*k as i32,k,k))?;
            }
        }
    }
    Ok(())
}
fn circle(c:&mut Canvas<Window>,t:&mut Lettering,x:i32,y:i32,percent:Option<u32>)->Result<(),String>{
    c.set_draw_color(theme::palette().line);
    for radius in 51..58 {
        let points:Vec<Point>=(0..=64).map(|i|{
            let angle=i as f32*std::f32::consts::TAU/64.;
            Point::new(x+(angle.cos()*radius as f32).round() as i32,y+(angle.sin()*radius as f32).round() as i32)
        }).collect();
        c.draw_lines(points.as_slice())?;
    }
    let label=if let Some(value)=percent{
        let last=(value as f32*0.64).round() as usize;
        if last>0 {
            c.set_draw_color(theme::palette().accent);
            for radius in 51..58 {
                let points:Vec<_>=(0..=last).map(|i| {
                    let a=i as f32*std::f32::consts::TAU/64.-std::f32::consts::FRAC_PI_2;
                    Point::new(x+(a.cos()*radius as f32).round() as i32,y+(a.sin()*radius as f32).round() as i32)
                }).collect();
                c.draw_lines(points.as_slice())?;
            }
        }
        format!("{value}%")
    } else {"—".into()};
    say!(c,t,&label,34,true,x,y,0.5,WHITE);
    Ok(())
}
fn card_art(c:&mut Canvas<Window>,t:&mut Lettering,target:Rect)->Result<(),String>{
    if t.achievement_cover.is_none(){
        let mut tex=t.creator.create_texture_static(PixelFormatEnum::RGB24,277,88).map_err(|e|e.to_string())?;
        // Arte geométrica original, sem recursos de jogos.
        let mut art = [0_u8; 277 * 88 * 3];
        for y in 0..88_i32 {
            for x in 0..277_i32 {
                let dx = (x - 138).abs();
                let dy = (y - 44).abs();
                let pixel = if dx * 2 + dy * 3 < 64 {
                    [105, 208, 211]
                } else if (dx * 2 + dy * 3 - 82).abs() < 4 {
                    [68, 120, 135]
                } else {
                    [20 + (y / 8) as u8, 34 + (x / 24) as u8, 48 + (y / 7) as u8]
                };
                let i = (y * 277 + x) as usize * 3;
                art[i..i + 3].copy_from_slice(&pixel);
            }
        }
        tex.update(None,&art,277*3).map_err(|e|e.to_string())?;
        t.achievement_cover=Some(tex);
    }
    c.copy(t.achievement_cover.as_ref().expect("texture initialized"),None,target)
}
pub(super) fn render(c:&mut Canvas<Window>,t:&mut Lettering,v:&View)->Result<(),String>{
    if v.game!=0 {return render_pokemon(c,t,v);}
    let p=theme::palette();
    c.set_draw_color(p.background);c.clear();brand(c,t,46)?;
    say!(c,t,if v.list{"CONQUISTAS  /  DETALHES"}else{"APLICATIVOS  /  CONQUISTAS"},15,true,976,97,1.0,MUTED);
    if !v.list{
        say!(c,t,"Conquistas",45,true,48,137,0.0,WHITE);
        say!(c,t,"Progresso por jogo, direto no console.",22,false,48,184,0.0,MUTED);
        box_focus(c,48,228,578,341,true,p.panel)?;
        card_art(c,t,Rect::new(60,241,554,176))?;
        say!(c,t,"The Minish Cap",35,true,76,459,0.0,WHITE);
        say!(c,t,"GBA  ·  The Legend of Zelda",18,false,77,500,0.0,MUTED);
        trophy(c,77,528,2,TROPHIES[0].3)?;
        say!(c,t,"3 troféus no piloto",18,true,119,542,0.0,WHITE);
        say!(c,t,"Ver troféus  ›",18,true,599,542,1.0,p.accent);
        rounded(c,648,228,328,341,17,p.panel)?;
        say!(c,t,"Seu progresso",24,true,673,268,0.0,WHITE);
        circle(c,t,812,368,None)?;
        say!(c,t,"A validar",22,true,812,468,0.5,WHITE);
        say!(c,t,"Sem conta ou internet",17,false,812,519,0.5,MUTED);
        rounded(c,48,600,928,60,10,p.panel)?;
        say!(c,t,"PILOTO",16,true,68,632,0.0,p.accent);
        say!(c,t,"Os desbloqueios aguardam a validação da ROM do Zelda.",19,false,161,632,0.0,WHITE);
        say!(c,t,"1 / 3",17,true,973,185,1.0,p.accent);
        return foot(c,t,"← →  Trocar jogo","A  Ver troféus    ·    B  Voltar");
    }
    say!(c,t,"The Minish Cap",44,true,48,137,0.0,WHITE);
    say!(c,t,"The Legend of Zelda  ·  GBA",20,false,48,184,0.0,MUTED);
    rounded(c,48,214,312,438,17,p.panel)?;
    say!(c,t,"Progresso",24,true,73,252,0.0,WHITE);
    circle(c,t,204,345,None)?;
    say!(c,t,"A validar",21,true,204,428,0.5,WHITE);
    c.set_draw_color(p.line);c.draw_line(Point::new(73,475),Point::new(335,475))?;
    for (i,(_,_,tier,color)) in TROPHIES.iter().enumerate(){
        let x=73+i as i32*87;
        trophy(c,x+23,506,2,*color)?;
        say!(c,t,tier,16,false,x+38,559,0.5,MUTED);
    }
    say!(c,t,"3 TROFÉUS NO PILOTO",14,true,204,623,0.5,p.accent);
    say!(c,t,"Todos os troféus",26,true,387,237,0.0,WHITE);
    for (i,(name,desc,tier,color)) in TROPHIES.iter().enumerate(){
        let y=271+i as i32*122;
        box_focus(c,384,y,592,106,i==v.selected,p.panel)?;
        rounded(c,400,y+16,65,72,10,p.selected)?;
        trophy(c,410,y+33,3,MUTED)?;
        say!(c,t,name,24,true,480,y+27,0.0,WHITE);
        say!(c,t,desc,16,false,480,y+58,0.0,MUTED);
        say!(c,t,tier,15,true,480,y+86,0.0,*color);
        say!(c,t,"A validar",15,false,953,y+86,1.0,MUTED);
    }
    if v.detail {
        c.set_draw_color(Color::RGB(11,17,21));c.fill_rect(Rect::new(187,249,650,266))?;
        rounded(c,191,253,642,258,14,p.panel)?;
        let (title,desc,tier,color)=TROPHIES[v.selected];
        trophy(c,226,283,3,color)?;
        say!(c,t,title,30,true,299,300,0.0,WHITE);
        say!(c,t,tier,17,true,299,334,0.0,color);
        say!(c,t,desc,20,false,227,386,0.0,WHITE);
        say!(c,t,"Desbloqueio ainda não ativo neste piloto.",17,false,227,431,0.0,MUTED);
        return foot(c,t,"Detalhes do troféu","B  Fechar");
    }
    foot(c,t,"↑ ↓  Selecionar troféu","A  Detalhes    ·    B  Voltar")
}

fn render_pokemon(c:&mut Canvas<Window>,t:&mut Lettering,v:&View)->Result<(),String>{
    let p=theme::palette();
    let game=v.game-1;
    let progress=v.progress[game];
    let bits=progress.unwrap_or(0);
    let count=bits.count_ones();
    let total=format!("{count} de 6 troféus");
    let status=if progress.is_some(){total.as_str()}else{"Abra uma ROM compatível"};
    let percent=progress.map(|_|(count*100+3)/6);
    let tone=if game==0{Color::RGB(240,145,112)}else{Color::RGB(139,206,155)};
    c.set_draw_color(p.background);c.clear();brand(c,t,46)?;
    say!(c,t,if v.list{"CONQUISTAS  /  DETALHES"}else{"APLICATIVOS  /  CONQUISTAS"},15,true,976,97,1.0,MUTED);
    if !v.list{
        say!(c,t,"Conquistas",45,true,48,137,0.0,WHITE);
        say!(c,t,"Progresso por jogo, direto no console.",22,false,48,184,0.0,MUTED);
        say!(c,t,&format!("{} / 3",v.game+1),17,true,973,185,1.0,p.accent);
        box_focus(c,48,228,578,341,true,p.panel)?;
        rounded(c,60,241,554,176,12,p.selected)?;
        trophy(c,291,271,6,tone)?;
        say!(c,t,P_NAMES[game],35,true,76,459,0.0,WHITE);
        say!(c,t,"GBA  ·  Troféus offline",18,false,77,500,0.0,MUTED);
        say!(c,t,"6 troféus no piloto",18,true,77,542,0.0,WHITE);
        say!(c,t,"Ver troféus  ›",18,true,599,542,1.0,p.accent);
        rounded(c,648,228,328,341,17,p.panel)?;
        say!(c,t,"Seu progresso",24,true,673,268,0.0,WHITE);
        circle(c,t,812,368,percent)?;
        say!(c,t,status,20,true,812,468,0.5,WHITE);
        say!(c,t,"Sem conta ou internet",17,false,812,519,0.5,MUTED);
        rounded(c,48,600,928,60,10,p.panel)?;
        say!(c,t,"PILOTO",16,true,68,632,0.0,p.accent);
        say!(c,t,"Progresso independente por versão. Sem trocas obrigatórias.",19,false,161,632,0.0,WHITE);
        return foot(c,t,"← →  Trocar jogo","A  Ver troféus    ·    B  Voltar");
    }
    say!(c,t,P_NAMES[game],44,true,48,137,0.0,WHITE);
    say!(c,t,"GBA  ·  Troféus offline",20,false,48,184,0.0,MUTED);
    rounded(c,48,214,312,438,17,p.panel)?;
    say!(c,t,"Progresso",24,true,73,252,0.0,WHITE);
    circle(c,t,204,345,percent)?;
    say!(c,t,status,20,true,204,428,0.5,WHITE);
    c.set_draw_color(p.line);c.draw_line(Point::new(73,475),Point::new(335,475))?;
    for (i,(tier,color)) in P_TIERS.iter().enumerate(){
        let x=73+i as i32*87;
        trophy(c,x+23,506,2,*color)?;
        say!(c,t,tier,16,false,x+38,559,0.5,MUTED);
        let have=P_ROWS.iter().enumerate().filter(|(j,r)|r.2==i && bits&(1<<j)!=0).count();
        say!(c,t,&have.to_string(),16,true,x+38,589,0.5,WHITE);
    }
    say!(c,t,"6 TROFÉUS NO PILOTO",14,true,204,623,0.5,p.accent);
    say!(c,t,"Todos os troféus",26,true,387,237,0.0,WHITE);
    for (i,(name,_,tier)) in P_ROWS.iter().enumerate(){
        let y=265+i as i32*65;
        let unlocked=bits&(1<<i)!=0;
        let color=P_TIERS[*tier].1;
        box_focus(c,384,y,592,60,i==v.selected,p.panel)?;
        trophy(c,402,y+17,2,if unlocked{color}else{MUTED})?;
        say!(c,t,name,20,true,449,y+19,0.0,WHITE);
        say!(c,t,poke_description(game,i),16,false,449,y+43,0.0,MUTED);
        let row_status=if unlocked{"Ganho"}else{P_TIERS[*tier].0};
        say!(c,t,row_status,15,true,954,y+19,1.0,color);
    }
    if v.detail{
        let row=v.selected;
        let (name,_,tier)=P_ROWS[row];
        let (tier,color)=P_TIERS[tier];
        let detail_status=if bits&(1<<row)!=0{"Desbloqueado neste console."}
            else if progress.is_some(){"Ainda não desbloqueado."}else{"Abra a versão da ROM compatível com este piloto."};
        c.set_draw_color(Color::RGB(11,17,21));c.fill_rect(Rect::new(187,249,650,266))?;
        rounded(c,191,253,642,258,14,p.panel)?;
        trophy(c,226,283,3,color)?;
        say!(c,t,name,30,true,299,300,0.0,WHITE);
        say!(c,t,tier,17,true,299,334,0.0,color);
        say!(c,t,poke_description(game,row),20,false,227,386,0.0,WHITE);
        say!(c,t,detail_status,17,false,227,431,0.0,MUTED);
        return foot(c,t,"Detalhes do troféu","B  Fechar");
    }
    foot(c,t,"↑ ↓  Selecionar troféu","A  Detalhes    ·    B  Voltar")
}

#[test]
fn pokemon_separa_versoes_e_limita_seis_trofeus(){
    let mut v=View::default();
    v.key(Keycode::Right);
    assert_eq!(v.game,1);
    v.key(Keycode::Return);
    for _ in 0..9 {v.key(Keycode::Down);}
    assert_eq!(v.selected,5);
    v.key(Keycode::Escape);
    v.key(Keycode::Right);
    assert_eq!((v.game,v.selected),(2,0));
    assert_ne!(poke_description(0,3),poke_description(1,3));
    assert_eq!(parse_progress(b"1"),Some(3));
    assert_eq!(parse_progress(b"1@"),None);
    assert_eq!(parse_progress(b"2"),None);
    assert_eq!(parse_progress(b"1x"),None);
}

#[test]
fn navega_resumo_lista_detalhe_sem_ativar_progresso(){
    let mut v=View::default();
    assert!(v.key(Keycode::Return)&&v.list);
    v.key(Keycode::Down);
    assert_eq!(v.selected,1);
    assert!(v.key(Keycode::Return)&&v.detail);
    assert!(v.key(Keycode::Up));
    assert_eq!(v.selected,1);
    assert!(v.key(Keycode::Escape)&&!v.detail);
    assert!(v.key(Keycode::Escape)&&!v.list);
    assert!(!v.key(Keycode::Escape));
}
