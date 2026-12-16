use super::*;
use sdl2::controller::Axis;

const OPTIONS: [(&str,&str);4] = [
    ("▶","Retomar"), ("▤","Salvar estado"), ("↶","Carregar estado"), ("↪","Sair do jogo"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Position {x:i32,y:i32}
impl Position {
    fn move_with(&mut self,key:Keycode) {
        match key {
            Keycode::Left=>self.x=(self.x-32).max(64),
            Keycode::Right=>self.x=(self.x+32).min(922),
            Keycode::Up=>self.y=(self.y-32).max(338),
            Keycode::Down=>self.y=(self.y+32).min(646),
            _=>{}
        }
    }
}

struct Session {
    position:Position,
    saved:Option<Position>,
    menu:bool,
    selection:usize,
    exit_confirmation:Option<bool>,
    notice:Option<&'static str>,
    from:f32,
    since:Instant,
    pads:HashMap<u32,screens::Stick>,
}

impl Session {
    fn new()->Self {
        Self {position:Position{x:730,y:510},saved:None,menu:false,selection:0,
            exit_confirmation:None,notice:None,from:0.0,since:Instant::now(),pads:HashMap::new()}
    }
    fn progress(&self,now:Instant)->f32 {
        let t=(now.saturating_duration_since(self.since).as_secs_f32()/TRANSITION.as_secs_f32()).min(1.0);
        let t=t*t*(3.0-2.0*t);
        self.from+(f32::from(self.menu)-self.from)*t
    }
    fn toggle(&mut self) {
        let now=Instant::now();
        self.from=self.progress(now);
        self.since=now;
        self.menu=!self.menu;
        self.exit_confirmation=None;
        self.notice=None;
        if self.menu {self.selection=0;}
    }
    fn key(&mut self,k:Keycode)->bool {
        if k==Keycode::M {self.toggle();return true;}
        if !self.menu {
            if k==Keycode::Escape {return false;}
            self.position.move_with(k);
            return true;
        }
        if let Some(mut confirm)=self.exit_confirmation {
            match k {
                Keycode::Escape=>self.exit_confirmation=None,
                Keycode::Left=>{confirm=false;self.exit_confirmation=Some(confirm);}
                Keycode::Right=>{confirm=true;self.exit_confirmation=Some(confirm);}
                Keycode::Return | Keycode::KpEnter if confirm=>return false,
                Keycode::Return | Keycode::KpEnter=>self.exit_confirmation=None,
                _=>{}
            }
            return true;
        }
        match k {
            Keycode::Escape=>self.toggle(),
            Keycode::Up=>self.selection=self.selection.saturating_sub(1),
            Keycode::Down=>self.selection=(self.selection+1).min(OPTIONS.len()-1),
            Keycode::Return | Keycode::KpEnter=>match self.selection {
                0=>self.toggle(),
                1=>{self.saved=Some(self.position); self.notice=Some("Estado salvo nesta demonstração.");}
                2=>if let Some(saved)=self.saved {
                    self.position=saved;
                    self.toggle();
                },
                3=>{self.exit_confirmation=Some(false);self.notice=None;},
                _=>{}
            },
            _=>{}
        }
        true
    }
    fn input(&mut self,event:Event)->Option<Keycode> {
        match event {
            Event::KeyDown {keycode:Some(k),repeat:false,..}=>Some(k),
            Event::ControllerButtonDown {which,button:button@(Button::Start|Button::Back),..}=>{
                self.pads.entry(which).or_default().menu_button(button,true)
            }
            Event::ControllerButtonUp {which,button:button@(Button::Start|Button::Back),..}=>{
                self.pads.entry(which).or_default().menu_button(button,false).filter(|&k|k==Keycode::M)
            }
            Event::ControllerAxisMotion {which,axis:axis@(Axis::LeftX|Axis::LeftY),value,..}=>{
                self.pads.entry(which).or_default().update(axis,value)
            }
            Event::ControllerDeviceRemoved {which,..}=>{self.pads.remove(&which);None}
            Event::ControllerButtonDown {button,..}=>match button {
                Button::A=>Some(Keycode::Return),Button::B=>Some(Keycode::Escape),
                Button::DPadUp=>Some(Keycode::Up),Button::DPadDown=>Some(Keycode::Down),
                Button::DPadLeft=>Some(Keycode::Left),Button::DPadRight=>Some(Keycode::Right),
                _=>None,
            },
            _=>None,
        }
    }
}

fn draw(c:&mut Canvas<Window>,t:&mut Lettering,title:&str,s:&Session,now:Instant)->Result<(),String> {
    // A background belonging to the demo itself, not a captured ROM or emulator frame.
    for y in (0..SIZE.1).step_by(4) {
        let sky=blend([18,35,59],[61,92,113],y as f32 / 624.0);
        c.set_draw_color(rgb(sky));
        c.fill_rect(Rect::new(0,y as i32,SIZE.0,4))?;
    }
    for i in 0..52_i32 {
        let x=(23+i*283)%1019;
        let y=(39+i*67)%347;
        c.set_draw_color(rgb(if i%7==0 {[157,190,197]} else {[90,123,149]}));
        c.fill_rect(Rect::new(x,y,if i%7==0 {3} else {2},2))?;
    }
    for row in -44_i32..=44 {
        let half=((44*44-row*row) as f32).sqrt() as u32;
        c.set_draw_color(rgb([200,211,177]));
        c.fill_rect(Rect::new(838-half as i32,202+row,2*half+1,1))?;
    }
    for i in 0..6_i32 {
        let x=i*198-44;
        let base=435+(i%3)*24;
        let height=122+(i%2)*72;
        for dy in 0..height {
            let span=dy*103/height;
            c.set_draw_color(rgb(if i%2==0 {[25,50,68]} else {[30,57,77]}));
            c.fill_rect(Rect::new(x+99-span,base-height+dy,(2*span+1) as u32,1))?;
        }
    }
    c.set_draw_color(rgb([25,52,59]));
    c.fill_rect(Rect::new(0,543,1024,225))?;
    for i in 0..17_i32 {
        let x=i*64;
        let y=532+((i*7)%5)*6;
        c.set_draw_color(rgb([47,91,82]));
        c.fill_rect(Rect::new(x,y,64,18))?;
        c.set_draw_color(rgb([67,119,100]));
        c.fill_rect(Rect::new(x,y,64,5))?;
        for p in 0..3_i32 {
            c.set_draw_color(rgb([38,69,72]));
            c.fill_rect(Rect::new(x+((p*23+i*11)%54),y+32+p*33,(8+(i+p)%11) as u32,3))?;
        }
    }
    let Position{x,y}=s.position;
    rounded(c,x-10,y+22,50,12,4,rgb([17,36,47]))?;
    c.set_draw_color(rgb([43,96,114]));
    c.fill_rect(Rect::new(x,y,30,28))?;
    c.set_draw_color(theme::palette().accent);
    c.fill_rect(Rect::new(x+3,y-14,24,21))?;
    c.set_draw_color(rgb([23,48,65]));
    c.fill_rect(Rect::new(x+18,y-7,5,5))?;
    t.ink(c,"DEMONSTRAÇÃO",17,true,Point::new(982,51),1.0,WHITE)?;
    t.ink(c,"Direcional  Mover   ·   Start + Select  Pausar",18,false,Point::new(972,710),1.0,WHITE)?;
    let f=s.progress(now);
    if f<=0.0 {return Ok(());}
    c.set_blend_mode(BlendMode::Blend);
    c.set_draw_color(Color::RGBA(7,12,19,(129.0*f) as u8));
    c.fill_rect(None)?;
    c.set_blend_mode(BlendMode::None);
    let left=((f-1.0)*428.0).round() as i32;
    rounded(c,left,0,423,SIZE.1,13,theme::palette().panel)?;
    t.brand(c,left+42,56)?;
    t.ink(c,"Jogo pausado",34,true,Point::new(left+42,127),0.0,WHITE)?;
    t.ink(c,&clip(title,25),22,false,Point::new(left+42,171),0.0,MUTED)?;
    for (i,(icon,label)) in OPTIONS.into_iter().enumerate() {
        let y=219+i as i32*69;
        if i==s.selection {rounded(c,left+22,y,377,59,10,theme::palette().selected)?;}
        let enabled=i!=2 || s.saved.is_some();
        let color=if enabled {WHITE}else{rgb([110,126,145])};
        t.ink(c,icon,24,true,Point::new(left+48,y+29),0.0,if i==s.selection {theme::palette().accent}else{MUTED})?;
        t.ink(c,label,25,i==s.selection,Point::new(left+93,y+29),0.0,color)?;
    }
    if let Some(msg)=s.notice {
        t.ink(c,msg,17,false,Point::new(left+42,551),0.0,theme::palette().accent)?;
    }
    if let Some(confirm)=s.exit_confirmation {
        rounded(c,left+21,518,381,146,11,theme::palette().background)?;
        t.ink(c,"Sair da demonstração?",23,true,Point::new(left+45,551),0.0,WHITE)?;
        for (index,label) in ["Cancelar","Sair"].into_iter().enumerate() {
            let x=left+42+index as i32*171;
            let selected=(index==1)==confirm;
            if selected {rounded(c,x,590,158,46,8,theme::palette().selected)?;}
            t.ink(c,label,21,selected,Point::new(x+79,613),0.5,if selected {theme::palette().accent}else{WHITE})?;
        }
    }
    t.ink(c,"A  Selecionar   ·   B  Voltar",18,false,Point::new(left+42,718),0.0,MUTED)?;
    Ok(())
}

pub(super) fn preview(path:PathBuf)->Result<(),String> {
    let sdl=sdl2::init()?;
    let video=sdl.video()?;
    let window=video.window("Felivium OS · Pausa",SIZE.0,SIZE.1).build().map_err(|e|e.to_string())?;
    let mut c=window.into_canvas().software().build().map_err(|e|e.to_string())?;
    let creator=c.texture_creator();
    let mut t=Lettering::new(&creator)?;
    let mut s=Session::new();
    s.toggle();
    draw(&mut c,&mut t,"Sessão de demonstração",&s,Instant::now()+TRANSITION)?;
    let mut rgba=c.read_pixels(None,PixelFormatEnum::RGBA32)?;
    Surface::from_data(&mut rgba,SIZE.0,SIZE.1,SIZE.0*4,PixelFormatEnum::RGBA32)?.save_bmp(path)
}

fn test(s:&mut Session) {
    let press=|button,which| Event::ControllerButtonDown {timestamp:0,which,button};
    let release=|button| Event::ControllerButtonUp {timestamp:0,which:1,button};
    assert_eq!(s.input(press(Button::Start,1)),None);
    assert_eq!(s.input(press(Button::Back,2)),None); // Can't mix two controllers.
    let action=s.input(press(Button::Back,1)).unwrap();
    assert!(s.key(action)&&s.menu);
    assert_eq!(s.input(release(Button::Start)),None);
    assert_eq!(s.input(release(Button::Back)),None);
    let original=s.position;
    s.key(Keycode::Left);
    assert_eq!(s.position,original);
    s.key(Keycode::Down);s.key(Keycode::Return);
    assert_eq!(s.saved,Some(original));
    s.key(Keycode::Escape);s.key(Keycode::Right);
    assert_ne!(s.position,original);
    s.key(Keycode::M);s.key(Keycode::Down);s.key(Keycode::Down);s.key(Keycode::Return);
    assert_eq!(s.position,original);
    assert!(!s.menu);
    s.key(Keycode::M);
    for _ in 0..3 {s.key(Keycode::Down);}
    s.key(Keycode::Return);
    assert_eq!(s.exit_confirmation,Some(false));
    assert!(s.key(Keycode::Return)); // Default Cancel.
    s.key(Keycode::Return);s.key(Keycode::Right);
    assert!(!s.key(Keycode::Return));
    s.exit_confirmation=None;
    s.selection=0;
}

pub(super) fn play(title:&str,auto:bool)->Result<(),String> {
    let sdl=sdl2::init()?;
    let video=sdl.video()?;
    let window=video.window("Felivium OS · Sessão de teste",SIZE.0,SIZE.1).position_centered().build().map_err(|e|e.to_string())?;
    let builder=window.into_canvas();
    let mut c=if auto {builder.software().build()} else {builder.build()}.map_err(|e|e.to_string())?;
    let creator=c.texture_creator();
    let mut lettering=Lettering::new(&creator)?;
    let pads=sdl.game_controller().ok();
    let mut devices=open_gamepads(pads.as_ref());
    let mut events=sdl.event_pump()?;
    let mut session=Session::new();
    if auto {
        test(&mut session);
        draw(&mut c,&mut lettering,title,&session,Instant::now()+TRANSITION)?;
        c.present();
        return Ok(());
    }
    loop {
        let now=Instant::now();
        draw(&mut c,&mut lettering,title,&session,now)?;
        c.present();
        let event=if now.saturating_duration_since(session.since)<TRANSITION {
            let Some(event)=events.wait_event_timeout(16) else {continue;};
            event
        } else {events.wait_event()};
        if matches!(event,Event::Quit {..}) {break;}
        update_gamepads(pads.as_ref(),&mut devices,&event);
        if let Some(k)=session.input(event) {
            if !session.key(k) {break;}
        }
    }
    Ok(())
}
