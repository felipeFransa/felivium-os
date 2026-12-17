use serde::Deserialize;
use crate::theme;
#[path="library_scan.rs"]
mod library_scan;
pub(super) use library_scan::ScanResult;

use std::{collections::{HashMap,HashSet}, fs, io::{Read, Write}, path::{Path, PathBuf}, process::Command};

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Category { Ps1, Gba, Snes, Ports, Other }

#[derive(Deserialize)]
#[serde(rename_all="snake_case")]
enum Native { Duckstation }

#[derive(Deserialize, Default, Clone, PartialEq, Eq)]
#[serde(rename_all="snake_case")]
enum Runner { #[default] Retroarch, Retroarch32, Darkosen, Darkosen32 }

#[derive(Deserialize)]
#[serde(tag="kind", rename_all="snake_case", deny_unknown_fields)]
enum Launch {
    Demo {},
    Retroarch { rom: PathBuf, core: PathBuf, #[serde(default)] runner: Runner },
    Standalone { app: Native, rom: PathBuf, executable: PathBuf },
    Port { entry: PathBuf, sha256: String },
    Unconfigured {},
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Game {
    id: String,
    pub title: String,
    pub short: String,
    pub lines: [String;2],
    category: Category,
    pub platform: String,
    pub genre: String,
    pub year: Option<u16>,
    pub description: Option<String>,
    #[serde(default)]
    pub favorite: bool,
    pub cover: [u8;3],
    artwork: Option<PathBuf>,
    #[serde(default="enabled")]
    pub in_library: bool,
    launch: Launch,
}

fn enabled() -> bool { true }

impl Game {
    pub fn category(&self) -> usize {
        match self.category { Category::Ps1=>2, Category::Gba=>3, Category::Snes=>4, Category::Ports=>5, Category::Other=>0 }
    }
    pub fn session_id(&self)->&str { &self.id }
    pub fn is_demo(&self) -> bool { matches!(self.launch, Launch::Demo {}) }
    pub fn is_configured(&self) -> bool { !matches!(self.launch, Launch::Unconfigured {}) }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    home: Vec<String>,
    #[serde(default)]
    imported: bool,
    games: Vec<Game>,
    #[serde(default)]
    importar_gba: Option<PathBuf>,
}

pub(super) struct Catalog {
    pub home: Vec<usize>,
    pub imported: bool,
    pub games: Vec<Game>,
    base: PathBuf,
    history: Option<PathBuf>,
    favorites_file: Option<PathBuf>,
    scanned:HashMap<String,library_scan::FileStamp>,
}

impl Catalog {
    pub fn parse(content: &str, base: PathBuf) -> Result<Self,String> {
        let mut manifest: Manifest = serde_json::from_str(content).map_err(|e| format!("Catálogo inválido: {e}"))?;
        if let Some(core) = manifest.importar_gba.as_ref() {
            let imported = discover_gba(&base, core, &manifest.games);
            let at = manifest.games.iter().position(|g| matches!(g.category, Category::Gba))
                .unwrap_or(manifest.games.len());
            manifest.games.splice(at..at, imported);
        }
        if manifest.games.is_empty() || manifest.games.len()>10_000 {
            return Err("O catálogo deve ter entre 1 e 10.000 jogos.".into());
        }
        let mut seen = HashSet::new();
        for game in &manifest.games {
            if game.id.trim().is_empty() || game.id.len()>256 || !seen.insert(&game.id) {
                return Err(format!("ID vazio ou repetido no catálogo: {}",game.id));
            }
            for text in [&game.title,&game.short,&game.lines[0],&game.lines[1],&game.platform,&game.genre] {
                if text.chars().count()>112 || text.chars().any(char::is_control) {
                    return Err(format!("Texto inválido no jogo {}",game.id));
                }
            }
            if game.description.as_ref().is_some_and(|text|text.chars().count()>2048 || text.chars().any(char::is_control)) {
                return Err(format!("Descrição inválida no jogo {}",game.id));
            }
            if matches!(game.launch, Launch::Port {..}) &&
                (!matches!(game.category,Category::Ports) || game.platform != "Ports") {
                return Err("Ports cadastrados devem usar a plataforma Ports e categoria ports.".into());
            }
            if game.title.trim().is_empty() || game.short.trim().is_empty() {
                return Err(format!("Nome vazio no jogo {}",game.id));
            }
        }
        if !(1..=4).contains(&manifest.home.len()) { return Err("A tela inicial aceita entre 1 e 4 jogos.".into()); }
        let mut home = Vec::new();
        for id in &manifest.home {
            if let Some(index) = manifest.games.iter().position(|g| &g.id == id) {
                home.push(index);
            } else if manifest.importar_gba.is_some() && matches!(id.as_str(), "firered" | "leafgreen") {
                // The installed files may be absent; keep the four-slot prototype usable.
                home.push(manifest.games.iter().position(|g| g.id == if id == "firered" {"stardew"} else {"tekken3"})
                    .or_else(|| manifest.games.iter().position(|g| g.in_library)).unwrap_or(0));
            } else {
                return Err(format!("A tela inicial aponta para um jogo inexistente: {id}"));
            }
        }
        Ok(Self { home, imported: manifest.imported, games: manifest.games, base, history: None, favorites_file:None, scanned:HashMap::new() })
    }

    pub fn demo() -> Self {
        Self::parse(include_str!("../assets/catalogo-demo.json"),PathBuf::from(".")).expect("Catálogo de demonstração válido")
    }

    pub fn load(path: Option<&Path>) -> Result<Self,String> {
        let default = Path::new("catalogo.json");
        let selected = path.unwrap_or(default);
        match selected.canonicalize() {
            Ok(file) => {
                let bytes = fs::metadata(&file).map_err(|e|e.to_string())?.len();
                if bytes > 4*1024*1024 {return Err("Catálogo maior que 4 MB.".into());}
                let base = file.parent().ok_or("Catálogo sem pasta")?.to_path_buf();
                let text = fs::read_to_string(&file).map_err(|e|format!("Falha ao ler o catálogo: {e}"))?;
                let mut catalog=Self::parse(&text,base)?;
                catalog.history=Some(file.with_extension("felivium-recentes.json"));
                catalog.favorites_file=Some(file.with_extension("felivium-favoritos.json"));
                Ok(catalog)
            }
            Err(e) if path.is_none() && e.kind()==std::io::ErrorKind::NotFound => Ok(Self::demo()),
            Err(e) => Err(format!("Não abri {}: {e}",selected.display())),
        }
    }

    pub fn last_played(&self) -> Option<usize> {
        let mut bytes=Vec::new();
        fs::File::open(self.history.as_ref()?).ok()?.take(2049).read_to_end(&mut bytes).ok()?;
        if bytes.len()>2048 {return None;}
        let id: String=serde_json::from_slice(&bytes).ok()?;
        self.games.iter().enumerate().position(|(index,game)| game.id==id && self.can_resume(index))
    }

    pub fn can_resume(&self, id: usize) -> bool {
        self.games.get(id).is_some_and(|game| self.verify_scan_item(game) && match &game.launch {
            Launch::Retroarch {rom,core,..} => self.file(rom,"jogo").is_ok() && self.file(core,"núcleo").is_ok(),
            Launch::Standalone {rom,executable,..} => self.file(rom,"jogo").is_ok() && self.file(executable,"emulador").is_ok(),
            _ => false,
        })
    }

    pub fn remember(&self, id: usize) -> std::io::Result<()> {
        let Some(path)=&self.history else {return Ok(());};
        let serialized=serde_json::to_vec(&self.games[id].id)?;
        let temp=path.with_extension(format!("tmp-{}",std::process::id()));
        let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        let write=file.write_all(&serialized).and_then(|()| file.sync_all());
        drop(file);
        let result=write.and_then(|()| fs::rename(&temp,path));
        if result.is_err() {let _=fs::remove_file(&temp);}
        result
    }

    pub fn favorites(&self) -> Vec<bool> {
        let overrides=self.favorites_file.as_ref().and_then(|path| {
            let mut bytes=Vec::new();
            fs::File::open(path).ok()?.take(512*1024+1).read_to_end(&mut bytes).ok()?;
            if bytes.len()>512*1024 {return None;}
            serde_json::from_slice::<std::collections::BTreeMap<String,bool>>(&bytes).ok()
        }).unwrap_or_default();
        self.games.iter().map(|game|overrides.get(&game.id).copied().unwrap_or(game.favorite)).collect()
    }

    pub fn save_favorites(&self, favorites: &[bool]) -> std::io::Result<()> {
        let Some(path)=&self.favorites_file else {return Ok(());};
        let overrides: std::collections::BTreeMap<_,_>=self.games.iter().zip(favorites).filter_map(|(g,&on)|
            (g.favorite!=on).then_some((&g.id,on))).collect();
        let bytes=serde_json::to_vec(&overrides)?;
        let temp=path.with_extension(format!("favorites-tmp-{}",std::process::id()));
        let mut out=fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        let result=out.write_all(&bytes).and_then(|()|out.sync_all());
        drop(out);
        let result=result.and_then(|()|fs::rename(&temp,path));
        if result.is_err() {let _=fs::remove_file(&temp);}
        result
    }

    pub fn prioritize(&mut self, id: usize) {
        if let Some(index)=self.home.iter().position(|&game| game==id) {
            self.home[..=index].rotate_right(1);
        } else {
            self.home.rotate_right(1);
            self.home[0]=id;
        }
    }

    pub fn artwork(&self, game: &Game) -> Option<PathBuf> {
        let path=game.artwork.as_ref()?;
        if path.is_absolute() || path.components().any(|component|matches!(component,std::path::Component::ParentDir)) {return None;}
        let base=self.base.canonicalize().ok()?;
        let file=base.join(path).canonicalize().ok()?;
        if file.starts_with(base) && file.is_file() {Some(file)} else {None}
    }

    pub fn is_retroarch(&self,id:usize)->bool { self.games.get(id).is_some_and(|g|matches!(g.launch,Launch::Retroarch{..})) }

    pub fn portable_pause_target(&self,id:usize)->Option<(&'static str,&'static str,Option<&'static str>)>{
        let game=self.games.get(id)?;
        let Launch::Retroarch{runner,core,..}=&game.launch else {return None;};
        portable_pause_profile(runner,&game.platform,core.file_name()?.to_str()?)
    }

    pub fn tested_arm64_pause_label(&self,id:usize)->Option<&'static str>{
        let game=self.games.get(id)?;
        let Launch::Retroarch{runner:Runner::Darkosen,core,..}=&game.launch else {return None;};
        tested_arm64_pause_label(&game.platform,core.file_name()?.to_str()?)
    }

    pub fn remaining_pause_target(&self,id:usize)->Option<(&'static str,bool,bool)>{
        let game=self.games.get(id)?;
        let Launch::Retroarch{runner,core,..}=&game.launch else {return None;};
        remaining_pause_target(runner,&game.platform,core.file_name()?.to_str()?)
    }

    pub fn command_with_portable_native_pause(&self,id:usize,profile:&Path)->Result<Command,String>{
        let (label,exe,stock)=self.portable_pause_target(id).ok_or("Núcleo sem pausa Felivium")?;
        if !self.verify_scan_item(&self.games[id]) {return Err("Arquivo reexaminado mudou. Reabra a biblioteca para conferir.".into());}
        let Launch::Retroarch{rom,core,..}=&self.games[id].launch else {unreachable!()};
        let rom=self.file(rom,"arquivo do jogo")?;
        let core=self.file(core,"núcleo do RetroArch")?;
        let mut command=Command::new(exe);
        if let Some(cfg)=stock{
            if !Path::new(cfg).is_file(){return Err("Perfil original do emulador não encontrado".into());}
            command.args(["--config",cfg]).arg("--appendconfig").arg(profile);
        }else{
            command.arg("--config").arg(profile);
        }
        command.arg("-L").arg(core).arg(rom)
            .env("FELIVIUM_QUICK_MENU","1").env("FELIVIUM_UI_FOCO","1")
            .env("FELIVIUM_UI_PLATAFORMA",label)
            .env("FELIVIUM_PALETTE",theme::active().id())
            .env("SDL_VIDEO_EGL_DRIVER","libEGL.so")
            .current_dir(&self.base);
        Ok(command)
    }

    pub fn desktop_native_pause_label(&self,id:usize)->Option<&str> {
        let game=self.games.get(id)?;
        let Launch::Retroarch{runner:Runner::Retroarch,core,..}=&game.launch else {return None;};
        let core=core.file_name()?.to_str()?;
        match (game.platform.as_str(),core) {
            ("GBA","mgba_libretro.so") |
            ("Game Boy"|"GB"|"Game Boy Color"|"GBC","gambatte_libretro.so") |
            ("NES"|"Famicom","nestopia_libretro.so") |
            ("SNES"|"Super Famicom"|"SNES Hacks","snes9x_libretro.so") |
            ("Mega Drive"|"Game Gear","genesis_plus_gx_libretro.so") |
            ("PC Engine","mednafen_pce_fast_libretro.so") |
            ("Atari 2600","stella_libretro.so") |
            ("Atari 5200","atari800_libretro.so") |
            ("CPS-1"|"CPS-2"|"CPS-3"|"Neo Geo","fbneo_libretro.so") |
            ("ColecoVision","gearcoleco_libretro.so") |
            ("Dreamcast","flycast_libretro.so") |
            ("Nintendo 64","mupen64plus_next_libretro.so") |
            ("PSP","ppsspp_libretro.so") |
            ("PS1","pcsx_rearmed_libretro.so") |
            ("Sega 32X","picodrive_libretro.so") |
            ("MSX","fmsx_libretro.so") |
            ("MAME 2003","mame2003_plus_libretro.so")=>Some(game.platform.as_str()),
            _=>None,
        }
    }

    pub fn desktop_pause_stem(&self,id:usize)->Option<String> {
        let game=self.games.get(id)?;
        if !matches!(game.category,Category::Gba) {return None;}
        if let Launch::Retroarch{runner:Runner::Retroarch,rom,..}=&game.launch {
            return self.file(rom,"jogo").ok()?.file_stem()?.to_str().map(str::to_owned);
        }
        None
    }

    pub fn command_with_session_config(&self,id:usize,config:&str,replace_overlay:bool)->Result<Command,String>{
        self.session_command(id,Some((config,replace_overlay)))
    }

    pub fn command(&self, id: usize) -> Result<Command,String> {
        self.session_command(id,None)
    }

    fn session_command(&self,id:usize,session_overlay:Option<(&str,bool)>)->Result<Command,String>{
        let game = self.games.get(id).ok_or("Jogo não encontrado no catálogo")?;
        if !self.verify_scan_item(game) {return Err("Arquivo reexaminado mudou. Reabra a biblioteca para conferir.".into());}
        match &game.launch {
            Launch::Demo {} => {
                let mut command = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
                command.args(["--demo-game", &game.title]).env("FELIVIUM_PALETTE",theme::active().id());
                Ok(command)
            }
            Launch::Retroarch {rom,core,runner} => {
                let core=self.file(core,"núcleo do RetroArch")?;
                let rom=self.file(rom,"arquivo do jogo")?;
                // Arguments are passed directly: the catalogue cannot supply a shell command.
                let (exe, native_config)=match runner {
                    Runner::Retroarch=>("retroarch",None),
                    Runner::Retroarch32=>("retroarch32",None),
                    Runner::Darkosen=>("/opt/retroarch/bin/retroarch",Some("/home/ark/.config/retroarch/retroarch.cfg")),
                    Runner::Darkosen32=>("/opt/retroarch/bin/retroarch32",Some("/home/ark/.config/retroarch32/retroarch.cfg")),
                };
                let mut command=Command::new(exe);
                if let Some(native_config)=native_config {
                    if !Path::new(exe).is_file() || !Path::new(native_config).is_file() {
                        return Err("RetroArch nativo do dArkOSen não encontrado".into());
                    }
                    command.args(["--config",native_config]);
                }
                let config=self.base.join("assets/retroarch-felivium.cfg");
                if let Some((session,replace_overlay))=session_overlay {
                    // Private input and a Felivium-only state slot. The regular savefile (.srm)
                    // path is not overridden. Other runners keep their existing config.
                    let path=if !replace_overlay && config.is_file() {
                        let existing=config.canonicalize().map_err(|e|e.to_string())?;
                        let existing=existing.to_str().filter(|s|!s.contains('|')).ok_or("Overlay contém separador não permitido")?;
                        format!("{existing}|{session}")
                    } else {session.to_owned()};
                    command.arg("--appendconfig").arg(path);
                } else if config.is_file() {
                    command.arg("--appendconfig").arg(config.canonicalize().map_err(|e|e.to_string())?);
                }
                if matches!(runner,Runner::Retroarch) && matches!(game.category,Category::Gba)
                    && core.file_name().and_then(|p|p.to_str())==Some("mgba_libretro.so") {
                    if let Some(dir)=crate::media_dir("conquistas") {
                        if std::fs::create_dir_all(&dir).is_ok(){
                            command.env("FELIVIUM_TROFEUS_DIR",dir);
                        }
                    }
                }
                command.arg("-L").arg(core).arg(rom).current_dir(&self.base);
                Ok(command)
            }
            Launch::Standalone {app,rom,executable} => {
                let rom=self.file(rom,"arquivo do jogo")?;
                let exe=self.file(executable,"emulador independente")?;
                let parent=exe.parent().ok_or("Pasta do emulador não encontrada")?;
                let mut command=Command::new(&exe);
                // Only built-in argument patterns. The XML cannot provide an executable,
                // shell body, arguments, or an environment override.
                match app {
                    Native::Duckstation => {
                        command.args(["-batch","-fullscreen","--"]);
                        let lib=parent.join("lib");
                        if lib.is_dir() { command.env("LD_LIBRARY_PATH",lib); }
                    }
                }
                command.arg(rom).current_dir(parent);
                Ok(command)
            }
            Launch::Port {entry,sha256} => {
                let root=if crate::portable_runtime() {
                    PathBuf::from("/roms/ports/felivium")
                } else {
                    self.base.canonicalize().map_err(|_|"Pasta do catálogo de ports não encontrada.")?
                        .join("ports/felivium")
                };
                crate::port::command(&root,entry,sha256)
            }
            Launch::Unconfigured {} => Err("Jogo ainda não configurado".into()),
        }
    }

    fn file(&self,p:&Path,label:&str) -> Result<PathBuf,String> {
        let full=self.base.join(p);
        let canonical=full.canonicalize().map_err(|_|format!("Não encontrei o {label}"))?;
        if !canonical.is_file() {return Err(format!("O {label} não é um arquivo."));}
        Ok(canonical)
    }
}


// Only opt-in loose GBA ROMs. No archives, symlinks, ROM writes or network access.
fn discover_gba(base: &Path, core: &Path, existing: &[Game]) -> Vec<Game> {
    let dir = base.join("jogos/gba");
    let Ok(root) = base.canonicalize() else { return Vec::new(); };
    let Ok(canonical_dir) = dir.canonicalize() else { return Vec::new(); };
    if canonical_dir != root.join("jogos/gba") { return Vec::new(); }
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new(); };
    let mut roms: Vec<_> = entries.filter_map(Result::ok).filter(|entry| {
        entry.file_type().is_ok_and(|kind| kind.is_file()) &&
            entry.path().extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("gba"))
    }).map(|entry| entry.file_name()).collect();
    roms.sort();
    let explicit: HashSet<_> = existing.iter().filter_map(|game| match &game.launch {
        Launch::Retroarch {rom, ..} => base.join(rom).canonicalize().ok(),
        _ => None,
    }).collect();
    let mut ids: HashSet<String> = existing.iter().map(|g| g.id.clone()).collect();
    let mut games = Vec::new();
    for file in roms {
        if existing.len() + games.len() >= 10_000 { break; }
        let relative = Path::new("jogos/gba").join(&file);
        let full = root.join(&relative);
        if explicit.contains(&full) { continue; }
        let Some(stem) = relative.file_stem().and_then(|name| name.to_str()) else { continue; };
        let mut header = [0u8; 0xbe];
        let Ok(mut input) = fs::File::open(full) else { continue; };
        if Read::read_exact(&mut input, &mut header).is_err() || header[0xb2] != 0x96 ||
            header[0xa0..0xbe].iter().fold(0x19u8, |a, b| a.wrapping_add(*b)) != 0 {
            continue;
        }
        let known = match &header[0xac..0xb0] {
            b"BPRE" => Some(("firered", "Pokémon FireRed", "FireRed", [47,98,78])),
            b"BPGE" => Some(("leafgreen", "Pokémon LeafGreen", "LeafGreen", [47,99,56])),
            _ => None,
        }.filter(|(id, ..)| !ids.contains(*id));
        let fallback: String = stem.chars().filter(|c| !c.is_control()).take(100).collect();
        if fallback.trim().is_empty() { continue; }
        let (id,title,short,lines,genre,cover) = if let Some((id,title,short,cover)) = known {
            (id.to_string(),title.to_string(),short.to_string(),["POKÉMON".into(),short.to_uppercase()],"RPG",cover)
        } else {
            // Stable per filename, not per scan order or position in the UI.
            let key = file.as_encoded_bytes().iter().fold(0xcbf29ce484222325u64, |a,b|
                (a ^ u64::from(*b)).wrapping_mul(0x100000001b3));
            let mut lines = fallback.splitn(2, ' ');
            (format!("gba-{key:016x}"),fallback.clone(),fallback.clone(),
                [lines.next().unwrap_or("").into(),lines.next().unwrap_or("").into()],"Gênero não cadastrado",[53,76,94])
        };
        if !ids.insert(id.clone()) { continue; }
        let art_dir = Path::new("assets/capas/gba");
        let exact = art_dir.join(Path::new(&file).with_extension("png"));
        let artwork = if base.join(&exact).is_file() { exact } else { art_dir.join(format!("{id}.png")) };
        games.push(Game { id, title, short, lines, category: Category::Gba, platform: "GBA".into(),
            genre: genre.into(), year:None, description:None, favorite:false, cover, artwork: Some(artwork), in_library: true,
            launch: Launch::Retroarch { rom: relative, core: core.into(), runner:Runner::Retroarch } });
    }
    games
}

