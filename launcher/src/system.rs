use super::*;

// /roms is the ROM/storage mount managed by the portable firmware.
const ROMS_MOUNT: &str = "/roms";

#[derive(Debug, PartialEq, Eq)]
enum Storage {
    Desktop,
    Unmounted,
    Unreadable,
    Mounted { total: u64, free: u64 },
}

impl Storage {
    fn read(portable: bool) -> Self {
        if !portable { return Self::Desktop; }
        Self::read_with(
            || std::fs::read("/proc/self/mountinfo"),
            || std::process::Command::new("/usr/bin/df")
                .args(["--block-size=1", "--output=size,avail", "--", ROMS_MOUNT])
                .env("LC_ALL", "C")
                .output().ok().filter(|o| o.status.success()).map(|o| o.stdout)
        )
    }

    fn read_with(
        mounts: impl Fn() -> std::io::Result<Vec<u8>>,
        stats: impl FnOnce() -> Option<Vec<u8>>,
    ) -> Self {
        let Ok(before) = mounts() else {return Self::Unreadable;};
        let Some(id) = rom_mount_id(&before) else {return Self::Unmounted;};
        let result = stats().as_deref().and_then(parse_storage_stats);
        // If the card was unplugged while df was reading, never report the
        // root partition as if it were the card.
        let Ok(after) = mounts() else {return Self::Unreadable;};
        if rom_mount_id(&after)!=Some(id) {return Self::Unmounted;}
        result.unwrap_or(Self::Unreadable)
    }

    fn rows(&self) -> Vec<(&'static str,String)> {
        match self {
            Self::Mounted{total,free}=>vec![
                ("Armazenamento","microSD · /roms".into()),
                ("Capacidade",format_storage(*total)),
                ("Espaço livre",format_storage(*free)),
            ],
            _=>vec![("Armazenamento",match self {
                Self::Desktop=>"Apenas no portátil",
                Self::Unmounted=>"microSD não montado",
                _=>"Não foi possível ler o espaço",
            }.into())],
        }
    }
}

fn rom_mount_id(mountinfo: &[u8]) -> Option<&[u8]> {
    mountinfo.split(|b|*b==b'\n').filter_map(|line| {
        let mut columns=line.split(|b|*b==b' ');
        let id=columns.next()?;
        (columns.nth(3)?==ROMS_MOUNT.as_bytes() && id.iter().all(u8::is_ascii_digit)
            && !id.is_empty()).then_some(id)
    }).last()
}

fn parse_storage_stats(output: &[u8]) -> Option<Storage> {
    let mut lines=std::str::from_utf8(output).ok()?.lines();
    lines.next()?;
    let mut columns=lines.next()?.split_whitespace();
    let total=columns.next()?.parse::<u64>().ok()?;
    let free=columns.next()?.parse::<u64>().ok()?;
    if total==0 || free>total || columns.next().is_some() || lines.any(|l|!l.trim().is_empty()) {
        return None;
    }
    Some(Storage::Mounted{total,free})
}

fn format_storage(bytes:u64) -> String {
    const GIB:u64=1024*1024*1024;
    if bytes<GIB { format!("{} MiB",bytes/(1024*1024)) }
    else { format!("{} GiB",format!("{:.1}",bytes as f64/GIB as f64).replace('.',",")) }
}

#[cfg(test)]
mod storage_tests {
    use super::*;
    use std::cell::Cell;
    const MOUNT: &[u8] = b"10 1 179:2 / /roms rw - exfat /dev/mmcblk0p2 rw\n";
    const DF: &[u8] = b"1B-blocks Avail\n 64021856256 1052770304\n";

    #[test]
    fn verifies_mount_before_showing_real_space() {
        assert_eq!(Storage::read_with(||Ok(MOUNT.to_vec()),||Some(DF.to_vec())),
            Storage::Mounted{total:64021856256,free:1052770304});
        assert_eq!(Storage::read_with(||Ok(b"4 1 179:1 / / rw - ext4 /dev/mmcblk0p1 rw".to_vec()),
            ||panic!("must not query the root filesystem")), Storage::Unmounted);
        assert!(rom_mount_id(b"10 1 179:2 / /roms/gba rw - exfat /dev/mmcblk0p2 rw").is_none());
    }

    #[test]
    fn handles_unplug_and_read_failures() {
        let calls=Cell::new(0);
        assert_eq!(Storage::read_with(|| {
            calls.set(calls.get()+1);
            Ok(if calls.get()==1 {MOUNT.to_vec()} else {Vec::new()})
        },||Some(DF.to_vec())), Storage::Unmounted);
        assert_eq!(Storage::read_with(||Ok(MOUNT.to_vec()),||None),Storage::Unreadable);
        assert_eq!(parse_storage_stats(b"1B-blocks Avail\n 4 5\n"),None);
        assert_eq!(parse_storage_stats(b"1B-blocks Avail\n 4 0\n"),
            Some(Storage::Mounted{total:4,free:0}));
        assert_eq!(format_storage(5*1024*1024*1024+512*1024*1024),"5,5 GiB");
    }
}

