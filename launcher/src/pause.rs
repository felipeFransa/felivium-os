use super::*;
use std::{fs,io::{BufRead,BufReader,Write},os::unix::fs::DirBuilderExt,path::Path,
    process::{Child,ChildStdin,Command,Stdio},sync::mpsc,time::{SystemTime,UNIX_EPOCH}};
use sdl2::controller::Axis;

const CFG:&str=r#"
stdin_cmd_enable = "true"
network_cmd_enable = "false"
config_save_on_exit = "false"
pause_nonactive = "false"
input_pause_toggle = "p"
input_menu_toggle_gamepad_combo = "0"
input_quit_gamepad_combo = "0"
quit_press_twice = "false"
state_slot = "0"
savestate_auto_index = "false"
savestate_auto_save = "false"
savestate_auto_load = "false"
sort_savestates_enable = "false"
sort_savestates_by_content_enable = "false"
block_sram_overwrite = "true"
video_fullscreen = "false"
video_context_driver = "x"
"#;
const STATUS_PERIOD:Duration=Duration::from_millis(225);
const ACTION_WAIT:Duration=Duration::from_secs(4);
const OPTIONS:[(&str,&str);4]=[("▶","Retomar"),("▤","Salvar estado"),("↶","Carregar estado"),("↪","Sair do jogo")];

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum GameState {Playing,Paused}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum Response {Status(GameState),Load(bool)}

fn parse_response(s:&str)->Option<Response> {
    let words=s.split_whitespace().take(4).collect::<Vec<_>>();
    match words.as_slice() {
        ["GET_STATUS","PAUSED",..]=>Some(Response::Status(GameState::Paused)),
        ["GET_STATUS","PLAYING",..]=>Some(Response::Status(GameState::Playing)),
        ["LOAD_STATE_SLOT","0","OK",..]=>Some(Response::Load(true)),
        ["LOAD_STATE_SLOT","0","FAIL",..] | ["LOAD_STATE_SLOT","0","ERROR",..]=>Some(Response::Load(false)),
        _=>None,
    }
}

fn desktop_state_directory(id:&str)->std::io::Result<PathBuf> {
    let data=std::env::var_os("XDG_DATA_HOME").filter(|p|Path::new(p).is_absolute()).map(PathBuf::from)
        .or_else(||std::env::var_os("HOME").filter(|p|Path::new(p).is_absolute()).map(|p|PathBuf::from(p).join(".local/share")))
        .ok_or_else(||std::io::Error::other("pasta de dados indisponível"))?;
    let encoded=id.as_bytes().iter().map(|x|format!("{x:02x}")).collect::<String>();
    let mut dir=data.join("felivium").join("estados-v1");
    for segment in encoded.as_bytes().chunks(90) {
        dir.push(std::str::from_utf8(segment).expect("ID hexadecimal"));
    }
    Ok(dir)
}