pub(super) fn test() {
    let sample=Catalog::demo();
    assert_eq!(sample.games.len(),12);
    assert_eq!(sample.games[sample.home[1]].title,"Sonic");
    assert!(Catalog::parse("{",PathBuf::from(".")).is_err());
    let mut manifest: serde_json::Value=serde_json::from_str(include_str!("../assets/catalogo-demo.json")).unwrap();
    manifest["games"][0]["launch"]=serde_json::json!({"kind":"retroarch","rom":"inexistente.zip","core":"inexistente_libretro.so"});
    let fixture=Catalog::parse(&manifest.to_string(),PathBuf::from(".")).unwrap();
    assert!(fixture.command(0).unwrap_err().contains("núcleo"));
    manifest["games"][0]["launch"]=serde_json::json!({"kind":"unconfigured","command":"echo nao"});
    assert!(Catalog::parse(&manifest.to_string(),PathBuf::from(".")).is_err());
    manifest["games"][0]["launch"]=serde_json::json!({"kind":"demo"});
    manifest["games"][1]["id"]=manifest["games"][0]["id"].clone();
    assert!(Catalog::parse(&manifest.to_string(),PathBuf::from(".")).is_err());
}

pub(super) fn ports_smoke(canvas:&mut sdl2::render::Canvas<sdl2::video::Window>) -> Result<(),String> {
    let temp=std::env::temp_dir().join(format!("felivium-ports-smoke-{}",std::process::id()));
    let bundle=temp.join("ports/felivium/Port-De-Teste");
    let err=|e:std::io::Error|e.to_string();
    fs::create_dir(&temp).map_err(err)?;
    let result=(||{
        fs::create_dir_all(&bundle).map_err(err)?;
        let file=bundle.join("iniciar.sh");
        fs::write(&file,b"#!/bin/bash\nprintf 'ok' > retorno.txt\n").map_err(err)?;
        let out=Command::new("/usr/bin/sha256sum").arg(&file).output().map_err(err)?;
        let value=String::from_utf8_lossy(&out.stdout);
        let sha=value.split_whitespace().next().ok_or("Sem SHA-256 de teste")?;
        let mut manifest:serde_json::Value=serde_json::from_str(include_str!("../assets/catalogo-demo.json")).unwrap();
        manifest["games"][0]["platform"]=serde_json::json!("Ports");
        manifest["games"][0]["category"]=serde_json::json!("ports");
        manifest["games"][0]["launch"]=serde_json::json!({"kind":"port","entry":"Port-De-Teste/iniciar.sh","sha256":sha});
        let catalog=Catalog::parse(&manifest.to_string(),temp.clone())?;
        crate::run_session(catalog.command(0),canvas)?;
        if fs::read_to_string(bundle.join("retorno.txt")).map_err(err)?!="ok" {
            return Err("O port de teste não voltou ao Felivium.".into());
        }
        Ok(())
    })();
    let _=fs::remove_dir_all(temp);
    result
}