const SECTIONS: [&str;8] = ["Geral","Internet","Tela","Áudio","Controles","Energia","Armazenamento","Sobre"];
const TABS: [&str;4] = ["Descobrir","Jogos","Aplicativos","Instalados"];
const STORE: [(&str,&str,Color);4] = [
    ("RdX Explorer","Gerenciador de arquivos",Color::RGB(132,113,75)),
    ("PortMaster","Biblioteca de ports",Color::RGB(60,106,151)),
    ("Cave Story","Plataforma · exemplo do catálogo",Color::RGB(100,68,111)),
    ("Maldita Castilla","Ação e plataforma · exemplo",Color::RGB(123,72,62)),
];

pub(super) struct System {
    pub quick: bool,
    pub wifi: wifi_ui::WifiView,
    pub telemetry: shell_core::Telemetry,
    pub battery: shell_battery::Monitor,
    pub quick_since: Instant,
    quick_row: usize,
    pub animations: bool,
    pub theme: theme::Theme,
    pub game_fps: bool,
    pub navigation_sounds: bool,
    brightness: shell_brightness::Brightness,
    audio: shell_audio::Audio,
    audio_next: Instant,
    storage: Storage,
    controller_test: Option<ControllerTest>,
    prefs: shell_preferences::Preferences,
    section: usize,
    setting_row: usize,
    editing: bool,
    tab: usize,
    listing: usize,
    pub search: Option<String>,
}

