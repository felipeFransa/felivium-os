mod media_music;
mod catalog;
mod demo;
mod pause;
mod port;
mod boot_recovery;
mod navigation_sound;
mod theme;
mod screens;
mod shell_core;
mod shell_preferences;
mod shell_audio;
mod shell_brightness;
mod shell_battery;
mod shell_wifi;
mod update_status;

use catalog::{Catalog,Game};

use std::{collections::HashMap, path::PathBuf, time::{Duration, Instant}};
use fontdue::{Font, FontSettings};
use sdl2::{
    controller::{Button, GameController}, event::Event, GameControllerSubsystem,
    keyboard::{Keycode, Mod},
    pixels::{Color, PixelFormatEnum},
    rect::{Point, Rect},
    render::{BlendMode, Canvas, Texture, TextureCreator},
    surface::Surface,
    video::{Window, WindowContext},
};

const SIZE: (u32, u32) = (1024, 768);
const BRAND_WIDTH: u32 = 84;
const BRAND_HEIGHT: u32 = 48;
const BRAND_RGBA: &[u8; 84 * 48 * 4] = include_bytes!("../assets/boot/fv-marca.rgba");
const TRANSITION: Duration = Duration::from_millis(180);
const WHITE: Color = Color::RGB(241, 245, 249);
const MUTED: Color = Color::RGB(145, 165, 177);
// Semantic game action: colors stay fixed when a theme changes.
const PLAY_GREEN: Color = Color::RGB(115, 202, 139);
const PLAY_INK: Color = Color::RGB(18, 41, 27);
const OFF: Color = MUTED;
type Tone = [u8; 3];

const HOME_TONES: [Tone;4] = [[22,43,55],[25,39,73],[54,38,45],[46,35,62]];
const GRAFITE_HOME_TONES: [Tone;4] = [[44,52,59],[43,49,57],[49,49,51],[47,48,55]];
const HOME_COVERS: [Color;4] = [
    Color::RGB(48,89,74), Color::RGB(55,69,116), Color::RGB(103,61,63), Color::RGB(91,59,100)
];

struct Home {
    selected: usize,
    from: Tone,
    from_grafite: Tone,
    since: Instant,
    notice: bool,
}

fn blend(a: Tone, b: Tone, t: f32) -> Tone {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

fn rgb(t: Tone) -> Color { Color::RGB(t[0], t[1], t[2]) }

impl Home {
    fn new() -> Self {
        Self { selected: 0, from: HOME_TONES[0], from_grafite: GRAFITE_HOME_TONES[0], since: Instant::now(), notice: false }
    }

    fn tone(&self, now: Instant) -> Tone { self.tone_for(now, theme::Theme::Original) }
    fn tone_for(&self,now:Instant,choice:theme::Theme)->Tone {
        let t=(now.saturating_duration_since(self.since).as_secs_f32()/TRANSITION.as_secs_f32()).min(1.0);
        let (from,tones)=match choice {
            theme::Theme::Original=>(self.from,&HOME_TONES),
            theme::Theme::Grafite=>(self.from_grafite,&GRAFITE_HOME_TONES),
        };
        blend(from,tones[self.selected],t*t*(3.0-2.0*t))
    }

    fn handle(&mut self, event: Event, count: usize) -> bool {
        let shift = match event {
            Event::Quit { .. } | Event::KeyDown { keycode: Some(Keycode::Escape), .. } => return false,
            Event::KeyDown { keycode: Some(Keycode::Left), repeat: false, .. } => count - 1,
            Event::KeyDown { keycode: Some(Keycode::Right), repeat: false, .. } => 1,
            Event::KeyDown { keycode: Some(Keycode::Return | Keycode::KpEnter), repeat: false, .. } => {
                self.notice = true;
                return true;
            }
            _ => return true,
        };
        let now = Instant::now();
        self.from = self.tone(now);
        self.from_grafite=self.tone_for(now,theme::Theme::Grafite);
        self.since = now;
        self.selected = (self.selected + shift) % count;
        self.notice = false;
        true
    }
}

struct Lettering<'a> {
    regular: Font,
    bold: Font,
    fallback: Font,
    creator: &'a TextureCreator<WindowContext>,
    words: HashMap<(String, u16, bool), Texture<'a>>,
    mark: Texture<'a>,
    images: HashMap<PathBuf, Option<Texture<'a>>>,
    captures: HashMap<PathBuf, Option<Texture<'a>>>,
    achievement_cover:Option<Texture<'a>>,
}

