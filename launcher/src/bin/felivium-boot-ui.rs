//! Interface independente e sem privilégios. O supervisor interpreta os
//! códigos de saída; este executável não formata, instala nem executa comandos.
use std::{fs::File,io::BufWriter,path::Path};
use fontdue::{Font, FontSettings, layout::{CoordinateSystem, Layout, TextStyle}};
use sdl2::{controller::Button,event::Event,keyboard::Keycode,pixels::{Color,PixelFormatEnum},rect::Rect,render::{BlendMode,Canvas},video::Window};

const W:u32=1024; const H:u32=768;
const BG:Color=Color::RGB(16,21,30); const PANEL:Color=Color::RGB(27,37,50);
const SELECTED:Color=Color::RGB(45,66,89); const LINE:Color=Color::RGB(48,62,78);
const ACCENT:Color=Color::RGB(142,211,255); const WHITE:Color=Color::RGB(241,245,249);
const MUTED:Color=Color::RGB(157,176,195); const RED:Color=Color::RGB(255,165,148);
const GREEN:Color=Color::RGB(167,224,188);
const MARCA:&[u8;84*48*4]=include_bytes!("../../assets/boot/fv-marca.rgba");

struct Text([Font;2]);
impl Text {
    fn new()->Result<Self,String> {
        let read=|b:&'static [u8]|Font::from_bytes(b,FontSettings::default()).map_err(str::to_owned);
        Ok(Self([read(include_bytes!("../../assets/Inter-Regular.ttf"))?,read(include_bytes!("../../assets/Inter-Bold.ttf"))?]))
    }
    fn put(&self,c:&mut Canvas<Window>,t:&str,x:i32,y:i32,size:f32,bold:bool,color:Color)->Result<(),String>{
        let mut layout=Layout::new(CoordinateSystem::PositiveYDown);
        layout.append(&self.0,&TextStyle::new(t,size,usize::from(bold)));
        let glyphs=layout.glyphs();
        let (min_x,min_y)=glyphs.iter().fold((0.,0.),|(x,y),g|(g.x.min(x),g.y.min(y)));
        let w=glyphs.iter().map(|g|(g.x-min_x) as usize+g.width).max().unwrap_or(1).max(1);
        let h=glyphs.iter().map(|g|(g.y-min_y) as usize+g.height).max().unwrap_or(1).max(1);
        if x<0 || y<0 || x as usize+w>W as usize || y as usize+h>H as usize {
            return Err("Rótulo fora da tela de inicialização.".into());
        }
        let mut rgba=vec![0u8;w*h*4];
        for g in glyphs {
            let (_,bits)=self.0[g.font_index].rasterize_config(g.key);
            for gy in 0..g.height {for gx in 0..g.width {
                let i=4*(((g.y-min_y)as usize+gy)*w+(g.x-min_x)as usize+gx);
                let alpha=bits[gy*g.width+gx];
                if alpha>rgba[i+3]{rgba[i..i+4].copy_from_slice(&[color.r,color.g,color.b,alpha]);}
            }}
        }
        let source=c.texture_creator();
        let mut tex=source.create_texture_static(PixelFormatEnum::RGBA32,w as u32,h as u32).map_err(|e|e.to_string())?;
        tex.update(None,&rgba,w*4).map_err(|e|e.to_string())?;
        tex.set_blend_mode(BlendMode::Blend);
        c.copy(&tex,None,Rect::new(x,y,w as u32,h as u32))
    }
}
fn fill(c:&mut Canvas<Window>,r:Rect,color:Color)->Result<(),String>{c.set_draw_color(color);c.fill_rect(r)}
fn brand(c:&mut Canvas<Window>,t:&Text)->Result<(),String>{
    let source=c.texture_creator();
    let mut tex=source.create_texture_static(PixelFormatEnum::RGBA32,84,48).map_err(|e|e.to_string())?;
    tex.update(None,MARCA,336).map_err(|e|e.to_string())?;
    tex.set_blend_mode(BlendMode::Blend);
    c.copy(&tex,None,Rect::new(52,40,49,28))?;
    t.put(c,"FELIVIUM OS",114,44,24.,true,WHITE)?;
    fill(c,Rect::new(52,93,920,1),LINE)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Phase{Waiting,Preparing,Ready,Failed}
impl Phase{
    fn parse(s:&str)->Result<Self,String>{match s{
        "aguardando"=>Ok(Self::Waiting),"preparando"=>Ok(Self::Preparing),
        "pronto"=>Ok(Self::Ready),"erro"=>Ok(Self::Failed),
        _=>Err("Fase de teste desconhecida.".into())
    }}
    fn content(self)->(&'static str,&'static str,&'static str,Color){match self{
        Self::Waiting=>("AGUARDANDO","Aguardando o firmware","O preparo ainda não começou. Mantenha o console ligado.",ACCENT),
        Self::Preparing=>("EM ANDAMENTO","Preparando o cartão","Mantenha o console ligado e não retire o microSD.",ACCENT),
        Self::Ready=>("CONFIRMADO","Armazenamento pronto","O cartão passou na verificação e pode receber a biblioteca.",GREEN),
        Self::Failed=>("NÃO CONFIRMADO","Preparo não confirmado","Verifique o microSD antes de adicionar jogos.",RED),
    }}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Key{Up,Down,Left,Right,Ok,Back}
#[derive(Clone,Copy)]
struct OptionItem{code:i32,title:&'static str}
struct Recovery{items:Vec<OptionItem>,cursor:usize,confirm:Option<bool>,status:i32}
impl Recovery{
    fn new(status:i32,previous:bool,rescue_only:bool,power:bool)->Self{
        let mut items=Vec::with_capacity(5);
        if !rescue_only {
            items.push(OptionItem{code:67,title:"Tentar abrir o Felivium"});
            if previous {items.push(OptionItem{code:65,title:"Abrir a versão anterior uma vez"});}
        }
        if power{
            items.push(OptionItem{code:68,title:"Reiniciar o console"});
            items.push(OptionItem{code:69,title:"Desligar o console"});
        }
        items.push(OptionItem{code:0,title:"Sair sem alterações"});
        Self{items,cursor:0,confirm:None,status}
    }
    fn key(&mut self,k:Key)->Option<i32>{
        if let Some(yes)=self.confirm {
            match k {
                Key::Left=>self.confirm=Some(false),
                Key::Right=>self.confirm=Some(true),
                Key::Back=>self.confirm=None,
                Key::Ok if yes=>return Some(self.items[self.cursor].code),
                Key::Ok=>self.confirm=None,
                _=>(),
            }
        }else{
            match k {
                Key::Up=>self.cursor=self.cursor.saturating_sub(1),
                Key::Down=>self.cursor=(self.cursor+1).min(self.items.len()-1),
                Key::Back=>return Some(0),
                Key::Ok if self.items[self.cursor].code==0=>return Some(0),
                Key::Ok=>self.confirm=Some(false),
                _=>(),
            }
        }
        None
    }
}
enum Page{Startup(Phase),Recovery(Recovery)}
fn draw(c:&mut Canvas<Window>,t:&Text,page:&Page)->Result<(),String>{
    c.set_draw_color(BG);c.clear();brand(c,t)?;
    match page{
        Page::Startup(p)=>{
            let (badge,title,detail,ink)=p.content();
            t.put(c,"Primeira inicialização",52,128,43.,true,WHITE)?;
            t.put(c,"Felivium OS  /  Preparo do cartão",55,205,20.,false,MUTED)?;
            fill(c,Rect::new(52,259,920,216),PANEL)?;
            fill(c,Rect::new(52,259,6,216),ink)?;
            t.put(c,badge,86,289,15.,true,ink)?;
            t.put(c,title,86,327,33.,true,WHITE)?;
            t.put(c,detail,86,396,20.,false,MUTED)?;
            fill(c,Rect::new(52,686,920,1),LINE)?;
            t.put(c,"O estado do preparo só muda quando o firmware permite confirmar.",52,710,16.,false,MUTED)?;
        }
        Page::Recovery(r)=>{
            t.put(c,"Recuperação do Felivium",52,116,40.,true,WHITE)?;
            let detail=match r.status{
                64=>"Recuperação aberta pelo Felivium.",
                124=>"O Felivium demorou demais para abrir.",
                127=>"O sistema não aceitou a ação de energia.",
                _=>"O Felivium não abriu normalmente.",
            };
            t.put(c,detail,54,187,20.,false,if r.status==64{ACCENT}else{RED})?;
            t.put(c,"Esta tela não apaga jogos, capas nem saves.",54,226,17.,false,MUTED)?;
            for (i,item) in r.items.iter().enumerate(){
                let y=278+i as i32*66;
                fill(c,Rect::new(52,y,920,58),if r.cursor==i{SELECTED}else{PANEL})?;
                if r.cursor==i{fill(c,Rect::new(52,y,5,58),ACCENT)?;}
                t.put(c,item.title,79,y+13,23.,r.cursor==i,WHITE)?;
            }
            fill(c,Rect::new(52,686,920,1),LINE)?;
            t.put(c,"Cima/Baixo  Navegar    A  Selecionar    B  Voltar",52,711,16.,false,MUTED)?;
            if let Some(yes)=r.confirm {
                fill(c,Rect::new(172,249,680,278),PANEL)?;
                c.set_draw_color(ACCENT);c.draw_rect(Rect::new(172,249,680,278))?;
                t.put(c,"Confirme a ação",202,274,31.,true,WHITE)?;
                t.put(c,r.items[r.cursor].title,202,336,22.,false,MUTED)?;
                fill(c,Rect::new(202,422,294,59),if !yes{SELECTED}else{BG})?;
                fill(c,Rect::new(515,422,304,59),if yes{SELECTED}else{BG})?;
                t.put(c,"Cancelar",225,435,23.,!yes,if !yes{ACCENT}else{WHITE})?;
                t.put(c,"Confirmar",540,435,23.,yes,if yes{ACCENT}else{WHITE})?;
            }
        }
    }
    c.present();Ok(())
}
fn save(c:&Canvas<Window>,path:&Path)->Result<(),String>{
    let rgba=c.read_pixels(None,PixelFormatEnum::RGBA32)?;
    let f=BufWriter::new(File::create(path).map_err(|e|e.to_string())?);
    let mut encoder=png::Encoder::new(f,W,H);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().map_err(|e|e.to_string())?.write_image_data(&rgba).map_err(|e|e.to_string())
}
fn input(event:Event)->Option<Key>{
    match event {
        Event::Quit{..}=>Some(Key::Back),
        Event::ControllerButtonDown{button,..}=>match button {
            Button::DPadUp=>Some(Key::Up),Button::DPadDown=>Some(Key::Down),
            Button::DPadLeft=>Some(Key::Left),Button::DPadRight=>Some(Key::Right),
            Button::A=>Some(Key::Ok),Button::B=>Some(Key::Back),_=>None,
        },
        Event::KeyDown{keycode:Some(key),repeat:false,..}=>match key{
            Keycode::Up=>Some(Key::Up),Keycode::Down=>Some(Key::Down),
            Keycode::Left=>Some(Key::Left),Keycode::Right=>Some(Key::Right),
            Keycode::Return=>Some(Key::Ok),Keycode::Escape=>Some(Key::Back),_=>None,
        },
        _=>None,
    }
}
fn run()->Result<i32,String>{
    let args:Vec<_>=std::env::args().skip(1).collect();
    let (mut p,preview) = match args.first().map(String::as_str){
        Some("--preview-preparo") if args.len()==3=>(Page::Startup(Phase::parse(&args[1])?),Some(Path::new(&args[2]))),
        Some("--preview-recuperacao") if args.len()==2=>(Page::Recovery(Recovery::new(125,true,false,true)),Some(Path::new(&args[1]))),
        Some("--preparo") if args.len()==2=>(Page::Startup(Phase::parse(&args[1])?),None),
        Some("--recuperacao") if (3..=5).contains(&args.len()) && matches!(args[2].as_str(),"0"|"1")
          && args[3..].iter().all(|s|matches!(s.as_str(),"--rescue-only"|"--sem-energia")) => (
            Page::Recovery(Recovery::new(args[1].parse().map_err(|_|"Estado inválido")?,args[2]=="1",
              args.iter().any(|s|s=="--rescue-only"),!args.iter().any(|s|s=="--sem-energia"))),None),
        _=>return Err("Modo de inicialização ou recuperação inválido.".into()),
    };
    let sdl=sdl2::init()?;
    let video=sdl.video()?;
    let w=video.window("Felivium OS",W,H).position_centered().build().map_err(|e|e.to_string())?;
    let builder=w.into_canvas();
    let mut c=if preview.is_some(){builder.software().build()}else{builder.build()}.map_err(|e|e.to_string())?;
    c.set_logical_size(W,H).map_err(|e|e.to_string())?;
    let t=Text::new()?;
    draw(&mut c,&t,&p)?;
    if let Some(out)=preview{save(&c,out)?;return Ok(0);}
    let subsystem=sdl.game_controller().ok();
    let pads:Vec<_>=subsystem.as_ref().map(|s|(0..s.num_joysticks().unwrap_or(0)).filter_map(|i|s.open(i).ok()).collect()).unwrap_or_default();
    let _keep_pads_open=pads;
    let mut events=sdl.event_pump()?;
    for event in events.wait_iter(){
        let Some(k)=input(event) else {continue;};
        match &mut p{
            Page::Startup(_) if matches!(k,Key::Back|Key::Ok)=>return Ok(0),
            Page::Startup(_)=>continue,
            Page::Recovery(r)=>if let Some(code)=r.key(k){return Ok(code);},
        }
        draw(&mut c,&t,&p)?;
    }
    Ok(0)
}
fn main(){match run(){Ok(code)=>std::process::exit(code),Err(e)=>{eprintln!("Felivium: {e}");std::process::exit(72);}}}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn boot_phase_is_explicit(){
        assert_eq!(Phase::parse("pronto"),Ok(Phase::Ready));
        assert_eq!(Phase::parse("erro"),Ok(Phase::Failed));
        assert!(Phase::parse("57%").is_err());
    }
    #[test] fn recovery_requires_confirmation_and_never_guesses_previous(){
        let mut r=Recovery::new(125,true,false,true);
        assert_eq!(r.key(Key::Ok),None);assert_eq!(r.key(Key::Ok),None);
        r.key(Key::Down);r.key(Key::Ok);r.key(Key::Right);
        assert_eq!(r.key(Key::Ok),Some(65));
        let r=Recovery::new(125,false,true,false);
        assert_eq!(r.items.iter().map(|p|p.code).collect::<Vec<_>>(),vec![0]);
        assert_eq!(input(Event::ControllerButtonDown{timestamp:0,which:1,button:Button::A}),Some(Key::Ok));
    }
}