impl System {
    pub fn new() -> Self {
        Self { quick:false, wifi:wifi_ui::WifiView::default(), telemetry:shell_core::Telemetry::default(), battery:shell_battery::Monitor::default(), quick_since:Instant::now(), quick_row:0,
            animations:true, theme:theme::Theme::default(), game_fps:true, navigation_sounds:true, brightness:shell_brightness::Brightness::preview(), audio:shell_audio::Audio::preview(), audio_next:Instant::now(), storage:Storage::Desktop, controller_test:None, prefs:shell_preferences::Preferences::default(), section:0, setting_row:0, editing:false,
            tab:0, listing:0, search:None }
    }
    pub fn enable_local_services(&mut self) {
        self.wifi.backend=shell_wifi::Wifi::system();
        self.wifi.portable=portable_runtime();
        self.prefs=shell_preferences::Preferences::local();
        self.animations=self.prefs.load_animations().unwrap_or_else(|e| {
            eprintln!("Felivium: não consegui ler as preferências: {e}");
            true
        });
        self.theme=self.prefs.load_theme().unwrap_or_default();
        self.game_fps=self.prefs.load_game_fps().unwrap_or(true);
        self.navigation_sounds=self.prefs.load_navigation_sounds().unwrap_or(true);
        self.audio=shell_audio::Audio::system();
        self.brightness=shell_brightness::Brightness::system();
        self.battery=shell_battery::Monitor::system(Instant::now());
    }
    pub fn toggle_quick(&mut self) {
        self.quick = !self.quick;
        self.quick_since = Instant::now();
        if self.quick {
            self.brightness.refresh();
            self.audio.refresh();
            self.audio_next=Instant::now()+Duration::from_millis(500);
            self.wifi.backend.request(shell_wifi::Action::Status);
            self.quick_since=Instant::now();
            self.telemetry.start(self.quick_since);
        }
    }
    pub fn input(&mut self, value:&str) {
        if let Some(q)=&mut self.search {
            if !value.contains('/') && q.chars().count()+value.chars().count()<=32 {
                q.push_str(value);
                self.listing=0;
            }
        }
    }
    pub fn refresh_quick(&mut self, now: Instant) -> bool {
        if self.quick && self.telemetry.refresh(now) {
            self.brightness.refresh();
            return true;
        }
        false
    }
    pub fn audio_wait_ms(&self, now:Instant, settings:bool)->Option<u32> {
        (self.quick || settings && self.section==3).then(||
            self.audio_next.saturating_duration_since(now).as_millis().clamp(16,500) as u32)
    }
    pub fn refresh_visible_audio(&mut self,now:Instant,settings:bool)->bool {
        if !(self.quick || settings && self.section==3) || now<self.audio_next {return false;}
        self.audio_next=now+Duration::from_millis(500);
        self.audio.refresh()
    }
    #[cfg(test)]
    pub(super) fn current_section(&self)->usize {self.section}
    pub(super) fn select_settings_section(&mut self,section:usize){
        self.section=section.min(SECTIONS.len()-1);
        self.setting_row=0;
        self.editing=false;
        self.refresh_section();
    }
    fn refresh_section(&mut self) {
        if self.section==1 {self.wifi.backend.request(shell_wifi::Action::Status);}
        if self.section==2 {self.brightness.refresh();}
        if self.section==3 {self.audio.refresh();self.audio_next=Instant::now()+Duration::from_millis(500);}
        if self.section==6 {self.storage=Storage::read(self.wifi.portable);}
    }
    pub fn quick_key(&mut self,k:Keycode) {
        match k {
            Keycode::Escape | Keycode::F6 => self.toggle_quick(),
            Keycode::Up => self.quick_row=self.quick_row.saturating_sub(1),
            Keycode::Down => self.quick_row=(self.quick_row+1).min(2),
            Keycode::Return | Keycode::KpEnter if self.quick_row==2=>self.wifi.show(),
            Keycode::Left | Keycode::Right if self.quick_row==0 => { self.brightness.adjust(k==Keycode::Right); },
            Keycode::Left | Keycode::Right if self.quick_row==1 => {self.audio.adjust(k==Keycode::Right);}
            _=>{}
        }
    }
    pub fn settings_key(&mut self,k:Keycode) -> Option<&'static str> {
        if !self.editing {
            match k {
                Keycode::Up => {
                    self.section=self.section.saturating_sub(1);
                    self.refresh_section();
                }
                Keycode::Down => {
                    self.section=(self.section+1).min(SECTIONS.len()-1);
                    self.refresh_section();
                }
                Keycode::Right | Keycode::Return | Keycode::KpEnter if self.section==1=>self.wifi.show(),
                Keycode::Return | Keycode::KpEnter if self.section==4=>self.controller_test=Some(ControllerTest::default()),
                Keycode::Right if self.section==4=>{},
                Keycode::Return | Keycode::KpEnter if self.section==6=>self.refresh_section(),
                Keycode::Right if self.section==6=>{},
                Keycode::Right | Keycode::Return | Keycode::KpEnter => {self.editing=true;self.setting_row=0;}
                _=>{}
            }
        } else {
            match k {
                Keycode::Escape => {self.editing=false;return None;}
                Keycode::Up => self.setting_row=self.setting_row.saturating_sub(1),
                Keycode::Down => self.setting_row=(self.setting_row+1).min(self.rows().len()-1),
                Keycode::Right | Keycode::Left if matches!(self.section,2|3) && self.setting_row==0 => {
                    if self.section==2 {
                        if !self.brightness.adjust(k==Keycode::Right) { return Some(self.brightness.unavailable_notice()); }
                    }
                    else if !self.audio.adjust(k==Keycode::Right) { return Some("Saída de áudio indisponível"); }
                }
                Keycode::Left | Keycode::Right | Keycode::Return | Keycode::KpEnter if self.section==2 && self.setting_row==1=>{
                    self.game_fps=!self.game_fps;
                    if self.prefs.save_game_fps(self.game_fps).is_err() {return Some("FPS alterado só nesta sessão");}
                    return Some(if self.game_fps{"FPS ligado no próximo jogo"}else{"FPS desligado no próximo jogo"});
                }
                Keycode::Left | Keycode::Right | Keycode::Return | Keycode::KpEnter if self.section==3 && self.setting_row==1=>{
                    self.navigation_sounds=!self.navigation_sounds;
                    if self.prefs.save_navigation_sounds(self.navigation_sounds).is_err() {
                        return Some("Som alterado só nesta sessão");
                    }
                    return None;
                }
                Keycode::Left | Keycode::Right | Keycode::Return | Keycode::KpEnter if self.section==0 && self.setting_row==1=>{
                    self.theme=match k {
                        Keycode::Left=>theme::Theme::Original,
                        Keycode::Right=>theme::Theme::Grafite,
                        _=>self.theme.other(),
                    };
                    return if self.prefs.save_theme(self.theme).is_err(){Some("Tema alterado só nesta sessão")}else{None};
                }
                Keycode::Left => self.editing=false,
                Keycode::Return | Keycode::KpEnter => {
                    if self.section==0 && self.setting_row==2 {
                        self.animations=!self.animations;
                        if let Err(error)=self.prefs.save_animations(self.animations) {
                            eprintln!("Felivium: preferências não salvas: {error}");
                            return Some("Preferência aplicada só nesta sessão");
                        }
                    }
                    else {return Some("Opção sem integração nesta versão");}
                }
                _=>{}
            }
        }
        None
    }
    pub(super) fn opens_power_menu(&self,k:Keycode)->bool {
        self.section==5 && self.editing && self.setting_row==3
            && matches!(k,Keycode::Return|Keycode::KpEnter)
    }
    pub(super) fn controller_test_open(&self) -> bool {self.controller_test.is_some()}
    pub(super) fn test_controller_event(&mut self, event: &Event)->bool {
        if self.controller_test.as_mut().is_some_and(|test| test.input(event,Instant::now())) {
            self.controller_test=None;
            return true;
        }
        false
    }
    pub fn editing(&self)->bool {self.editing}
    pub fn wifi_visible(&self,settings:bool)->bool {self.quick || self.wifi.open || settings && self.section==1}
    fn rows(&self)->Vec<(&'static str,String)> {
        let values:Vec<(&str,&str)>=match self.section {
            0=>vec![("Idioma","Português"),("Tema",self.theme.name()),("Animações",if self.animations {"Ativadas"} else {"Desativadas"}),("Inicialização","Modo de teste"),("Atualizações","Não conectadas")],
            1=>vec![("Wi-Fi",self.wifi.backend.state.label()),("Gerenciar redes","A  Abrir")],
            2=>return vec![("Brilho",self.brightness.label()),("Contador de FPS",if self.game_fps {"Ligado"} else {"Desligado"}.into()),("Controle da tela",self.brightness.description().into()),("Área do launcher","1024 × 768".into()),("Proporção","4:3".into())],
            3=>return vec![("Volume",self.audio.label()),("Sons de navegação",if self.navigation_sounds {"Ligados"} else {"Desligados"}.into()),("Áudio",self.audio.description().into())],
            4=>vec![("Testar controle","A  Abrir"),("Entrada","Controle"),("Abas","L1 / R1"),("Menu","Start + Select"),("Acesso rápido","Select")],
            5=>return vec![("Bateria",self.battery.reading.percent_label()),("Estado",self.battery.reading.state_label().into()),
                ("Perfil","Não integrado".into()),("Opções de energia","A  Abrir".into())],
            6=>return self.storage.rows(),
            _=>vec![("Nome","Felivium OS"),("Versão",env!("CARGO_PKG_VERSION")),
                ("Edição","Teste"),("Base","Linux"),
                ("Ambiente",if self.wifi.portable {"R36H · ARM64"} else {"Teste no computador"})],
        };
        values.into_iter().map(|(k,v)|(k,v.into())).collect()
    }
    fn items(&self)->Vec<usize> {
        let q = self.search.as_deref().unwrap_or("").to_lowercase();
        let ids:&[usize] = match self.tab {0|2=>&[0,1],1=>&[2,3],_=>&[]};
        ids.iter().copied().filter(|&i| STORE[i].0.to_lowercase().contains(q.trim())).collect()
    }
    pub fn store_key(&mut self,k:Keycode)->Option<&'static str> {
        if self.search.is_some() {
            match k {
                Keycode::Escape=>{self.search=None;self.listing=0;}
                Keycode::Backspace=>{self.search.as_mut().unwrap().pop();self.listing=0;}
                Keycode::Return | Keycode::KpEnter if !self.items().is_empty()=>return Some("Downloads ainda não conectados"),
                _=>{}
            }
            return None;
        }
        match k {
            Keycode::Left | Keycode::Right=>{
                self.tab=(self.tab+if k==Keycode::Left {TABS.len()-1} else {1})%TABS.len();
                self.listing=0;
            }
            Keycode::Up=>self.listing=self.listing.saturating_sub(1),
            Keycode::Down=>self.listing=(self.listing+1).min((self.items().len()+usize::from(self.tab==0)).saturating_sub(1)),
            Keycode::Slash=>{self.search=Some(String::new());self.listing=0;}
            Keycode::Return | Keycode::KpEnter if self.tab==0 && self.listing==0=>{self.tab=1;self.listing=0;}
            Keycode::Return | Keycode::KpEnter if !self.items().is_empty()=>return Some("Downloads ainda não conectados"),
            _=>{}
        }
        None
    }
}