impl<'a> Lettering<'a> {
    fn new(creator: &'a TextureCreator<WindowContext>) -> Result<Self, String> {
        let regular = Font::from_bytes(include_bytes!("../assets/Inter-Regular.ttf") as &[u8], FontSettings::default()).map_err(str::to_owned)?;
        let bold = Font::from_bytes(include_bytes!("../assets/Inter-Bold.ttf") as &[u8], FontSettings::default()).map_err(str::to_owned)?;
        let fallback = Font::from_bytes(include_bytes!("../assets/DejaVuSans.ttf") as &[u8], FontSettings::default()).map_err(str::to_owned)?;
        let mut mark=creator.create_texture_static(PixelFormatEnum::RGBA32,BRAND_WIDTH,BRAND_HEIGHT).map_err(|e|e.to_string())?;
        mark.update(None,BRAND_RGBA,(BRAND_WIDTH*4) as usize).map_err(|e|e.to_string())?;
        mark.set_blend_mode(BlendMode::Blend);
        Ok(Self { regular, bold, fallback, creator, mark, words: HashMap::new(), images: HashMap::new(), captures: HashMap::new(), achievement_cover:None })
    }

    fn mark(&self,c:&mut Canvas<Window>,x:i32,center_y:i32,w:u32,h:u32)->Result<(),String> {
        c.copy(&self.mark,None,Rect::new(x,center_y-h as i32/2,w,h))
    }

    fn brand(&mut self,c:&mut Canvas<Window>,x:i32,y:i32)->Result<(),String> {
        self.mark(c,x,y,49,28)?;
        self.ink(c,"FELIVIUM OS",24,true,Point::new(x+60,y),0.0,WHITE)
    }

    fn cover(&mut self, c: &mut Canvas<Window>, path: Option<PathBuf>, area: Rect) -> Result<bool,String> {
        let Some(path)=path else { return Ok(false); };
        if self.images.len() >= 24 && !self.images.contains_key(&path) { self.images.clear(); }
        let image=self.images.entry(path.clone()).or_insert_with(|| load_cover(self.creator,&path,512,2_000_000).ok());
        let Some(texture)=image else { return Ok(false); };
        let source=texture.query();
        let scale=(area.width() as f32/source.width as f32).min(area.height() as f32/source.height as f32);
        let w=(source.width as f32*scale).round().max(1.0) as u32;
        let h=(source.height as f32*scale).round().max(1.0) as u32;
        let target=Rect::new(area.x()+(area.width().saturating_sub(w)/2) as i32,area.y()+(area.height().saturating_sub(h)/2) as i32,w,h);
        c.copy(texture,None,target)?;
        Ok(true)
    }

    fn capture(&mut self,c:&mut Canvas<Window>,path:&std::path::Path,area:Rect)->Result<bool,String>{
        if self.captures.len()>=3 && !self.captures.contains_key(path){self.captures.clear();}
        let image=self.captures.entry(path.to_owned()).or_insert_with(||load_cover(self.creator,path,2048,12_000_000).ok());
        let Some(texture)=image else{return Ok(false);};
        let q=texture.query();
        let ratio=(area.width() as f32/q.width as f32).min(area.height() as f32/q.height as f32);
        let w=(q.width as f32*ratio).round().max(1.) as u32;
        let h=(q.height as f32*ratio).round().max(1.) as u32;
        c.copy(texture,None,Rect::new(area.x()+((area.width()-w)/2) as i32,area.y()+((area.height()-h)/2) as i32,w,h))?;
        Ok(true)
    }