// Shared visual front end, selecting exactly the same cores as the imported catalogue.
// Archives and save locations are still resolved by the existing runner/profile.
fn portable_pause_profile(runner:&Runner,platform:&str,core:&str)->Option<(&'static str,&'static str,Option<&'static str>)>{
    const RA:&str="/opt/felivium/retroarch-felivium";
    const RA32:&str="/opt/felivium/retroarch32-felivium";
    const PROFILE:&str="/home/ark/.config/retroarch/retroarch.cfg";
    const PROFILE32:&str="/home/ark/.config/retroarch32/retroarch.cfg";
    match (runner,platform,core){
        (Runner::Darkosen,"GBA","mgba_libretro.so")=>Some(("GBA",RA,None)),
        (Runner::Darkosen,"Game Boy"|"GB","gambatte_libretro.so")=>Some(("GB",RA,Some(PROFILE))),
        (Runner::Darkosen,"Game Boy Color"|"GBC","gambatte_libretro.so")=>Some(("GBC",RA,Some(PROFILE))),
        (Runner::Darkosen,"NES","nestopia_libretro.so")=>Some(("NES",RA,Some(PROFILE))),
        (Runner::Darkosen,"SNES","snes9x_libretro.so")=>Some(("SNES",RA,Some(PROFILE))),
        (Runner::Darkosen32,"PS1","pcsx_rearmed_rumble_libretro.so")=>Some(("PS1",RA32,Some(PROFILE32))),
        _=>None
    }
}