fn fill(c:&mut Canvas<Window>, area:Rect, color:Color)->Result<(),String> {
    c.set_draw_color(color);
    c.fill_rect(area)
}
fn dot(c:&mut Canvas<Window>, x:i32,y:i32,r:i32,color:Color)->Result<(),String> {
    c.set_draw_color(color);
    for dy in -r..=r {
        let dx=((r*r-dy*dy) as f32).sqrt() as i32;
        c.draw_line(Point::new(x-dx,y+dy),Point::new(x+dx,y+dy))?;
    }
    Ok(())
}
fn line(c:&mut Canvas<Window>,x:i32,y:i32,end:i32)->Result<(),String> {
    c.set_draw_color(theme::palette().line);
    c.draw_line(Point::new(x,y),Point::new(end,y))
}

pub(super) fn quick(c:&mut Canvas<Window>,t:&mut Lettering,s:&System,now:Instant)->Result<(),String> {
    let f=if s.animations {(now.duration_since(s.quick_since).as_secs_f32()/TRANSITION.as_secs_f32()).min(1.0)} else {1.0};
    let f=1.0-(1.0-f).powi(3);
    c.set_blend_mode(BlendMode::Blend);
    fill(c,Rect::new(0,0,SIZE.0,SIZE.1),Color::RGBA(0,0,0,(156.0*f) as u8))?;
    c.set_blend_mode(BlendMode::None);
    let x=1024-(504.0*f).round() as i32;
    rounded(c,x,0,504,768,12,theme::palette().panel)?;
    say!(c,t,"Acesso rápido",37,true,x+38,62,0.0,WHITE);
    say!(c,t,s.audio.description(),18,false,x+38,108,0.0,MUTED);
    let sliders=[
        ("Brilho",s.brightness.level(),s.brightness.label()),
        ("Volume",s.audio.level().map(|v|v.percent),s.audio.label()),
    ];
    for (i,(label,val,text)) in sliders.into_iter().enumerate() {
        let y=157+i as i32*110;
        if s.quick_row==i {rounded(c,x+24,y-22,456,89,10,theme::palette().selected)?;}
        say!(c,t,label,26,false,x+38,y,0.0,WHITE);
        if i==0 {say!(c,t,s.brightness.description(),17,false,x+38,y+25,0.0,MUTED);}
        say!(c,t,&text,24,true,x+464,y,1.0,if val.is_some(){theme::palette().accent}else{MUTED});
        rounded(c,x+40,y+39,422,8,4,theme::palette().line)?;
        if let Some(val)=val {
            let width=(u32::from(val)*422/100).min(422);
            if width>=8 {rounded(c,x+40,y+39,width,8,4,theme::palette().accent)?;}
            dot(c,x+40+width as i32,y+43,10,WHITE)?;
        }
    }
    if s.quick_row==2 {rounded(c,x+24,366,456,48,10,theme::palette().selected)?;}
    say!(c,t,"Wi-Fi",26,false,x+38,388,0.0,WHITE);
    say!(c,t,s.wifi.backend.state.label(),22,false,x+464,388,1.0,theme::palette().accent);
    say!(c,t,"Bateria",26,false,x+38,453,0.0,WHITE);
    say!(c,t,&s.battery.reading.summary(),20,false,x+464,453,1.0,theme::palette().accent);
    line(c,x+38,502,x+465)?;
    for (i, (label,value)) in ["CPU","RAM usada","Temp. CPU"].into_iter().zip(s.telemetry.labels()).enumerate() {
        let col=x+38+144*i as i32;
        say!(c,t,label,21,false,col,548,0.0,MUTED);
        say!(c,t,&value,26,true,col,588,0.0,WHITE);
    }
    say!(c,t,if s.quick_row==2 {"A  Gerenciar redes"} else {"↑ ↓ Selecionar  ·  ← → Ajustar"},18,false,x+38,688,0.0,MUTED);
    say!(c,t,"B  Fechar",18,false,x+464,725,1.0,MUTED);
    Ok(())
}