    // The bitmap is cached per label; fading the background does not rerasterize text.
    fn ink(&mut self, canvas: &mut Canvas<Window>, value: &str, size: u16, bold: bool, at: Point, anchor: f32, color: Color) -> Result<(), String> {
        if self.words.len() >= 192 { self.words.clear(); }
        let key = (value.to_owned(), size, bold);
        let texture = match self.words.entry(key) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                let font = if bold { &self.bold } else { &self.regular };
                let font_px = f32::from(size);
                let metrics = font.horizontal_line_metrics(font_px).expect("DejaVu has horizontal metrics");
                let baseline = metrics.ascent.ceil() as i32 + 2;
                let h = (metrics.ascent - metrics.descent).ceil() as usize + 5;
                let mut pen = 2.0_f32;
                let mut previous = None;
                let mut glyphs = Vec::new();
                let mut w = 4_usize;
                for ch in value.chars() {
                    if let Some(prev) = previous { pen += font.horizontal_kern(prev, ch, font_px).unwrap_or(0.0); }
                    let face = if font.lookup_glyph_index(ch) != 0 { font } else { &self.fallback };
                    let (m, bitmap) = face.rasterize(ch, font_px);
                    let x = pen.round() as i32 + m.xmin;
                    let y = baseline - m.ymin - m.height as i32;
                    w = w.max((x.max(0) as usize) + m.width + 2);
                    glyphs.push((x, y, m.width, m.height, bitmap));
                    pen += m.advance_width;
                    previous = Some(ch);
                }
                w = w.max(pen.ceil() as usize + 2);
                let mut rgba = vec![255; w*h*4];
                for pixel in rgba.chunks_exact_mut(4) { pixel[3] = 0; }
                for (x, y, gw, gh, bitmap) in glyphs {
                    for row in 0..gh {
                        for col in 0..gw {
                            let px = x + col as i32;
                            let py = y + row as i32;
                            if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                                let i = (py as usize*w + px as usize)*4 + 3;
                                rgba[i] = rgba[i].max(bitmap[row*gw + col]);
                            }
                        }
                    }
                }
                let mut texture = self.creator.create_texture_static(PixelFormatEnum::RGBA32, w as u32, h as u32).map_err(|e| e.to_string())?;
                texture.update(None, &rgba, w*4).map_err(|e| e.to_string())?;
                texture.set_blend_mode(BlendMode::Blend);
                e.insert(texture)
            }
        };
        texture.set_color_mod(color.r, color.g, color.b);
        let dim = texture.query();
        canvas.copy(texture, None, Rect::new(at.x - (dim.width as f32 * anchor).round() as i32,
            at.y - (dim.height / 2) as i32, dim.width, dim.height))
    }
}

fn rounded(c: &mut Canvas<Window>, x: i32, y: i32, w: u32, h: u32, r: i32, color: Color) -> Result<(), String> {
    c.set_draw_color(color);
    c.fill_rect(Rect::new(x, y+r, w, h - 2*r as u32))?;
    for row in 0..r {
        let dy = (r - row) as f32 - 0.5;
        let dx = r - ((r*r) as f32 - dy*dy).sqrt().round() as i32;
        c.fill_rect(Rect::new(x+dx, y+row, w-2*dx as u32, 1))?;
        c.fill_rect(Rect::new(x+dx, y+h as i32-1-row, w-2*dx as u32, 1))?;
    }
    Ok(())
}

fn load_cover<'a>(creator: &'a TextureCreator<WindowContext>, path: &std::path::Path, max_side:u32, max_bytes:u64) -> Result<Texture<'a>,String> {
    let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
    if file.metadata().map_err(|e|e.to_string())?.len()>max_bytes {return Err("Capa muito grande".into());}
    let mut decoder=png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND|png::Transformations::STRIP_16);
    let mut reader=decoder.read_info().map_err(|e|e.to_string())?;
    let info=reader.info();
    if info.width==0 || info.height==0 || info.width>max_side || info.height>max_side || info.animation_control.is_some() {
        return Err("Dimensões ou formato da capa não suportados".into());
    }
    let mut bytes=vec![0;reader.output_buffer_size().ok_or("Capa sem tamanho válido")?];
    let output=reader.next_frame(&mut bytes).map_err(|e|e.to_string())?;
    let bytes=&bytes[..output.buffer_size()];
    let (rgba, format)=match output.color_type {
        png::ColorType::Rgba => (bytes.to_vec(),PixelFormatEnum::RGBA32),
        png::ColorType::Rgb => (bytes.to_vec(),PixelFormatEnum::RGB24),
        png::ColorType::Grayscale => (bytes.iter().flat_map(|&g|[g,g,g,255]).collect(),PixelFormatEnum::RGBA32),
        png::ColorType::GrayscaleAlpha => (bytes.chunks_exact(2).flat_map(|g|[g[0],g[0],g[0],g[1]]).collect(),PixelFormatEnum::RGBA32),
        _=>return Err("Formato de cor da capa não suportado".into()),
    };
    let mut texture=creator.create_texture_static(format,output.width,output.height).map_err(|e|e.to_string())?;
    texture.update(None,&rgba,rgba.len()/output.height as usize).map_err(|e|e.to_string())?;
    texture.set_blend_mode(BlendMode::Blend);
    Ok(texture)
}