struct Files {temp:PathBuf,config:PathBuf,state:PathBuf}
impl Files {
    fn create(id:&str,rom_stem:&str,fps:bool)->std::io::Result<Self> {
        let dir=desktop_state_directory(id)?;
        fs::create_dir_all(&dir)?;
        let safe_dir=dir.to_str().filter(|s|!s.chars().any(|c|c.is_control()||matches!(c,'"'|'\\')))
            .ok_or_else(||std::io::Error::other("pasta de estados incompatível"))?;
        let config=format!("{CFG}{}savestate_directory = \"{safe_dir}\"\n",fps_config(fps));
        let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let temp=std::env::temp_dir().join(format!("felivium-pausa-{}-{stamp}",std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&temp)?;
        let files=Self{config:temp.join("pausa.cfg"),temp,state:dir.join(format!("{rom_stem}.state"))};
        fs::write(&files.config,config)?;
        Ok(files)
    }
}
impl Drop for Files {
    fn drop(&mut self) {let _=fs::remove_file(&self.config);let _=fs::remove_dir(&self.temp);}
}

struct Link {
    child:Child, input:ChildStdin, receive:mpsc::Receiver<Response>,
}
impl Link {
    fn start(mut cmd:Command)->std::io::Result<Self> {
        let mut child=cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let input=child.stdin.take().expect("pipe de entrada");
        let output=child.stdout.take().expect("pipe de resposta");
        let (tx,receive)=mpsc::sync_channel(20);
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                // RetroArch 1.22.2 can send the old load acknowledgement
                // without a newline, directly before the next status reply.
                if let Some((head,tail))=line.split_once("GET_STATUS ") {
                    if head.trim()=="LOAD_STATE_SLOT 0" {let _=tx.try_send(Response::Load(true));}
                    if let Some(parsed)=parse_response(&format!("GET_STATUS {tail}")) {let _=tx.try_send(parsed);}
                } else if line.trim()=="LOAD_STATE_SLOT 0" {
                    let _=tx.try_send(Response::Load(true));
                } else if let Some(parsed)=parse_response(&line) {let _=tx.try_send(parsed);}
            }
        });
        Ok(Self{child,input,receive})
    }
    fn send(&mut self,msg:&'static str)->std::io::Result<()> {
        self.input.write_all(msg.as_bytes())?;
        self.input.flush()
    }
}
fn stamp(path:&Path)->Option<(SystemTime,u64)> {
    let file=fs::symlink_metadata(path).ok()?;
    if file.is_file() && file.len()>0 {Some((file.modified().ok()?,file.len()))}else{None}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum Confirm {Exit,Replace}

#[derive(Default)]
struct PauseMenu {
    selected:usize, confirm:Option<(Confirm,bool)>, notice:Option<&'static str>,
    pads:HashMap<u32,screens::Stick>,
}
#[derive(PartialEq,Eq,Debug)]
enum Intent {None,Resume,Save,Load,Exit,Native}
impl PauseMenu {
    fn input(&mut self,event:&Event)->Option<Keycode> {
        match *event {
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
            // Accept only on button release so Retomar doesn't send a held A/B into the game.
            Event::ControllerButtonUp {button:Button::A,..}=>Some(Keycode::Return),
            Event::ControllerButtonUp {button:Button::B,..}=>Some(Keycode::Escape),
            Event::ControllerButtonDown {button,..}=>match button {
                Button::DPadUp=>Some(Keycode::Up),Button::DPadDown=>Some(Keycode::Down),
                Button::DPadLeft=>Some(Keycode::Left),Button::DPadRight=>Some(Keycode::Right),_=>None,
            },
            _=>None,
        }
    }
    fn key(&mut self,k:Keycode,saved:bool)->Intent {
        if let Some((action,yes))=self.confirm {
            match k {
                Keycode::Left=>self.confirm=Some((action,false)),
                Keycode::Right=>self.confirm=Some((action,true)),
                Keycode::Escape=>self.confirm=None,
                Keycode::Return|Keycode::KpEnter=>{
                    self.confirm=None;
                    if yes {return if action==Confirm::Exit {Intent::Exit} else {Intent::Save};}
                }
                _=>{},
            }
            return Intent::None;
        }
        match k {
            Keycode::F1=>return Intent::Native,
            Keycode::Escape|Keycode::P=>return Intent::Resume,
            Keycode::Up=>self.selected=self.selected.saturating_sub(1),
            Keycode::Down=>self.selected=(self.selected+1).min(OPTIONS.len()-1),
            Keycode::Return|Keycode::KpEnter=>match self.selected {
                0=>return Intent::Resume,
                1 if saved=>self.confirm=Some((Confirm::Replace,false)),
                1=>return Intent::Save,
                2 if saved=>return Intent::Load,
                2=>self.notice=Some("Ainda não há um estado do Felivium."),
                3=>self.confirm=Some((Confirm::Exit,false)),
                _=>{},
            },
            _=>{},
        }
        Intent::None
    }
    fn draw(&self,c:&mut Canvas<Window>,t:&mut Lettering,title:&str,saved:bool,waiting:bool)->Result<(),String> {
        c.set_draw_color(theme::palette().background);
        c.clear();
        rounded(c,0,0,434,768,12,theme::palette().panel)?;
        t.brand(c,42,58)?;
        t.ink(c,"Jogo pausado",35,true,Point::new(42,130),0.0,WHITE)?;
        t.ink(c,&clip(title,23),23,false,Point::new(42,174),0.0,MUTED)?;
        for (i,(icon,label)) in OPTIONS.iter().enumerate() {
            let y=222+i as i32*70;
            if self.selected==i {rounded(c,23,y,384,60,10,theme::palette().selected)?;}
            t.ink(c,icon,24,true,Point::new(49,y+30),0.0,theme::palette().accent)?;
            let color=if i==2 && !saved {MUTED}else{WHITE};
            t.ink(c,label,26,self.selected==i,Point::new(93,y+30),0.0,color)?;
        }
        if let Some((action,yes))=self.confirm {
            rounded(c,23,527,384,132,10,theme::palette().background)?;
            let question=if action==Confirm::Exit {"Sair do jogo?"}else{"Substituir o estado salvo?"};
            t.ink(c,question,22,true,Point::new(43,555),0.0,WHITE)?;
            for (i,label) in ["Cancelar","Confirmar"].iter().enumerate() {
                let x=42+i as i32*180;
                if (i==1)==yes {rounded(c,x,588,160,46,8,theme::palette().selected)?;}
                t.ink(c,label,21,(i==1)==yes,Point::new(x+80,611),0.5,WHITE)?;
            }
        } else if let Some(notice)=if waiting {Some("Aguarde o RetroArch…")}else{self.notice} {
            t.ink(c,notice,17,false,Point::new(42,553),0.0,theme::palette().accent)?;
        }
        t.ink(c,"A  Selecionar   ·   B  Voltar",20,false,Point::new(42,715),0.0,MUTED)?;
        c.present();
        Ok(())
    }
}

#[derive(Clone,Copy)]
enum Wait {Toggle(GameState),Save(Option<(SystemTime,u64)>),Load,Exit}
struct Pending {action:Wait,until:Instant}
impl Pending {
    fn new(action:Wait)->Self {Self{action,until:Instant::now()+ACTION_WAIT}}
}

pub(super) fn run(
    catalog:&Catalog,id:usize,fps:bool,canvas:&mut Canvas<Window>,t:&mut Lettering,events:&mut sdl2::EventPump,
    pads:Option<&GameControllerSubsystem>, devices:&mut HashMap<u32,GameController>,
) -> Result<(),String> {
    if cfg!(all(target_os="linux",target_arch="x86_64")) {
        if let Some(label)=catalog.desktop_native_pause_label(id) {
            let (command,_profile)=desktop_native_command(catalog,id,label,fps)?;
            return run_session(Ok(command),canvas);
        }
    }
    // A second window cannot safely take scanout from the emulator on DRM/KMS.
    let driver=canvas.window().subsystem().current_video_driver();
    if driver!="x11" {
        return run_with_fps(catalog,id,fps,|cmd|run_session(cmd,canvas));
    }
    let Some(stem)=catalog.desktop_pause_stem(id) else {return run_with_fps(catalog,id,fps,|cmd|run_session(cmd,canvas));};
    let game=&catalog.games[id];
    let Ok(files)=Files::create(game.session_id(),&stem,fps) else {return run_with_fps(catalog,id,fps,|cmd|run_session(cmd,canvas));};
    let config=files.config.to_str().filter(|p|!p.contains('|')).ok_or("Pasta temporária incompatível")?;
    let cmd=catalog.command_with_session_config(id,config,true)?;
    canvas.window_mut().hide();
    let status=match Link::start(cmd) {
        Ok(mut link)=>drive(&mut link,&files,canvas,t,events,pads,devices,&game.title),
        Err(e)=>Err(format!("Não consegui abrir o RetroArch: {e}")),
    };
    canvas.window_mut().show();
    canvas.window_mut().raise();
    status
}

fn desktop_native_command(catalog:&Catalog,id:usize,label:&str,fps:bool)->Result<(Command,Files),String> {
    let main=std::env::current_exe().map_err(|e|e.to_string())?;
    let (root,frontend)=main.ancestors().take(8).find_map(|parent| {
        let file=parent.join("retroarch-felivium/codigo/retroarch");
        file.is_file().then_some((parent,file))
    }).ok_or("RetroArch do Felivium para Ubuntu não encontrado")?;
    let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let temp=std::env::temp_dir().join(format!("felivium-desktop-native-{}-{stamp}",std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&temp).map_err(|e|e.to_string())?;
    let files=Files{config:temp.join("retroarch.cfg"),temp,state:PathBuf::new()};
    let mut cfg=visual_config(fps);
    if label=="GBA" {
        // Keep the existing Felivium GBA state slot from the previous desktop panel.
        let dir=desktop_state_directory(catalog.games[id].session_id()).map_err(|e|e.to_string())?;
        fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
        let safe=dir.to_str().filter(|v|!v.chars().any(|c|c.is_control()||matches!(c,'"'|'\\')))
            .ok_or("Caminho dos estados incompatível")?;
        cfg.push_str(&format!("savestate_directory = \"{safe}\"\nstate_slot = \"0\"\nsort_savestates_enable = \"false\"\n"));
    }
    cfg.push_str("input_menu_toggle = \"f1\"\nquit_press_twice = \"false\"\n");
    let assets=Path::new("/usr/share/libretro/assets");
    if assets.join("ozone/regular.ttf").is_file(){cfg.push_str("assets_directory = \"/usr/share/libretro/assets\"\n");}
    if matches!(label,"Atari 5200"|"ColecoVision"|"Dreamcast"|"Neo Geo"|"PS1"|"MSX"|"PSP") {
        let bios=root.join("testes-ubuntu/bios-desktop");
        if bios.is_dir() {
            let safe=bios.to_str().filter(|v|!v.chars().any(|c|c.is_control()||matches!(c,'"'|'\\')))
                .ok_or("Caminho da BIOS incompatível")?;
            cfg.push_str(&format!("system_directory = \"{safe}\"\n"));
        }
    }
    fs::write(&files.config,cfg).map_err(|e|e.to_string())?;
    let profile=files.config.to_str().filter(|p|!p.contains('|')).ok_or("Pasta temporária incompatível")?;
    let standard=catalog.command_with_session_config(id,profile,false)?;
    let mut command=Command::new(frontend);
    command.args(standard.get_args());
    if let Some(cwd)=standard.get_current_dir(){command.current_dir(cwd);}
    for (k,v) in standard.get_envs(){if let Some(v)=v{command.env(k,v);}else{command.env_remove(k);}}
    command.env("FELIVIUM_QUICK_MENU","1").env("FELIVIUM_UI_FOCO","1")
        .env("FELIVIUM_UI_PLATAFORMA",label).env("FELIVIUM_PALETTE",theme::active().id());
    if let Err(e)=configure_capture_dir(&mut command,super::media_dir("capturas").as_deref()){
        eprintln!("Felivium capturas: {e}");
    }
    Ok((command,files))
}

pub(super) fn run_detached_portable(catalog:&Catalog,id:usize,fps:bool)->Result<(),String> {
    // Pilot: change only mGBA on the console. Leave the known-good emulator
    // and the system-wide recovery marker in place for all other launches.
    let enabled=Path::new("/roms/felivium/pausa-propria-ativa").is_file();
    let frontend=Path::new("/opt/felivium/retroarch-pausa-rk3326");
    if enabled && frontend.is_file()
        && matches!(catalog.portable_pause_target(id),Some(("GBA",_,_))) {
        let start=Instant::now();
        let result=run_checked_rk3326_pause(catalog,id,fps,frontend,"GBA",false,false);
        if result.is_ok() || start.elapsed()>=Duration::from_secs(6) {
            return result;
        }
        eprintln!("Felivium: pausa GBA indisponível; usando RetroArch padrão: {}",result.unwrap_err());
        return run_with_fps(catalog,id,fps,run_session_command);
    }
    // Explicit trial switch: enables only the separately qualified ARM64
    // routes. Recovery marker still controls the pre-existing paths below.
    if Path::new("/roms/felivium/pausa-propria-expansao").is_file() && frontend.is_file() {
        if let Some(label)=catalog.tested_arm64_pause_label(id){
            let start=Instant::now();
            let result=run_checked_rk3326_pause(catalog,id,fps,frontend,label,false,false);
            if result.is_ok() || start.elapsed()>=Duration::from_secs(6) {
                return result;
            }
            eprintln!("Felivium: pausa {label} indisponível; usando RetroArch padrão: {}",result.unwrap_err());
            return run_with_fps(catalog,id,fps,run_session_command);
        }
    }
    if Path::new("/roms/felivium/pausa-propria-expansao").is_file()
        && !Path::new("/roms/felivium/pausa-compatibilidade-padrao").exists()
        && let Some((label,armhf,stock_video))=catalog.remaining_pause_target(id)
    {
        let start=Instant::now();
        let result=run_checked_rk3326_pause(catalog,id,fps,frontend,label,armhf,stock_video);
        let status=if result.is_ok() {"emulador Felivium encerrou normalmente"}
            else if start.elapsed()<Duration::from_secs(6) {"fallback padrão"}
            else {"sessão encerrada com erro"};
        // Useful verification across card moves, without recording ROM names,
        // username, save contents or console settings.
        if let Ok(mut log)=fs::OpenOptions::new().append(true).create(true)
            .open("/roms/felivium/pausa-compatibilidade.txt") {
            if log.metadata().is_ok_and(|m|m.len()<64*1024){
                let _=writeln!(log,"{label}: {status}");
            }
        }
        if result.is_ok() || start.elapsed()>=Duration::from_secs(6) { return result; }
        return run_with_fps(catalog,id,fps,run_session_command);
    }
    if !Path::new("/boot/FELIVIUM-STOCK-RA").exists(){
        if let Some((_,exe,stock))=catalog.portable_pause_target(id){
            if Path::new(exe).is_file(){
                return if stock.is_none(){run_portable_native(catalog,id,fps)}
                else {run_portable_visual(catalog,id,fps)};
            }
        }
    }
    run_with_fps(catalog,id,fps,run_session_command)
}

fn run_checked_rk3326_pause(
    catalog:&Catalog,id:usize,fps:bool,frontend:&Path,label:&str,armhf:bool,stock_video:bool
)->Result<(),String> {
    let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let temp=std::env::temp_dir().join(format!("felivium-rk3326-pausa-{}-{stamp}",std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&temp).map_err(|e|e.to_string())?;
    let files=Files{config:temp.join("retroarch.cfg"),temp,state:PathBuf::new()};
    let graphics=if stock_video {""} else {"video_driver = \"gl\"\nvideo_context_driver = \"kms\"\n"};
    let overlay=visual_config(fps)+graphics+concat!(
        "input_exit_emulator_btn = \"nul\"\n",
        "input_menu_toggle_btn = \"13\"\n",
        "quit_on_close_content = \"2\"\n",
    );
    fs::write(&files.config,overlay).map_err(|e|e.to_string())?;
    let config=files.config.to_str().filter(|p|!p.contains('|')).ok_or("Pasta temporária incompatível")?;
    // Reuse every argument from the working route, including the original
    // configuration. Do not override SRAM, states, paths or auto-resume.
    let regular=catalog.command_with_session_config(id,config,false)?;
    let verified_arm=if armhf {Some(stage_armhf_frontend(&files.temp)?)} else {None};
    let mut candidate=Command::new(verified_arm.as_deref().unwrap_or(frontend));
    candidate.args(regular.get_args());
    if let Some(cwd)=regular.get_current_dir(){ candidate.current_dir(cwd); }
    for (k,v) in regular.get_envs(){
        if let Some(v)=v { candidate.env(k,v); } else { candidate.env_remove(k); }
    }
    candidate.env("FELIVIUM_QUICK_MENU","1").env("FELIVIUM_UI_FOCO","1")
        .env("FELIVIUM_UI_PLATAFORMA",label).env("FELIVIUM_PALETTE",theme::active().id())
        .env("SDL_VIDEO_EGL_DRIVER","libEGL.so");
    if let Err(error)=configure_capture_dir(&mut candidate,super::media_dir("capturas").as_deref()){
        eprintln!("Felivium capturas: {error}");
    }
    if label=="GBA" {
        if let Some(dir)=super::media_dir("conquistas"){
            if fs::create_dir_all(&dir).is_ok(){ candidate.env("FELIVIUM_TROFEUS_DIR",dir); }
        }
    }
    run_session_command(Ok(candidate))
}

fn stage_armhf_frontend(tmp:&Path)->Result<PathBuf,String>{
    // Pin both binaries to the signed launcher. Leave the one used by the
    // previous launcher intact so rollback does not disturb PS1 or N64.
    const CANDIDATE:&str="3901e10290d2fcff450ddd0ffb1d70bde733caa5bfa36ca94e2e118119222e9b";
    const PREVIOUS:&str="1213c6e49359b9a13f1c086bb5bcbd725ec0b32943c3486765c86a9989a198bf";
    let source=Path::new("/roms/felivium/atualizacao");
    match stage_verified_frontend(tmp,&source.join("retroarch32-010.elf"),"retroarch32-010",CANDIDATE) {
        Ok(exe)=>Ok(exe),
        Err(e)=>{
            eprintln!("Felivium: mantendo o emulador ARMHF anterior: {e}");
            stage_verified_frontend(tmp,&source.join("retroarch32.elf"),"retroarch32",PREVIOUS)
        }
    }
}

fn stage_verified_frontend(tmp:&Path,source:&Path,name:&str,expected:&str)->Result<PathBuf,String>{
    use std::io::Read;
    use std::os::unix::fs::{OpenOptionsExt,PermissionsExt};
    const MAX:u64=16*1024*1024;
    let desc=fs::File::open(source).map_err(|_|"Pausa ARMHF não copiada no cartão")?;
    if !desc.metadata().is_ok_and(|m|m.is_file() && m.len()<=MAX){
        return Err("Pausa ARMHF com tamanho inválido".into());
    }
    let exe=tmp.join(name);
    let mut out=fs::OpenOptions::new().write(true).create_new(true).mode(0o600)
        .open(&exe).map_err(|e|e.to_string())?;
    let size=std::io::copy(&mut desc.take(MAX+1),&mut out).map_err(|e|e.to_string())?;
    if size>MAX{return Err("Pausa ARMHF com tamanho inválido".into());}
    drop(out);
    let hash=Command::new("/usr/bin/sha256sum").arg(&exe).output().map_err(|e|e.to_string())?;
    if !hash.status.success() || !String::from_utf8_lossy(&hash.stdout)
        .split_ascii_whitespace().next().is_some_and(|value|value==expected) {
        return Err("Pausa ARMHF não coincide com a versão assinada".into());
    }
    fs::set_permissions(&exe,fs::Permissions::from_mode(0o700)).map_err(|e|e.to_string())?;
    Ok(exe)
}

fn visual_config(fps:bool)->String {
    let mut s=String::from(r#"menu_driver = "ozone"
menu_pause_libretro = "true"
menu_mouse_enable = "false"
menu_ignore_missing_assets = "true"
input_menu_toggle_gamepad_combo = "4"
input_quit_gamepad_combo = "0"
menu_swap_ok_cancel_buttons = "false"
user_language = "7"
notification_show_config_override_load = "false"
notification_show_remap_load = "false"
notification_show_autoconfig = "false"
notification_show_refresh_rate = "false"
"#);
    s.push_str(&fps_config(fps));
    s
}

fn run_portable_visual(catalog:&Catalog,id:usize,fps:bool)->Result<(),String> {
    let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let temp=std::env::temp_dir().join(format!("felivium-ui-{}-{stamp}",std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&temp).map_err(|e|e.to_string())?;
    let files=Files{config:temp.join("retroarch.cfg"),temp,state:PathBuf::new()};
    fs::write(&files.config,visual_config(fps)).map_err(|e|e.to_string())?;
    // Do not redirect saves, BIOS, core configuration, input drivers, audio or
    // video. The existing system profile remains the source of those settings.
    let mut cmd=catalog.command_with_portable_native_pause(id,&files.config)?;
    if let Err(err)=configure_capture_dir(&mut cmd,super::media_dir("capturas").as_deref()){
        eprintln!("Felivium capturas: {err}");
    }
    run_session_command(Ok(cmd))
}

fn configure_capture_dir(command:&mut Command,dir:Option<&Path>)->std::io::Result<()>{
    command.env_remove("FELIVIUM_CAPTURAS_DIR");
    if let Some(dir)=dir{
        fs::create_dir_all(dir)?;
        command.env("FELIVIUM_CAPTURAS_DIR",dir);
    }
    Ok(())
}

#[test]
fn captura_usa_diretorio_da_galeria_sem_habilitar_quando_invalido(){
    let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let temp=std::env::temp_dir().join(format!("felivium-test-capture-{}-{stamp}",std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&temp).unwrap();
    let guard=Files{config:temp.join("retroarch.cfg"),temp,state:PathBuf::new()};
    let capture=guard.temp.join("capturas");
    let mut cmd=Command::new("retroarch");
    configure_capture_dir(&mut cmd,Some(&capture)).unwrap();
    assert!(capture.is_dir());
    assert!(cmd.get_envs().any(|(k,v)|k=="FELIVIUM_CAPTURAS_DIR" && v==Some(capture.as_os_str())));
    let invalid=guard.temp.join("arquivo");
    fs::write(&invalid,b"arquivo").unwrap();
    assert!(configure_capture_dir(&mut cmd,Some(&invalid)).is_err());
    assert!(cmd.get_envs().any(|(k,v)|k=="FELIVIUM_CAPTURAS_DIR" && v.is_none()));
}

#[test]
fn overlay_visual_nao_sobrescreve_emulacao_ou_saves(){
    let cfg=visual_config(true);
    for key in ["savefile_directory","savestate_directory","system_directory","input_driver","audio_driver",
                "video_driver","input_remapping_directory","core_options_path","libretro_directory"]{
        assert!(!cfg.contains(key),"{key}");
    }
    assert!(cfg.contains("input_menu_toggle_gamepad_combo = \"4\""));
    assert!(cfg.contains("fps_show = \"true\""));
}

fn run_portable_native(catalog:&Catalog,id:usize,fps:bool)->Result<(),String> {
    const DATA:&str="/home/ark/.local/share/felivium/retroarch-teste";
    for dir in ["saves","estados","remaps","config","cache"] {
        fs::create_dir_all(Path::new(DATA).join(dir)).map_err(|e|e.to_string())?;
    }
    let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let temp=std::env::temp_dir().join(format!("felivium-native-{}-{stamp}",std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&temp).map_err(|e|e.to_string())?;
    let files=Files{config:temp.join("retroarch.cfg"),temp,state:PathBuf::new()};
    let profile=format!(r#"
menu_driver = "ozone"
menu_pause_libretro = "true"
menu_mouse_enable = "false"
menu_ignore_missing_assets = "true"
user_language = "7"
config_save_on_exit = "false"
input_menu_toggle_gamepad_combo = "4"
input_quit_gamepad_combo = "0"
audio_driver = "alsathread"
input_driver = "udev"
input_joypad_driver = "udev"
joypad_autoconfig_dir = "/home/ark/.config/retroarch/autoconfig"
video_driver = "gl"
video_context_driver = "kms"
video_threaded = "true"
video_fullscreen = "true"
video_vsync = "true"
video_swap_interval = "1"
audio_sync = "true"
menu_throttle_framerate = "true"
fastforward_ratio = "1.0"
video_font_enable = "true"
gfx_widgets_enable = "true"
fps_show = "{fps}"
fps_update_interval = "60"
framecount_show = "false"
libretro_info_path = "/home/ark/.config/retroarch/cores"
assets_directory = "/home/ark/.config/retroarch/assets"
savefile_directory = "{DATA}/saves"
savestate_directory = "{DATA}/estados"
rgui_config_directory = "{DATA}/config"
input_remapping_directory = "{DATA}/remaps"
cache_directory = "{DATA}/cache"
playlist_directory = "{DATA}/config"
content_history_dir = "{DATA}/config"
core_options_path = "{DATA}/config/opcoes.cfg"
system_directory = "/roms/bios"
block_sram_overwrite = "true"
history_list_enable = "false"
stdin_cmd_enable = "false"
network_cmd_enable = "false"
"#);
    fs::write(&files.config,profile).map_err(|e|e.to_string())?;
    let mut command=catalog.command_with_portable_native_pause(id,&files.config)?;
    if let Err(err)=configure_capture_dir(&mut command,super::media_dir("capturas").as_deref()){
        eprintln!("Felivium capturas: {err}");
    }
    if let Some(trophies)=super::media_dir("conquistas"){
        if let Err(err)=fs::create_dir_all(&trophies){eprintln!("Felivium conquistas: {err}");}
        else {command.env("FELIVIUM_TROFEUS_DIR",trophies);}
    }
    run_session_command(Ok(command))
}

fn fps_config(on:bool)->String {
    format!("fps_show = \"{on}\"\nfps_update_interval = \"60\"\nframecount_show = \"false\"\ngfx_widgets_enable = \"true\"\nmenu_widget_scale_auto = \"false\"\nmenu_widget_scale_factor = \"0.65\"\nmenu_widget_scale_factor_windowed = \"0.65\"\nconfig_save_on_exit = \"false\"\n")
}

fn run_with_fps(catalog:&Catalog,id:usize,fps:bool,run:impl FnOnce(Result<Command,String>)->Result<(),String>)->Result<(),String> {
    if !catalog.is_retroarch(id) {return run(catalog.command(id));}
    let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let temp=std::env::temp_dir().join(format!("felivium-fps-{}-{stamp}",std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&temp)
        .map_err(|e|format!("Não criei o perfil de FPS: {e}"))?;
    let files=Files{config:temp.join("fps.cfg"),temp,state:PathBuf::new()};
    fs::write(&files.config,fps_config(fps)).map_err(|e|format!("Não gravei o perfil de FPS: {e}"))?;
    let config=files.config.to_str().filter(|p|!p.contains('|')).ok_or("Pasta temporária incompatível")?;
    run(catalog.command_with_session_config(id,config,false))
}

fn drive(
    link:&mut Link,files:&Files,c:&mut Canvas<Window>,t:&mut Lettering,events:&mut sdl2::EventPump,
    pads:Option<&GameControllerSubsystem>,devices:&mut HashMap<u32,GameController>,title:&str,
)->Result<(),String> {
    let mut menu=PauseMenu::default();
    let mut state=None;
    let mut next_status=Instant::now()+Duration::from_millis(450);
    let mut pending:Option<Pending>=None;
    let mut shown=false;
    let mut dirty=false;
    let mut leak_guard=Instant::now();
    let mut awaiting:Option<Instant>=None;
    let mut can_control=true;
    loop {
        if let Some(status)=link.child.try_wait().map_err(|e|e.to_string())? {
            return if status.success(){Ok(())}else{
                eprintln!("Felivium: RetroArch encerrou: {status}");
                Err(format!("O RetroArch terminou com erro ({status})"))
            };
        }
        let now=Instant::now();
        while let Ok(reply)=link.receive.try_recv() {
            match reply {
                Response::Status(current)=>{
                    awaiting=None;
                    state=Some(current);
                    if pending.as_ref().is_some_and(|p|matches!(p.action,Wait::Toggle(wanted) if current==wanted)) {
                        pending=None;dirty=true;
                    }
                    if current==GameState::Paused && !shown && now>=leak_guard && can_control {
                        shown=true;dirty=true;menu.selected=0;menu.notice=None;menu.confirm=None;
                        c.window_mut().show();c.window_mut().raise();
                    } else if current==GameState::Playing && shown {
                        shown=false; c.window_mut().hide();
                    }
                }
                Response::Load(ok) if pending.as_ref().is_some_and(|p|matches!(p.action,Wait::Load))=>{
                    pending=None;dirty=true;
                    menu.notice=Some(if ok{"Carregamento enviado ao RetroArch."}else{"RetroArch recusou o estado."});
                }
                _=>{},
            }
        }
        if let Some(work)=pending.as_ref() {
            if matches!(work.action,Wait::Save(before) if stamp(&files.state).is_some_and(|current|Some(current)!=before)) {
                pending=None;menu.notice=Some("Estado salvo.");dirty=true;
            } else if now>=work.until {
                menu.notice=Some("RetroArch não confirmou esta ação.");pending=None;dirty=true;
            }
        }
        if can_control && now>=next_status {
            if awaiting.is_none_or(|when|now.saturating_duration_since(when)>Duration::from_secs(1)) {
                can_control=link.send("GET_STATUS\n").is_ok();
                awaiting=Some(now);
            }
            next_status=now+STATUS_PERIOD;
        }
        if dirty && shown {
            if let Err(e)=menu.draw(c,t,title,stamp(&files.state).is_some(),pending.is_some()) {
                eprintln!("Felivium: painel indisponível: {e}");
                // No terminal crash or orphan pause if graphics cannot render the panel.
                let _=link.send("PAUSE_TOGGLE\n");
                c.window_mut().hide();
                shown=false;can_control=false;
            }
            dirty=false;
        }
        if let Some(event)=events.wait_event_timeout(if shown {40}else{66}) {
            update_gamepads(pads,devices,&event);
            let key=menu.input(&event);
            if !shown {
                if key==Some(Keycode::M) && state==Some(GameState::Playing) && pending.is_none() && can_control {
                    if link.send("PAUSE_TOGGLE\n").is_ok() {pending=Some(Pending::new(Wait::Toggle(GameState::Paused)));}
                }
                continue;
            }
            if pending.is_some() || now<leak_guard {continue;}
            let intent=if matches!(event,Event::Quit{..}) {Intent::Resume}
                else if let Some(k)=key {menu.key(k,stamp(&files.state).is_some())} else {continue;};
            dirty=true;
            let command=match intent {
                Intent::Resume=>Some(("PAUSE_TOGGLE\n",Wait::Toggle(GameState::Playing))),
                Intent::Save=>Some(("SAVE_STATE\n",Wait::Save(stamp(&files.state)))),
                Intent::Load=>Some(("LOAD_STATE_SLOT 0\n",Wait::Load)),
                Intent::Exit=>Some(("QUIT\n",Wait::Exit)),
                Intent::Native=>{
                    if link.send("PAUSE_TOGGLE\n").is_ok() {
                        // Wait a frame: the command driver coalesces actions within an iteration.
                        std::thread::sleep(Duration::from_millis(100));
                        let _=link.send("MENU_TOGGLE\n");
                        leak_guard=Instant::now()+Duration::from_secs(1);
                        c.window_mut().hide();shown=false;
                    }
                    None
                }
                Intent::None=>None,
            };
            if let Some((text,action))=command {
                if link.send(text).is_ok(){pending=Some(Pending::new(action));}
                else{menu.notice=Some("Comando indisponível no RetroArch.");}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancels_without_actions_and_handles_empty_state() {
        let mut menu=PauseMenu::default();
        assert_eq!(menu.key(Keycode::Return,false),Intent::Resume);
        menu.key(Keycode::Down,false);
        assert_eq!(menu.key(Keycode::Return,false),Intent::Save);
        assert_eq!(menu.key(Keycode::Return,true),Intent::None);
        assert_eq!(menu.key(Keycode::Return,true),Intent::None);
        menu.key(Keycode::Down,false);
        assert_eq!(menu.key(Keycode::Return,false),Intent::None);
        assert_eq!(menu.key(Keycode::Return,true),Intent::Load);
        menu.key(Keycode::Down,true);menu.key(Keycode::Return,true);
        assert_eq!(menu.key(Keycode::Return,true),Intent::None);
        menu.key(Keycode::Return,true);menu.key(Keycode::Right,true);
        assert_eq!(menu.key(Keycode::Return,true),Intent::Exit);
        assert_eq!(parse_response("GET_STATUS PLAYING gba"),Some(Response::Status(GameState::Playing)));
        assert_eq!(parse_response("GET_STATUS PAUSED gba"),Some(Response::Status(GameState::Paused)));
        assert_eq!(parse_response("LOAD_STATE_SLOT 0 OK"),Some(Response::Load(true)));
    }
}