pub(super) fn settings(c:&mut Canvas<Window>,t:&mut Lettering,s:&System,notice:Option<&str>)->Result<(),String> {
    if let Some(test)=&s.controller_test {return test.draw(c,t);}

    c.set_draw_color(theme::palette().background);c.clear();
    brand(c,t,32)?;
    say!(c,t,"Configurações",43,true,30,114,0.0,WHITE);
    rounded(c,32,167,303,480,12,theme::palette().panel)?;
    for (i,label) in SECTIONS.iter().enumerate() {
        let y=200+i as i32*58;
        if i==s.section { rounded(c,44,y-22,279,44,8,theme::palette().selected)?; }
        say!(c,t,label,24,i==s.section,60,y,0.0,if i==s.section{theme::palette().accent}else{MUTED});
    }
    say!(c,t,SECTIONS[s.section],35,true,369,204,0.0,WHITE);
    for (i,(label,value)) in s.rows().iter().enumerate() {
        let y=281+i as i32*73;
        if s.editing && s.setting_row==i { rounded(c,360,y-26,630,55,10,theme::palette().selected)?; }
        say!(c,t,label,25,false,370,y,0.0,WHITE);
        if s.section==0 && i==1 {
            for (idx,choice) in [theme::Theme::Original,theme::Theme::Grafite].into_iter().enumerate() {
                let x=705+idx as i32*138;
                let current=s.theme==choice;
                let p=theme::palette();
                rounded(c,x,y-19,129,38,8,if current{p.accent}else{p.panel})?;
                say!(c,t,choice.name(),20,current,x+64,y,0.5,if current{p.background}else{WHITE});
            }
        } else {
            say!(c,t,value,23,false,981,y,1.0,theme::palette().accent);
        }
        line(c,370,y+36,990)?;
    }
    if let Some(n)=notice {say!(c,t,n,18,false,370,641,0.0,MUTED);}
    if s.section==4 {foot(c,t,"↑ ↓  Configurações","A  Testar controle  ·  B  Voltar")}
    else if s.section==6 {foot(c,t,"↑ ↓  Configurações","A  Atualizar  ·  B  Voltar")}
    else if s.section==7 {foot(c,t,"↑ ↓  Configurações","B  Voltar")}
    else {foot(c,t,"← →  Alternar coluna","A  Alterar  ·  B  Voltar")}
}