fn draw(c: &mut Canvas<Window>, t: &mut Lettering, home: &Home, catalog: &Catalog, recent: Option<usize>, message: Option<&str>, now: Instant) -> Result<(), String> {
    let palette=theme::palette();
    let tone = home.tone_for(now,theme::active());
    let bottom=[palette.background.r,palette.background.g,palette.background.b];
    for y in (0..SIZE.1).step_by(4) {
        c.set_draw_color(rgb(blend(tone, bottom, y as f32 / SIZE.1 as f32)));
        c.fill_rect(Rect::new(0, y as i32, SIZE.0, 4))?;
    }
    macro_rules! ink { ($s:expr,$px:expr,$bold:expr,$x:expr,$y:expr,$anchor:expr,$color:expr) => {
        t.ink(c, $s, $px, $bold, Point::new($x,$y), $anchor, $color)?
    }; }
    t.brand(c,47,55)?;
    for (x, shoulder) in [(75,"L1"),(949,"R1")] {
        rounded(c, x-24, 103, 48, 31, 8, palette.selected)?;
        ink!(shoulder, 20, true, x, 118, 0.5, theme::palette().accent);
    }
    for (index, title) in ["Início", "Biblioteca", "Apps", "Sistema"].into_iter().enumerate() {
        let x = 193 + index as i32 * 212;
        ink!(title, 24, index == 0, x, 120, 0.5, if index == 0 { WHITE } else { OFF });
        if index == 0 { rounded(c, x-62, 147, 124, 5, 2, theme::palette().accent)?; }
    }
    let demos = catalog.home.iter().all(|&id|catalog.games[id].is_demo());
    ink!(if demos { "Jogos de demonstração" } else { "Em destaque" }, 23, false, 47, 201, 0.0, MUTED);
    for (i, id) in catalog.home.iter().copied().enumerate() {
        let item=&catalog.games[id];
        let cover=if demos {HOME_COVERS[i]} else {rgb(item.cover)};
        let x = 48 + i as i32 * 236;
        if i == home.selected {
            rounded(c, x-2, 237, 224, 283, 16, theme::palette().accent)?;
            rounded(c, x+3, 242, 214, 273, 12, cover)?;
        } else {
            rounded(c, x, 239, 220, 279, 14, cover)?;
        }
        if t.cover(c,catalog.artwork(item),Rect::new(x+14,254,192,198))? {
            ink!(&clip(&item.short,14), 24, true, x+110, 481, 0.5, WHITE);
        } else {
            let line_y = if item.lines[1].is_empty() { 378 } else { 359 };
            ink!(&clip(&item.lines[0],13), 25, true, x+110, line_y, 0.5, WHITE);
            if !item.lines[1].is_empty() { ink!(&clip(&item.lines[1],13), 25, true, x+110, 395, 0.5, WHITE); }
        }
    }
    let id = catalog.home[home.selected];
    let continuing = recent == Some(id);
    let card = &catalog.games[id];
    ink!(&clip(&card.title,30), 38, true, 46, 569, 0.0, WHITE);
    let secondary = message.unwrap_or(if home.notice { "Jogo ainda não configurado" } else if continuing { "Último jogo aberto" } else { &card.genre });
    ink!(secondary, 22, false, 47, 613, 0.0, MUTED);
    let (x,width,label)=if continuing {(713,263,"Continuar jogando")} else {(777,199,"Abrir")};
    rounded(c, x, 548, width, 65, 12, if continuing {PLAY_GREEN} else {palette.primary_fill})?;
    ink!(label, 23, true, x+width as i32/2, 580, 0.5, if continuing {PLAY_INK} else {palette.primary_text});
    c.set_draw_color(palette.line);
    c.draw_line(Point::new(48, 669), Point::new(976, 669))?;
    ink!("Start + Select  Menu   ·   ←  →  Navegar", 19, false, 47, 712, 0.0, MUTED);
    ink!("A  Selecionar", 19, false, 976, 712, 1.0, MUTED);
    Ok(())
}

fn key(keycode: Keycode) -> Event {
    Event::KeyDown { timestamp: 0, window_id: 0, keycode: Some(keycode), scancode: None, keymod: Mod::NOMOD, repeat: false }
}

fn clip(text:&str,max:usize)->String {
    if text.chars().count()<=max {return text.to_owned();}
    text.chars().take(max.saturating_sub(1)).chain(std::iter::once('…')).collect()
}