#[test]
fn pausa_visual_so_nos_nucleos_originais_do_catalogo(){
    for (platform,core,label) in [("Game Boy","gambatte","GB"),("Game Boy Color","gambatte","GBC"),
                                  ("NES","nestopia","NES"),("SNES","snes9x","SNES")]{
        let result=portable_pause_profile(&Runner::Darkosen,platform,&format!("{core}_libretro.so")).unwrap();
        assert_eq!(result.0,label);
        assert!(result.2.unwrap().ends_with("retroarch/retroarch.cfg"));
    }
    assert!(portable_pause_profile(&Runner::Darkosen,"GBA","mgba_libretro.so").unwrap().2.is_none());
    assert!(portable_pause_profile(&Runner::Darkosen32,"PS1","pcsx_rearmed_rumble_libretro.so").unwrap().1.ends_with("32-felivium"));
    assert!(portable_pause_profile(&Runner::Darkosen,"PS1","pcsx_rearmed_rumble_libretro.so").is_none());
    assert!(portable_pause_profile(&Runner::Darkosen,"NES","fceumm_libretro.so").is_none());
}

fn tested_arm64_pause_label(platform:&str,core:&str)->Option<&'static str>{
    // Only pairs that ran 90 frames on the exact RK3326 candidate under
    // AArch64 QEMU. This does not qualify DRM/KMS or controller input.
    match (platform,core){
        ("Game Boy"|"GB","gambatte_libretro.so")=>Some("GB"),
        ("Game Boy Color"|"GBC","gambatte_libretro.so")=>Some("GBC"),
        ("NES","nestopia_libretro.so")=>Some("NES"),
        ("Famicom","nestopia_libretro.so")=>Some("Famicom"),
        ("Mega Drive","genesis_plus_gx_libretro.so")=>Some("Mega Drive"),
        ("Game Gear","genesis_plus_gx_libretro.so")=>Some("Game Gear"),
        ("PC Engine","mednafen_pce_fast_libretro.so")=>Some("PC Engine"),
        ("Neo Geo","fbneo_libretro.so")=>Some("Neo Geo"),
        ("CPS-1","fbneo_libretro.so")=>Some("CPS-1"),
        ("CPS-2","fbneo_libretro.so")=>Some("CPS-2"),
        ("CPS-3","fbneo_libretro.so")=>Some("CPS-3"),
        ("Atari 2600","stella2014_libretro.so")=>Some("Atari 2600"),
        ("Atari 5200","atari800_libretro.so")=>Some("Atari 5200"),
        ("ColecoVision","gearcoleco_libretro.so")=>Some("ColecoVision"),
        ("MAME 2003","mame2003_plus_libretro.so")=>Some("MAME 2003"),
        ("MSX","fmsx_libretro.so")=>Some("MSX"),
        ("Sega 32X","picodrive_libretro.so")=>Some("Sega 32X"),
        _=>None,
    }
}