pub(super) fn store(c:&mut Canvas<Window>,t:&mut Lettering,s:&System,notice:Option<&str>)->Result<(),String> {
    c.set_draw_color(theme::palette().background);c.clear();
    t.mark(c,32,72,60,34)?;
    say!(c,t,"Felivium Store",42,true,108,72,0.0,WHITE);
    let search=if let Some(text)=&s.search {format!("Buscar: {}",text.chars().take(20).collect::<String>())} else {"Buscar".into()};
    say!(c,t,&search,21,true,992,76,1.0,MUTED);
    for (i,name) in TABS.iter().enumerate() {
        say!(c,t,name,23,s.tab==i,33+i as i32*216,144,0.0,if s.tab==i{theme::palette().accent}else{MUTED});
    }
    let banner=s.tab==0;
    if banner {
        box_focus(c,32,187,960,175,s.listing==0,Color::RGB(34,58,77))?;
        say!(c,t,"Explore novos jogos",42,true,63,233,0.0,WHITE);
        say!(c,t,"Ports e projetos da comunidade.",24,false,64,287,0.0,MUTED);
        say!(c,t,"Explorar →",24,true,64,332,0.0,theme::palette().accent);
    }
    let items=s.items();
    for (n,i) in items.iter().copied().enumerate() {
        let (name,desc,color)=STORE[i];
        let y=if banner{395}else{222}+n as i32*113;
        if s.listing==n+usize::from(banner) {rounded(c,32,y-7,960,96,12,theme::palette().panel)?;}
        rounded(c,40,y,80,80,12,color)?;
        say!(c,t,name,26,true,145,y+25,0.0,WHITE);
        say!(c,t,desc,21,false,145,y+57,0.0,MUTED);
        rounded(c,825,y+12,151,56,10,theme::palette().selected)?;
        say!(c,t,"Instalar",22,false,900,y+39,0.5,theme::palette().accent);
    }
    if items.is_empty() { say!(c,t,if s.tab==3{"Nenhuma instalação registrada"}else{"Nenhum item encontrado"},25,false,512,465,0.5,MUTED); }
    if let Some(n)=notice {say!(c,t,n,18,false,45,640,0.0,MUTED);}
    foot(c,t,"Catálogo de demonstração","A  Selecionar  ·  B  Voltar")
}

pub(super) fn test() {
    let mut s=System::new();
    s.toggle_quick();
    s.quick_key(Keycode::Right);
    assert_eq!(s.brightness.level(),Some(75));
    s.quick_key(Keycode::Down);
    s.quick_key(Keycode::Left);
    assert_eq!(s.audio.level().unwrap().percent,50);
    s.quick_key(Keycode::Escape);
    assert!(!s.quick);
    s.settings_key(Keycode::Right);
    s.settings_key(Keycode::Down);
    assert_eq!(s.theme,theme::Theme::Grafite);
    assert_eq!(s.settings_key(Keycode::Return),None);
    assert_eq!(s.theme,theme::Theme::Original);
    s.settings_key(Keycode::Right);
    assert_eq!(s.theme,theme::Theme::Grafite);
    s.settings_key(Keycode::Down);
    s.settings_key(Keycode::Return);
    assert!(!s.animations);
    for k in [Keycode::Escape,Keycode::Down,Keycode::Down,Keycode::Return,Keycode::Down] {s.settings_key(k);}
    assert!(s.game_fps);
    assert_eq!(s.settings_key(Keycode::Return),Some("FPS desligado no próximo jogo"));
    assert!(!s.game_fps);
    s.store_key(Keycode::Return);
    assert_eq!(s.tab,1);
    s.store_key(Keycode::Slash);
    s.input("cave");
    assert_eq!(s.items(),vec![2]);
    assert_eq!(s.store_key(Keycode::Return),Some("Downloads ainda não conectados"));
}