fn open_gamepads(pads: Option<&GameControllerSubsystem>) -> HashMap<u32,GameController> {
    let mut controllers=HashMap::new();
    if let Some(pads)=pads {
        for index in 0..pads.num_joysticks().unwrap_or(0) {
            if pads.is_game_controller(index) {
                if let Ok(device)=pads.open(index) {controllers.insert(device.instance_id(),device);}
            }
        }
    }
    controllers
}

fn update_gamepads(pads: Option<&GameControllerSubsystem>, controllers: &mut HashMap<u32,GameController>, event:&Event) {
    match *event {
        Event::ControllerDeviceAdded {which,..} => {
            if let Some(pads)=pads {
                if let Ok(device)=pads.open(which) {controllers.entry(device.instance_id()).or_insert(device);}
            }
        }
        Event::ControllerDeviceRemoved {which,..} => {controllers.remove(&which);}
        _ => {}
    }
}

fn run_session(
    command: Result<std::process::Command,String>,
    canvas: &mut Canvas<Window>
) -> Result<(), String> {
    canvas.window_mut().hide();
    let result=run_session_command(command);
    canvas.window_mut().show();
    canvas.window_mut().raise();
    result
}

fn run_session_command(command: Result<std::process::Command,String>)->Result<(),String> {
    let mut command=command?;
    command.status().map_err(|error| {
        eprintln!("Felivium: falha ao abrir sessão: {error}");
        if error.kind()==std::io::ErrorKind::NotFound {"Executável não encontrado no PC".into()}
        else {"Não consegui abrir o jogo".to_string()}
    }).and_then(|status| {
        if status.success() {Ok(())} else {
            eprintln!("Felivium: sessão finalizada: {status}");
            Err("O jogo terminou com erro".into())
        }
    })
}

fn portable_runtime()->bool {
    cfg!(all(target_os="linux",target_arch="aarch64"))
        && std::env::var("FELIVIUM_RUNTIME").as_deref()==Ok("r36h")
}
fn media_dir(name:&str)->Option<PathBuf>{
    if portable_runtime(){return Some(PathBuf::from("/roms/felivium").join(name));}
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p|p.is_absolute())
        .or_else(||std::env::var_os("HOME").map(PathBuf::from).filter(|p|p.is_absolute()).map(|p|p.join(".local/share")))
        .map(|p|p.join("felivium").join(name))
}

fn apply_music_request(sdl:&sdl2::Sdl,ui:&mut screens::Ui,music:&mut media_music::MediaMusic,
                        nav:&mut Option<navigation_sound::NavigationSound>,attempted:&mut bool)->bool {
    let Some(path)=ui.take_music_request() else{return false;};
    drop(nav.take());
    *attempted=false;
    if music.path()==Some(path.as_path()){
        music.toggle_pause();
        ui.music_status=Some(if music.is_paused(){"Em pausa"}else{"Reproduzindo"}.into());
    } else {
        match sdl.audio().and_then(|audio|music.play(&audio,&path)){
            Ok(())=>ui.music_status=Some("Reproduzindo".into()),
            Err(err)=>{
                music.stop();
                eprintln!("Felivium música: {err}");
                ui.music_status=Some("Não consegui tocar esta faixa.".into());
            },
        }
    }
    ui.music_track=music.path().map(std::path::Path::to_owned);
    ui.music_paused=music.is_paused();
    ui.music_time=music.progress_ms();
    true
}

fn main() -> Result<(), String> {
    let mut session_failed = false;
    while run_launcher(&mut session_failed)? {}
    if boot_recovery::should_exit_into_recovery(){std::process::exit(64);}
    Ok(())
}