#[test]
fn expansion_does_not_switch_unqualified_pairs(){
    assert_eq!(tested_arm64_pause_label("CPS-3","fbneo_libretro.so"),Some("CPS-3"));
    assert_eq!(tested_arm64_pause_label("Game Gear","genesis_plus_gx_libretro.so"),Some("Game Gear"));
    for (platform,core) in [("GBA","mgba"),("PS1","pcsx_rearmed_rumble"),
        ("Nintendo 64","parallel_n64"),("Dreamcast","flycast"),("PSP","ppsspp"),
        ("SNES","snes9x"),("NES","fceumm"),("CPS-3","mame2003_plus")] {
        assert_eq!(tested_arm64_pause_label(platform,&format!("{core}_libretro.so")),None);
    }
}

fn remaining_pause_target(runner:&Runner,platform:&str,core:&str)->Option<(&'static str,bool,bool)>{
    // Tuple: UI label, ARMHF executable, preserve stock graphics driver.
    match (runner,platform,core) {
        (Runner::Darkosen,"SNES","snes9x_libretro.so")=>Some(("SNES",false,false)),
        (Runner::Darkosen,"Super Famicom","snes9x_libretro.so")=>Some(("Super Famicom",false,false)),
        (Runner::Darkosen,"SNES Hacks","snes9x_libretro.so")=>Some(("SNES Hacks",false,false)),
        (Runner::Darkosen,"PSP","ppsspp_libretro.so")=>Some(("PSP",false,true)),
        (Runner::Darkosen,"Dreamcast","flycast_libretro.so")=>Some(("Dreamcast",false,true)),
        (Runner::Darkosen32,"PS1","pcsx_rearmed_rumble_libretro.so")=>Some(("PS1",true,false)),
        (Runner::Darkosen32,"Nintendo 64","parallel_n64_libretro.so")=>Some(("Nintendo 64",true,true)),
        _=>None,
    }
}

#[test]
fn sete_rotas_preservam_nucleo_arquitetura_e_video_quando_necessario(){
    for (runner,platform,core,armhf,gpu) in [
        (Runner::Darkosen,"SNES","snes9x",false,false),
        (Runner::Darkosen,"Super Famicom","snes9x",false,false),
        (Runner::Darkosen,"SNES Hacks","snes9x",false,false),
        (Runner::Darkosen32,"PS1","pcsx_rearmed_rumble",true,false),
        (Runner::Darkosen32,"Nintendo 64","parallel_n64",true,true),
        (Runner::Darkosen,"PSP","ppsspp",false,true),
        (Runner::Darkosen,"Dreamcast","flycast",false,true),
    ] {
        assert_eq!(remaining_pause_target(&runner,platform,&format!("{core}_libretro.so")),Some((platform,armhf,gpu)));
    }
    assert!(remaining_pause_target(&Runner::Darkosen,"Nintendo 64","parallel_n64_libretro.so").is_none());
    assert!(remaining_pause_target(&Runner::Darkosen,"SNES","snes9x2010_libretro.so").is_none());
}