#[cfg(test)]
mod isolated {
    use super::*;
    #[test]
    fn brightness_quick_and_settings_share_one_panel() {
        use std::{fs, os::unix::fs::PermissionsExt, time::{SystemTime, UNIX_EPOCH}};
        let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("felivium-light-{}-{stamp}",std::process::id()));
        fs::create_dir(&root).unwrap();
        let mock=root.join("lcd");
        fs::create_dir(&mock).unwrap();
        let value=mock.join("brightness");
        fs::write(mock.join("max_brightness"),b"200\n").unwrap();
        fs::write(&value,b"70\n").unwrap();
        let read=||fs::read_to_string(&value).unwrap().trim().parse::<u32>().unwrap();
        let mut shell=System::new();
        shell.brightness=shell_brightness::Brightness::for_root(root.clone());
        shell.toggle_quick();
        assert_eq!(shell.brightness.label(),"35%");
        assert_eq!(read(),70); // opening the panel was read-only
        shell.quick_key(Keycode::Right);
        assert_eq!(read(),80);
        assert_eq!(shell.brightness.label(),"40%");
        shell.quick_key(Keycode::Escape);
        for k in [Keycode::Down,Keycode::Down,Keycode::Return,Keycode::Left] {
            assert_eq!(shell.settings_key(k),None);
        }
        assert_eq!(read(),70);
        for _ in 0..20 { assert_eq!(shell.settings_key(Keycode::Left),None); }
        assert_eq!(read(),20);
        fs::write(mock.join("actual_brightness"),b"22\n").unwrap();
        shell.brightness.refresh();
        assert_eq!(shell.brightness.label(),"11%");
        fs::set_permissions(&value,fs::Permissions::from_mode(0o444)).unwrap();
        if fs::OpenOptions::new().write(true).open(&value).is_err() {
            assert!(shell.settings_key(Keycode::Right).is_some());
            assert_eq!(read(),20);
            assert_eq!(shell.brightness.description(),"Somente leitura");
        }
        let other=root.join("other");
        fs::create_dir(&other).unwrap();
        fs::write(other.join("brightness"),b"50\n").unwrap();
        fs::write(other.join("max_brightness"),b"100\n").unwrap();
        assert!(shell.settings_key(Keycode::Right).is_some());
        assert_eq!(shell.brightness.description(),"Mais de uma tela");
        assert_eq!(read(),20);
        fs::remove_dir_all(root).unwrap();
        shell.brightness.refresh();
        assert_eq!(shell.brightness.label(),"Indisponível");
    }

    #[test]
    #[ignore = "requires tools/testar_shell_isolado.py and its private virtual sink"]
    fn preferences_and_volume_from_shell() {
        use std::os::unix::fs::FileTypeExt;
        let runtime=PathBuf::from(std::env::var_os("PIPEWIRE_RUNTIME_DIR").unwrap());
        let root=runtime.parent().unwrap();
        assert_eq!(root.parent(),Some(std::path::Path::new("/tmp")));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with("felivium-audio-"));
        assert_eq!(std::env::var_os("XDG_CONFIG_HOME"),Some(root.join("config").into_os_string()));
        assert!(std::fs::metadata(runtime.join("pipewire-0")).unwrap().file_type().is_socket());
        let probe=std::process::Command::new("/usr/bin/wpctl").args(["inspect","@DEFAULT_AUDIO_SINK@"])
            .output().unwrap();
        assert!(probe.status.success() && String::from_utf8_lossy(&probe.stdout).contains(r#"node.name = "felivium_test_sink""#));
        let base_volume=|s: &System| s.audio.level().unwrap().percent;
        let mut s=System::new();
        s.enable_local_services();
        assert!(s.animations);
        for k in [Keycode::Return,Keycode::Down,Keycode::Down,Keycode::Return] {
            assert_eq!(s.settings_key(k),None);
        }
        assert!(!s.animations);
        let mut reopened=System::new();
        reopened.enable_local_services();
        assert!(!reopened.animations);
        reopened.toggle_quick();
        let initial=base_volume(&reopened);
        assert!((5..=100).contains(&initial));
        reopened.quick_key(Keycode::Down);
        reopened.quick_key(Keycode::Left);
        assert_eq!(base_volume(&reopened),initial-5);
        reopened.quick_key(Keycode::Right);
        assert_eq!(base_volume(&reopened),initial);
        // Settings → Audio shares the same live control, not a separate slider.
        for k in [Keycode::Down,Keycode::Down,Keycode::Down,Keycode::Return,Keycode::Left] {
            assert_eq!(reopened.settings_key(k),None);
        }
        assert_eq!(base_volume(&reopened),initial-5);
    }
}

use sdl2::controller::Axis;

const TEST_BUTTONS:[(Button,&str);15]=[
    (Button::DPadUp,"↑"),(Button::DPadDown,"↓"),(Button::DPadLeft,"←"),(Button::DPadRight,"→"),
    (Button::A,"A"),(Button::B,"B"),(Button::X,"X"),(Button::Y,"Y"),
    (Button::LeftShoulder,"L1"),(Button::RightShoulder,"R1"),
    (Button::LeftStick,"L3"),(Button::RightStick,"R3"),
    (Button::Back,"Select"),(Button::Start,"Start"),(Button::Guide,"Guia"),
];

#[derive(Default)]
struct ControllerTest {
    device: Option<u32>,
    disconnected:bool,
    buttons:[bool;15],
    axes:[i16;6],
    b_start: Option<Instant>,
}

impl ControllerTest {
    fn input(&mut self,event:&Event,now:Instant)->bool {
        match *event {
            Event::KeyDown{keycode:Some(Keycode::Escape),repeat:false,..}=>return true,
            Event::ControllerDeviceRemoved{which,..} if self.device==Some(which)=>{
                *self=Self{disconnected:true,..Self::default()};
            }
            Event::ControllerButtonDown{which,button,..} | Event::ControllerButtonUp{which,button,..}=>{
                let down=matches!(event,Event::ControllerButtonDown{..});
                if let Some(index)=TEST_BUTTONS.iter().position(|&(b,_)| b==button) {
                    if self.device.is_none() && down {
                        self.device=Some(which);
                        self.disconnected=false;
                    }
                    if self.device!=Some(which) {return false;}
                    self.buttons[index]=down;
                    if button==Button::B {
                        if down {self.b_start.get_or_insert(now);}
                        else if self.b_start.take().is_some_and(|began| now.saturating_duration_since(began)>=Duration::from_millis(700)){return true;}
                    }
                    if self.buttons[12] && self.buttons[13] {return true;}
                }
            }
            Event::ControllerAxisMotion{which,axis,value,..}=>{
                if self.device.is_none() && value.unsigned_abs()>12_000 {
                    self.device=Some(which);
                    self.disconnected=false;
                }
                if self.device==Some(which) {
                    self.axes[match axis {
                        Axis::LeftX=>0, Axis::LeftY=>1, Axis::RightX=>2, Axis::RightY=>3,
                        Axis::TriggerLeft=>4, Axis::TriggerRight=>5,
                    }]=value;
                }
            }
            _=>{},
        }
        false
    }