fn run_launcher(session_failed: &mut bool) -> Result<bool, String> {
    let mut args = std::env::args().skip(1);
    let mut mode = args.next();
    if mode.as_deref()==Some("--verify-recovery-entry"){
        println!("FELIVIUM-RECOVERY-PROTO-1");
        return Ok(false);
    }
    let selected_catalog=if mode.as_deref()==Some("--catalog") {
        let catalog=PathBuf::from(args.next().ok_or("Informe o caminho do catálogo JSON")?);
        mode=args.next();
        Some(catalog)
    } else {None};
    if mode.as_deref()==Some("--verify-update-entry") {
        println!("FELIVIUM-UPDATER-1");
        return Ok(false);
    }
    if mode.as_deref()==Some("--inspect-shell") {
        let mut sample = shell_core::Telemetry::default();
        sample.start(Instant::now());
        std::thread::sleep(Duration::from_secs(1));
        sample.refresh(Instant::now());
        let [cpu, ram, temp] = sample.labels();
        println!("CPU: {cpu} | RAM em uso: {ram} | Temperatura CPU: {temp}");
        let mut light=shell_brightness::Brightness::system();
        light.refresh();
        println!("Brilho: {} ({})",light.label(),light.description());
        let battery=shell_battery::Monitor::system(Instant::now());
        println!("Bateria: {}",battery.reading.summary());
        return Ok(false);
    }
    if mode.as_deref()==Some("--demo-game") {
        let title=args.next().ok_or("Faltou o nome da sessão de teste")?;
        let auto=args.next().as_deref()==Some("--autoclose");
        return theme::scope(theme::Theme::from_env(),||demo::play(&title,auto)).map(|()|false);
    }
    if mode.as_deref()==Some("--smoke-music-decode") {
        let path=PathBuf::from(args.next().ok_or("Indique a faixa de teste")?);
        return media_music::smoke_decode(&path).map(|()|false);
    }
    if mode.as_deref()==Some("--smoke-music") {
        let path=PathBuf::from(args.next().ok_or("Indique a faixa de teste")?);
        let sdl=sdl2::init()?;
        let audio=sdl.audio()?;
        let mut music=media_music::MediaMusic::default();
        music.play(&audio,&path)?;
        if !music.is_playing(){return Err("A faixa não iniciou".into());}
        let until=Instant::now()+Duration::from_secs(10);
        while music.path().is_some(){
            if Instant::now()>until {return Err("A faixa de teste não terminou".into());}
            std::thread::sleep(Duration::from_millis(8));music.update()?;
        }
        println!("Felivium: arquivo de teste tocou e finalizou.");
        return Ok(false);
    }
    if mode.as_deref()==Some("--smoke-sound") {
        let sdl=sdl2::init()?;
        let mut sound=navigation_sound::NavigationSound::open(&sdl)?;
        let mut ui=screens::Ui::new();
        for (button,wanted) in [(Button::DPadRight,navigation_sound::Cue::Move),
            (Button::A,navigation_sound::Cue::Confirm),(Button::B,navigation_sound::Cue::Back)] {
            assert!(ui.handle(Event::ControllerButtonDown{timestamp:0,which:1,button}));
            assert_eq!(ui.take_navigation_sound(),Some(wanted));
            sound.play(wanted);
            std::thread::sleep(Duration::from_millis(230));
            sound.pause_if_idle(Instant::now());
        }
        return Ok(false);
    }
    if mode.as_deref()==Some("--preview-pause") {
        let path=PathBuf::from(args.next().ok_or("Indique o caminho do BMP")?);
        return demo::preview(path).map(|()|false);
    }
    let smoke = mode.as_deref() == Some("--smoke-test");
    let preview = if mode.as_deref().is_some_and(|m| m.starts_with("--preview")) {
        Some(PathBuf::from(args.next().ok_or("Indique o caminho do BMP")?))
    } else { None };
    // The launcher sees only SDL controller events in the background; it
    // does not register global keyboard hooks or grab the user's device.
    sdl2::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS","1");
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let mut window = video.window("Felivium OS", SIZE.0, SIZE.1).position_centered().build().map_err(|e| e.to_string())?;
    let mut icon=BRAND_RGBA.to_vec();
    window.set_icon(Surface::from_data(&mut icon,BRAND_WIDTH,BRAND_HEIGHT,BRAND_WIDTH*4,PixelFormatEnum::RGBA32)?);
    let builder = window.into_canvas();
    let mut canvas = if smoke || preview.is_some() { builder.software().build() } else { builder.build() }.map_err(|e| e.to_string())?;
    let creator = canvas.texture_creator();
    let mut lettering = Lettering::new(&creator)?;
    let mut ui = if smoke {screens::Ui::new()} else {screens::Ui::with_catalog(Catalog::load(selected_catalog.as_deref())?)};
    if !smoke && preview.is_none() {
        if portable_runtime() {
            for name in ["capturas","musicas"] {if let Some(dir)=media_dir(name){let _=std::fs::create_dir_all(dir);}}
        }
        ui.enable_shell_services();
    }
    ui.preview(mode.as_deref().unwrap_or(""));
    ui.show_portable_session_failure(std::mem::take(session_failed));
    let mut events = sdl.event_pump()?;
    let frame_time = Instant::now() + if preview.is_some() { TRANSITION } else { Duration::ZERO };
    screens::render(&mut canvas, &mut lettering, &ui, frame_time)?;
    if !smoke && preview.is_none(){boot_recovery::first_frame();}
    if let Some(path) = preview {
        let mut rgba = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
        let frame = Surface::from_data(&mut rgba, SIZE.0, SIZE.1, SIZE.0*4, PixelFormatEnum::RGBA32)?;
        return frame.save_bmp(path).map(|()|false);
    }
    if smoke {
        let mut home = Home::new();
        catalog::test();
        catalog::ports_smoke(&mut canvas)?;
        shell_core::test();
        screens::flow_test();
        let (mut session_test, id)=screens::launch_test();
        let mut command=session_test.catalog.command(id)?;
        command.arg("--autoclose");
        let outcome=run_session(Ok(command),&mut canvas);
        assert!(outcome.is_ok(), "{outcome:?}");
        session_test.finish_session(id,outcome);
        screens::recent_test(&mut canvas, &mut lettering)?;
        session_test.verify_return(id);
        screens::render(&mut canvas,&mut lettering,&session_test,Instant::now())?;
        screens::stick_test();
        screens::system_test();
        screens::power_test();
        for preview in ["--preview-library", "--preview-details", "--preview-apps", "--preview-galeria", "--preview-musica", "--preview-conquistas", "--preview-conquistas-zelda", "--preview-menu", "--preview-power", "--preview-power-confirm", "--preview-recovery", "--preview-quick", "--preview-wifi", "--preview-settings", "--preview-store", "--preview-atualizacoes", "--preview-manutencao"] {
            let mut sample = screens::Ui::new();
            sample.preview(preview);
            screens::render(&mut canvas, &mut lettering, &sample, Instant::now() + TRANSITION)?;
        }
        assert_eq!(canvas.window().size(), SIZE);
        let sender = sdl.event()?;
        for (input, expected, alive, notice) in [
            (Keycode::Right, 1, true, false), (Keycode::Return, 1, true, true),
            (Keycode::Left, 0, true, false), (Keycode::Left, 3, true, false),
            (Keycode::Right, 0, true, false), (Keycode::Escape, 0, false, false)
        ] {
            sender.push_event(key(input))?;
            loop {
                let event = events.wait_event_timeout(1000).ok_or("Evento de teclado não chegou")?;
                if matches!(event, Event::KeyDown { .. }) {
                    assert_eq!(home.handle(event, HOME_TONES.len()), alive);
                    break;
                }
            }
            assert_eq!(home.selected, expected);
            assert_eq!(home.notice, notice);
            let finish = Instant::now() + TRANSITION;
            assert_eq!(home.tone(finish), HOME_TONES[expected]);
            draw(&mut canvas, &mut lettering, &home, &ui.catalog, None, None, finish)?;
        }
        println!("SDL2 1024x768: catálogo, controles e abertura/retorno da sessão real verificados");
        return Ok(false);
    }
    // SDL needs a GameController handle for each mapped controller to emit button events.
    let gamepads = sdl.game_controller().ok();
    let mut controllers=open_gamepads(gamepads.as_ref());
    video.text_input().start();
    let mut nav_sound:Option<navigation_sound::NavigationSound>=None;
    let mut audio_attempted=false;
    let mut music=media_music::MediaMusic::default();
    let mut animating = false;
    let mut last_draw=Instant::now();
    let mut music_draw=Instant::now();
    loop {
        let current=Instant::now();
        let deadline=ui.shell_wait(current).into_iter()
            .chain(nav_sound.as_ref().and_then(|s|s.wait_ms(current)))
            .chain(music.is_playing().then_some(18)).min();
        let event = if animating { events.wait_event_timeout(16) }
            else if let Some(ms) = deadline { events.wait_event_timeout(ms) }
            else { Some(events.wait_event()) };
        let mut redraw = animating;
        if let Some(event) = event {
            update_gamepads(gamepads.as_ref(),&mut controllers,&event);
            redraw |= !matches!(event, Event::MouseMotion { .. });
            if !ui.handle(event) { break; }
            if ui.page!=screens::Page::Music {
                if music.path().is_some(){music.stop();audio_attempted=false;}
                if ui.music_track.is_some() || ui.music_status.is_some(){ui.end_music_view();}
            }
            redraw |= apply_music_request(&sdl,&mut ui,&mut music,&mut nav_sound,&mut audio_attempted);
            if !ui.navigation_sounds_enabled() {
                drop(nav_sound.take());
                audio_attempted=false;
            }
            if let Some(cue)=ui.take_navigation_sound().filter(|_|music.path().is_none()) {
                if !audio_attempted {
                    nav_sound=navigation_sound::NavigationSound::open(&sdl).ok();
                    audio_attempted=true;
                }
                if let Some(sound)=&mut nav_sound {sound.play(cue);}
            }
            if ui.take_restart() { return Ok(true); }
        }
        if let Some(rollback)=ui.take_update() {
            let helper="/opt/felivium/atualizar.sh";
            let outcome=std::process::Command::new("/usr/bin/sudo")
                .args(["-n","--",helper,if rollback{"restaurar"}else{"instalar"}]).output();
            let message=match outcome {
                Ok(result) if result.status.success()=>{
                    use std::os::unix::process::CommandExt;
                    music.stop();
                    drop(lettering); drop(creator); drop(canvas); drop(events);
                    drop(controllers); drop(gamepads); drop(nav_sound); drop(video); drop(sdl);
                    let err=std::process::Command::new("/opt/felivium/felivium-launcher")
                        .args(std::env::args_os().skip(1)).env_remove("FELIVIUM_READY_FD").exec();
                    eprintln!("Felivium: não abriu o launcher atualizado: {err}");
                    return Ok(true);
                },
                Ok(result)=>match result.status.code() {
                    Some(20)=>"Nenhum pacote local completo foi encontrado.",
                    Some(21) if !rollback && update_status::package_already_installed()=>
                        "Atualização já instalada. Nada foi alterado.",
                    Some(21)=>"Pacote recusado. Nada foi alterado.",
                    Some(22)=>"Não há uma versão anterior disponível.",
                    _=>"Atualização não executada. A versão atual foi mantida.",
                },
                Err(_)=>"Atualizador indisponível neste console.",
            };
            ui.show_update_status(message.into()); redraw=true;
        }
        if let Some(id)=ui.take_launch() {
            music.stop();
            if portable_runtime() {
                // KMS video stays owned until the SDL renderer/window are destroyed;
                // hiding the window is not enough on all Rockchip drivers.
                drop(lettering);
                drop(creator);
                drop(canvas);
                drop(events);
                drop(controllers);
                drop(gamepads);
                drop(nav_sound);
                drop(video);
                drop(sdl);
                let outcome=theme::scope(ui.theme(),||pause::run_detached_portable(&ui.catalog,id,ui.game_fps()));
                if let Err(e)=&outcome {
                    eprintln!("Felivium: {e}");
                    *session_failed = true;
                }
                ui.finish_session(id,outcome);
                return Ok(true);
            }
            // Release the UI's sound device while the emulator owns gameplay audio.
            drop(nav_sound.take());
            audio_attempted=false;
            let outcome=theme::scope(ui.theme(),||pause::run(&ui.catalog,id,ui.game_fps(),&mut canvas,&mut lettering,&mut events,gamepads.as_ref(),&mut controllers));
            ui.finish_session(id,outcome);
            // Do not replay buttons from the game when the launcher comes back.
            for event in events.poll_iter() {
                update_gamepads(gamepads.as_ref(),&mut controllers,&event);
            }
            ui.reset_sticks();
            redraw=true;
        }
        let now = Instant::now();
        if let Some(sound)=&mut nav_sound {sound.pause_if_idle(now);}
        let was_playing=music.path().is_some();
        match music.update(){
            Err(err)=>{
                eprintln!("Felivium música: {err}");
                ui.end_music_view();
                ui.music_status=Some("A faixa não pôde continuar.".into());redraw=true;
            }
            Ok(()) if was_playing && music.path().is_none()=>{
                ui.music_ended();
                ui.music_time=(0,None);
                apply_music_request(&sdl,&mut ui,&mut music,&mut nav_sound,&mut audio_attempted);
                redraw=true;
            }
            _=>{}
        }
        if music.is_playing() && music_draw.elapsed()>=Duration::from_millis(250){
            music_draw=now;
            ui.music_time=music.progress_ms();
            redraw=true;
        }
        redraw |= ui.refresh_shell(now);
        if redraw {
            let gap=Duration::from_nanos(16_666_667);
            if let Some(wait)=gap.checked_sub(last_draw.elapsed()) {std::thread::sleep(wait);}
            last_draw=Instant::now();
            screens::render(&mut canvas, &mut lettering, &ui, last_draw)?;
        }
        animating = ui.animating(Instant::now());
    }
    Ok(false)
}