    fn draw(&self,c:&mut Canvas<Window>,t:&mut Lettering)->Result<(),String>{
        c.set_draw_color(theme::palette().background);c.clear();
        brand(c,t,32)?;
        say!(c,t,"Teste do controle",43,true,32,112,0.0,WHITE);
        let state=if self.device.is_some() {"Recebendo entradas"} else if self.disconnected {
            "Controle desconectado. Pressione um botão em outro controle."
        } else {"Pressione um botão ou mova um analógico para começar."};
        say!(c,t,state,22,false,32,166,0.0,MUTED);
        for (i,(_,label)) in TEST_BUTTONS.iter().enumerate() {
            let x=32+(i%5) as i32*192;
            let y=217+(i/5) as i32*57;
            rounded(c,x,y,180,47,8,if self.buttons[i] {theme::palette().selected} else {theme::palette().panel})?;
            say!(c,t,label,22,self.buttons[i],x+90,y+23,0.5,if self.buttons[i] {theme::palette().accent} else {MUTED});
        }
        for (i,label) in ["Esquerdo X","Esquerdo Y","Direito X","Direito Y","L2","R2"].iter().enumerate(){
            let x=32+(i%2) as i32*490;
            let y=423+(i/2) as i32*73;
            let percent=(i32::from(self.axes[i])*100/32767).clamp(if i>=4 {0} else {-100},100);
            let value=format!("{percent}%");
            say!(c,t,label,21,false,x,y,0.0,WHITE);
            say!(c,t,&value,21,true,x+442,y,1.0,theme::palette().accent);
            rounded(c,x,y+21,442,8,4,theme::palette().line)?;
            let extent=if i>=4 {442} else {221};
            let bar=percent.unsigned_abs()*extent/100;
            if bar>0 {
                let origin=if i>=4 {x} else if percent<0 {x+221-bar as i32} else {x+221};
                fill(c,Rect::new(origin,y+21,bar,8),theme::palette().accent)?;
            }
        }
        foot(c,t,"Somente leitura","Segure e solte B · Start + Select")
    }
}

#[cfg(test)]
#[test]
fn controller_test_reads_axes_buttons_disconnect_and_exit_without_writes(){
    let mut d=ControllerTest::default();
    let t=Instant::now();
    let axis=|which,axis,value| Event::ControllerAxisMotion{timestamp:0,which,axis,value};
    let down=|which,button| Event::ControllerButtonDown{timestamp:0,which,button};
    let up=|which,button| Event::ControllerButtonUp{timestamp:0,which,button};
    assert!(!d.input(&axis(1,Axis::LeftX,100),t));
    assert_eq!(d.device,None); // stick drift does not select an unrelated device
    assert!(!d.input(&axis(3,Axis::RightY,24500),t));
    assert_eq!(d.device,Some(3));
    assert_eq!(d.axes[3],24500);
    assert!(!d.input(&down(4,Button::B),t));
    assert!(!d.buttons[5]);
    assert!(!d.input(&down(3,Button::B),t));
    assert!(d.buttons[5]);
    assert!(!d.input(&up(3,Button::B),t+Duration::from_millis(690)));
    assert!(!d.buttons[5]);
    assert!(!d.input(&Event::ControllerDeviceRemoved{timestamp:0,which:3},t));
    assert_eq!(d.device,None);
    assert!(d.disconnected);
    assert_eq!(d.axes,[0;6]);
    assert!(!d.input(&down(5,Button::B),t));
    assert!(d.input(&up(5,Button::B),t+Duration::from_millis(710)));
}

#[cfg(test)]
#[test]
fn controller_test_opens_from_settings_and_start_select_exits() {
    let mut s=System::new();
    for _ in 0..4 { s.settings_key(Keycode::Down); }
    s.settings_key(Keycode::Return);
    assert!(s.controller_test_open());
    let btn=|which,button| Event::ControllerButtonDown{timestamp:0,which,button};
    assert!(!s.test_controller_event(&btn(1,Button::Start)));
    assert!(!s.test_controller_event(&btn(2,Button::Back)));
    assert!(s.test_controller_event(&btn(1,Button::Back)));
    assert!(!s.controller_test_open());
    assert_eq!(s.section,4);
}
