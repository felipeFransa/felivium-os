use sdl2::controller::Axis;
use super::*;

const CATEGORIES: [&str; 6] = ["Todos", "Favoritos", "PS1", "GBA", "SNES", "Ports"];
const MENU: [(&str, &str); 6] = [
    ("⌂", "Início"), ("▤", "Biblioteca"), ("▦", "Aplicativos"),
    ("↓", "Downloads"), ("⚙", "Configurações"), ("⏻", "Energia"),
];
const APPS: [(&str, &str, Tone); 6] = [
    ("Galeria", "▧", [63, 110, 160]), ("Música", "♫", [58, 124, 105]),
    ("Conquistas", "★", [115, 111, 70]), ("Felivium Store", "▦", [65, 100, 156]),
    ("Atualizações", "↓", [57, 117, 135]), ("Ferramentas", "⚙", [63, 104, 126]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Page { Home, Library, Details, Apps, Settings, Store, Gallery, Music, Achievements, Updates, Tools }

#[derive(Default)]
pub(super) struct Stick {
    x: i16,
    y: i16,
    held: bool,
    lt_held: bool,
    rt_held: bool,
    start_held: bool,
    select_held: bool,
    menu_chord: bool,
}

impl Stick {
    pub(super) fn menu_button(&mut self, button: Button, down: bool) -> Option<Keycode> {
        let was_held=if button==Button::Start {
            let previous=self.start_held;
            self.start_held=down;
            previous
        } else {
            let previous=self.select_held;
            self.select_held=down;
            previous
        };
        if down && self.start_held && self.select_held && !self.menu_chord {
            self.menu_chord=true;
            return Some(Keycode::M);
        }
        if !down {
            if self.menu_chord {
                if !self.start_held && !self.select_held {self.menu_chord=false;}
                return None;
            }
            if button==Button::Back && was_held {return Some(Keycode::F6);}
        }
        None
    }

    pub(super) fn update(&mut self, axis: Axis, value: i16) -> Option<Keycode> {
        match axis {
            Axis::LeftX => self.x = value,
            Axis::LeftY => self.y = value,
            Axis::TriggerLeft | Axis::TriggerRight => {
                let (held, key) = if axis==Axis::TriggerLeft {
                    (&mut self.lt_held, Keycode::Z)
                } else {
                    (&mut self.rt_held, Keycode::C)
                };
                if value<=7_000 { *held=false; }
                if *held || value<18_000 { return None; }
                *held=true;
                return Some(key);
            }
            _ => return None,
        }
        let x = self.x.unsigned_abs();
        let y = self.y.unsigned_abs();
        let magnitude = x.max(y);
        // Separate release and press thresholds prevent drift and boundary repeats.
        if self.held {
            if magnitude <= 8_000 { self.held = false; }
            return None;
        }
        if magnitude < 18_000 { return None; }
        self.held = true;
        Some(if x >= y {
            if self.x < 0 { Keycode::Left } else { Keycode::Right }
        } else if self.y < 0 {
            Keycode::Up
        } else {
            Keycode::Down
        })
    }
}

pub(super) struct Ui {
    sticks: HashMap<u32, Stick>,
    pub(super) page: Page,
    pub(super) home: Home,
    detail_from: Page,
    detail_id: usize,
    filter: usize,
    library_cursor: usize,
    app_cursor: usize,
    tools_cursor: usize,
    receive_wifi: Option<receive_wifi::View>,
    settings_from_tools: bool,
    media_files: Vec<PathBuf>,
    media_cursor: usize,
    gallery_full: bool,
    achievements: achievement_ui::View,
    music_request: Option<PathBuf>,
    pub(super) music_track: Option<PathBuf>,
    pub(super) music_paused:bool,
    pub(super) music_time:(u64,Option<u64>),
    repeat_track:bool,
    pub(super) music_status: Option<String>,
    favorites: Vec<bool>,
    filters: Vec<String>,
    pub(super) catalog: Catalog,
    launch_request: Option<usize>,
    update_confirm: Option<bool>,
    update_cursor: usize,
    maintenance: Option<Maintenance>,
    update_status: Option<String>,
    update_request: Option<bool>,
    pub(super) recent: Option<usize>,
    launch_error: Option<String>,
    menu_cursor: usize,
    menu_open: bool,
    menu_from: f32,
    menu_since: Instant,
    search: Option<String>,
    search_focus: bool,
    search_edit: Option<SearchEdit>,
    scan_focus: bool,
    scan_view: Option<ScanView>,
    notice: Option<&'static str>,
    system: system::System,
    power: Option<power::Power>,
    restart: bool,
    next_sound: Option<navigation_sound::Cue>,
}

impl Ui {
    pub(super) fn new() -> Self {
        Self::with_catalog(Catalog::demo())
    }

    pub(super) fn with_catalog(mut catalog: Catalog) -> Self {
        let recent=catalog.last_played();
        if let Some(id)=recent {catalog.prioritize(id);}
        let favorites=catalog.favorites();
        let filters=if catalog.imported {
            let mut platforms: std::collections::BTreeSet<_>=catalog.games.iter().filter(|g|g.in_library).map(|g|g.platform.clone()).collect();
            platforms.insert("Ports".to_string());
            ["Todos".to_string(),"Favoritos".to_string()].into_iter().chain(platforms).collect()
        } else { CATEGORIES.iter().map(|name|name.to_string()).collect() };
        Self { sticks: HashMap::new(), page: Page::Home, home: Home::new(), detail_from: Page::Home, detail_id: 0,
            filter: 0, library_cursor: 0, app_cursor: 0, tools_cursor:0, receive_wifi:None, settings_from_tools:false, media_files: Vec::new(), media_cursor:0,
            gallery_full:false, achievements:achievement_ui::View::default(), music_request:None, music_track:None, music_paused:false, music_time:(0,None), repeat_track:false, music_status:None, favorites, filters, catalog, recent, launch_request:None, update_confirm:None, update_cursor:0, maintenance:None, update_status:None, update_request:None, launch_error:None, menu_cursor: 0,
            menu_open: false, menu_from: 0.0, menu_since: Instant::now(), search: None, search_focus:false, search_edit:None, scan_focus:false, scan_view:None, notice: None, system: system::System::new(), power: None, restart: false, next_sound:None }
    }

    pub(super) fn preview(&mut self, mode: &str) {
        match mode {
            "--preview-library" => self.page = Page::Library,
            "--preview-library-rescan" => {
                self.page=Page::Library;
                self.system.theme=theme::Theme::Original;
                self.open_scan();
            },
            "--preview-library-search" => {
                self.page = Page::Library;
                self.open_search();
            },
            "--preview-library-gba" => { self.page = Page::Library; self.filter = self.filters.iter().position(|name|name=="GBA").unwrap_or(0); },
            "--preview-ports-original" => {
                self.page=Page::Library; self.system.theme=theme::Theme::Original;
                self.filter=self.filters.iter().position(|name|name=="Ports").unwrap_or(0);
            },
            "--preview-details" => self.details(self.catalog.home[0]),
            "--preview-pokemon-details" => self.details(*self.catalog.home.get(2).unwrap_or(&self.catalog.home[0])) ,
            "--preview-apps" => self.page = Page::Apps,
            "--preview-receber-wifi" => {
                self.page=Page::Tools;
                self.system.theme=theme::Theme::Original;
                self.receive_wifi=Some(receive_wifi::View::preview());
            },
            "--preview-ferramentas" => {
                self.page=Page::Tools;
                self.system.theme=theme::Theme::Original;
            },
            "--preview-atualizacoes" => self.page = Page::Updates,
            "--preview-manutencao" => {
                self.page=Page::Updates; self.update_cursor=2;
                self.system.theme=theme::Theme::Original;
                self.maintenance=Some(Maintenance::read());
            },
            "--preview-galeria" => self.open_media(Page::Gallery),
            "--preview-musica" => self.open_media(Page::Music),
            "--preview-conquistas" => self.page = Page::Achievements,
            "--preview-conquistas-firered" | "--preview-conquistas-leafgreen" => {
                self.page=Page::Achievements;
                self.achievements.key(Keycode::Right);
                if mode.ends_with("leafgreen"){self.achievements.key(Keycode::Right);}
                self.achievements.key(Keycode::Return);
            },
            "--preview-conquistas-zelda" => { self.page=Page::Achievements; self.achievements=achievement_ui::View::list(); },
            "--preview-menu" => self.toggle_menu(),
            "--preview-quick" => self.system.toggle_quick(),
            "--preview-wifi" => self.system.wifi.show(),
            "--preview-power" => self.power=Some(power::Power::new()),
            "--preview-power-confirm" => self.power=Some(power::Power::preview_confirm()),
            "--preview-recovery" => self.power=Some(power::Power::preview_recovery()),
            "--preview-settings" => self.page = Page::Settings,
            "--preview-armazenamento" | "--preview-controle-original" => {
                self.page=Page::Settings;
                self.system.theme=theme::Theme::Original;
                let storage=mode=="--preview-armazenamento";
                for _ in 0..if storage{6}else{4}{self.system.settings_key(Keycode::Down);}
                if !storage{self.system.settings_key(Keycode::Return);}
            },

            "--preview-sobre" => {self.page=Page::Settings;for _ in 0..7{self.system.settings_key(Keycode::Down);}},
            "--preview-tema-original" | "--preview-tema-grafite" => {
                self.page=Page::Settings;
                self.system.theme=if mode.ends_with("original"){theme::Theme::Original}else{theme::Theme::Grafite};
                for k in [Keycode::Return,Keycode::Down] {self.system.settings_key(k);}
            },
            "--preview-settings-fps" => {
                self.page=Page::Settings;
                for k in [Keycode::Down,Keycode::Down,Keycode::Return,Keycode::Down] {self.system.settings_key(k);}
            },
            "--preview-store" => self.page = Page::Store,
            _ => {}
        }
    }

    pub(super) fn take_update(&mut self)->Option<bool>{self.update_request.take()}
    pub(super) fn show_update_status(&mut self, value:String){self.update_status=Some(value);}
    pub(super) fn take_music_request(&mut self)->Option<PathBuf>{self.music_request.take()}
    fn track_index(&self)->Option<usize>{
        let path=self.music_track.as_ref()?;
        self.media_files.iter().position(|track|track==path)
    }
    fn adjacent_track(&mut self,next:bool) {
        let index=self.track_index().unwrap_or(self.media_cursor);
        let candidate=if next{index.checked_add(1)}else{index.checked_sub(1)};
        if let Some((i,path))=candidate.and_then(|i|self.media_files.get(i).map(|p|(i,p))){
            self.media_cursor=i;
            self.music_request=Some(path.clone());
        }
    }
    pub(super) fn end_music_view(&mut self){
        self.music_track=None;self.music_paused=false;self.music_time=(0,None);self.music_status=None;
    }
    pub(super) fn music_ended(&mut self) {
        if self.repeat_track {self.music_request=self.music_track.clone();}
        else {self.adjacent_track(true);}
        if self.music_request.is_none(){
            self.music_track=None;
            self.music_status=Some("Fim da fila".into());
        }
    }

    fn open_media(&mut self, page:Page){
        self.media_files=media_files(if page==Page::Gallery {"capturas"} else {"musicas"},
            if page==Page::Gallery {"png"} else {"audio"});
        if page==Page::Music{
            let demos=std::env::var_os("FELIVIUM_DEMO_MUSIC_DIR").filter(|p|!super::portable_runtime() && std::path::Path::new(p).is_absolute())
                .map(PathBuf::from).or_else(||super::portable_runtime().then(||PathBuf::from("/opt/felivium/musica-demo")));
            if let Some(demos)=demos{
                for name in ["Synth Wave.wav","Nova.wav","Space Synth Wave.wav"].into_iter().rev(){
                    let path=demos.join(name);
                    if std::fs::symlink_metadata(&path).is_ok_and(|f|f.is_file()){self.media_files.insert(0,path);}
                }
            }
        }
        self.media_cursor=0;
        self.gallery_full=false;
        self.page=page;
    }

    pub(super) fn navigation_sounds_enabled(&self)->bool {self.system.navigation_sounds}

    pub(super) fn take_navigation_sound(&mut self)->Option<navigation_sound::Cue> {
        self.next_sound.take().filter(|_|self.system.navigation_sounds)
    }

    pub(super) fn theme(&self)->theme::Theme {self.system.theme}
    pub(super) fn game_fps(&self)->bool {self.system.game_fps}
    pub(super) fn take_launch(&mut self)->Option<usize> {self.launch_request.take()}
    pub(super) fn take_restart(&mut self) -> bool {std::mem::take(&mut self.restart)}
    pub(super) fn reset_sticks(&mut self) {self.sticks.clear();}
    pub(super) fn show_portable_session_failure(&mut self, failed: bool) {
        if failed {self.launch_error=Some("O jogo encerrou com erro.".into());}
    }
    pub(super) fn finish_session(&mut self, id: usize, result: Result<(),String>) {
        match result {
            Ok(())=>{
                if self.catalog.can_resume(id) {
                    self.recent=Some(id);
                    self.catalog.prioritize(id);
                    self.home=Home::new();
                    if let Err(error)=self.catalog.remember(id) {
                        eprintln!("Felivium: não consegui gravar o último jogo: {error}");
                        self.notice=Some("Último jogo guardado só nesta sessão");
                    }
                }
                self.page=self.detail_from;
                self.launch_error=None;
            }
            Err(error)=>{self.launch_error=Some(error);}
        }
    }

    pub(super) fn verify_return(&self,id:usize) {
        assert_eq!(self.page,Page::Library);
        assert_eq!(self.visible_games()[self.library_cursor],id);
        assert!(self.launch_error.is_none());
    }

    fn visible_games(&self) -> Vec<usize> {
        let query = search_key(self.search.as_deref().unwrap_or("").trim());
        self.catalog.games.iter().enumerate().filter(|(i, g)| {
            g.in_library && (match self.filter { 0 => true, 1 => self.favorites[*i], k if self.catalog.imported=>self.filters[k]==g.platform, k => g.category() == k })
                && (query.is_empty() || search_key(&g.title).contains(&query))
        }).map(|(i, _)| i).collect()
    }

    fn game(&self) -> &Game {
        &self.catalog.games[self.detail_id]
    }

    fn details(&mut self, id: usize) {
        self.detail_from = self.page;
        self.detail_id = id;
        self.launch_error=None;
        self.page = Page::Details;
    }

    fn menu_fraction(&self, now: Instant) -> f32 {
        let linear = (now.duration_since(self.menu_since).as_secs_f32() / TRANSITION.as_secs_f32()).min(1.0);
        let eased = linear * linear * (3.0 - 2.0 * linear);
        let end = if self.menu_open { 1.0 } else { 0.0 };
        self.menu_from + (end - self.menu_from) * eased
    }

    fn toggle_menu(&mut self) {
        let now = Instant::now();
        self.menu_from = self.menu_fraction(now);
        self.menu_since = now;
        self.menu_open = !self.menu_open;
        if self.menu_open {
            self.menu_cursor = match self.page { Page::Home => 0, Page::Library | Page::Details => 1, Page::Apps | Page::Store | Page::Gallery | Page::Music | Page::Achievements | Page::Updates | Page::Tools => 2, Page::Settings => 4 };
        }
        self.notice = None;
    }

    pub(super) fn enable_shell_services(&mut self) {
        self.system.enable_local_services();
    }

    pub(super) fn shell_wait(&self, now: Instant) -> Option<u32> {
        self.system.quick.then(||self.system.telemetry.wait_ms(now))
            .into_iter().chain(self.system.battery.wait_ms(now))
            .chain(self.receive_wifi.as_ref().and_then(receive_wifi::View::wait_ms))
            .chain(self.system.audio_wait_ms(now,self.page==Page::Settings))
            .chain(self.system.wifi.backend.wait_ms(self.system.wifi_visible(self.page==Page::Settings))).min()
    }

    pub(super) fn refresh_shell(&mut self, now: Instant) -> bool {
        let wifi_receive_changed=self.receive_wifi.as_mut().is_some_and(receive_wifi::View::poll);
        let battery_changed=self.system.battery.refresh(now);
        let visible=self.system.wifi_visible(self.page==Page::Settings);
        let wifi_changed=self.system.wifi.backend.tick(now,visible);
        let audio_changed=self.system.refresh_visible_audio(now,self.page==Page::Settings);
        self.system.refresh_quick(now) || audio_changed || battery_changed || wifi_changed || wifi_receive_changed
    }

    pub(super) fn animating(&self, now: Instant) -> bool {
        self.system.animations && (
            (self.page == Page::Home && now.duration_since(self.home.since) < TRANSITION)
            || (self.menu_open || self.menu_from > 0.0) && now.duration_since(self.menu_since) < TRANSITION
            || self.system.quick && now.duration_since(self.system.quick_since) < TRANSITION
        )
    }

    fn switch_tab(&mut self, forward: bool) {
        const TABS: [Page;4] = [Page::Home,Page::Library,Page::Apps,Page::Settings];
        let Some(i)=TABS.iter().position(|page| *page==self.page) else {return;};
        self.page=TABS[(i + if forward {1} else {TABS.len()-1}) % TABS.len()];
        self.notice=None;
    }

    pub(super) fn handle(&mut self, event: Event) -> bool {
        if let Some(receive)=&mut self.receive_wifi {
            match event {
                Event::Quit{..}=>{self.receive_wifi=None;return false;},
                Event::ControllerButtonDown{button:Button::A,..}
                | Event::KeyDown{keycode:Some(Keycode::Return|Keycode::KpEnter),repeat:false,..}=>receive.approve(),
                Event::ControllerButtonDown{button:Button::B,..}
                | Event::KeyDown{keycode:Some(Keycode::Escape),repeat:false,..}=>{
                    if receive.back(){self.receive_wifi=None;self.sticks.clear();}
                }
                _=>{}
            }
            return true;
        }
        if self.system.controller_test_open() {
            if matches!(event,Event::Quit{..}) {return false;}
            if self.system.test_controller_event(&event) {
                // No diagnostic input leaks to tabs, app launch, or global shortcuts.
                self.sticks.clear();
                self.next_sound=Some(navigation_sound::Cue::Back);
            }
            return true;
        }
        let event = match event {
            Event::ControllerButtonDown {which,button,..} if matches!(button, Button::Start|Button::Back) => {
                let Some(action)=self.sticks.entry(which).or_default().menu_button(button,true) else {return true;};
                key(action)
            }
            Event::ControllerButtonUp {which,button,..} if matches!(button, Button::Start|Button::Back) => {
                let Some(action)=self.sticks.entry(which).or_default().menu_button(button,false) else {return true;};
                key(action)
            }
            Event::ControllerAxisMotion { which, axis, value, .. } => {
                let Some(mapped) = self.sticks.entry(which).or_default().update(axis, value) else {
                    return true;
                };
                if matches!(axis, Axis::TriggerLeft | Axis::TriggerRight)
                    && (self.page!=Page::Library || self.menu_open || self.system.quick || self.search_edit.is_some() || self.scan_view.is_some()) {
                    return true;
                }
                key(mapped)
            }
            Event::ControllerDeviceRemoved { which, .. } => {
                self.sticks.remove(&which);
                return true;
            }
            event => event,
        };
        let from_controller = matches!(event, Event::ControllerButtonDown { .. });
        let event = if let Event::ControllerButtonDown { button, .. } = event {
            let mapped = match button {
                Button::LeftShoulder => Keycode::PageUp,
                Button::RightShoulder => Keycode::PageDown,
                Button::DPadLeft => Keycode::Left,
                Button::DPadRight => Keycode::Right,
                Button::DPadUp => Keycode::Up,
                Button::DPadDown => Keycode::Down,
                Button::A => Keycode::Return,
                Button::B if self.page != Page::Home || self.menu_open || self.system.quick || self.power.is_some() || self.system.wifi.open => Keycode::Escape,
                Button::X if self.system.wifi.open => Keycode::Delete,
                Button::X if self.page == Page::Details => Keycode::F,
                Button::X if self.page == Page::Music => Keycode::R,
                _ => return true,
            };
            key(mapped)
        } else {
            event
        };
        self.next_sound=match &event {
            Event::KeyDown {keycode:Some(k),repeat:false,..}=>match *k {
                Keycode::Left | Keycode::Right | Keycode::Up | Keycode::Down | Keycode::PageUp | Keycode::PageDown
                    | Keycode::Q | Keycode::E | Keycode::Z | Keycode::C => Some(navigation_sound::Cue::Move),
                Keycode::Return | Keycode::KpEnter | Keycode::M | Keycode::Tab | Keycode::F6 =>
                    Some(navigation_sound::Cue::Confirm),
                Keycode::Escape => Some(navigation_sound::Cue::Back),
                _=>None,
            },
            _=>None,
        };
        if matches!(event, Event::Quit { .. }) { return false; }
        if self.system.wifi.open {
            match event {
                Event::TextInput { text,.. } => self.system.wifi.input(&text),
                Event::KeyDown {keycode:Some(Keycode::Delete),repeat:false,..}=>self.system.wifi.erase(),
                Event::KeyDown {keycode:Some(k),repeat:false,..}=>self.system.wifi.key(k),
                _=>{},
            }
            return true;
        }
        if let Some(power)=&mut self.power {
            if let Event::KeyDown { keycode: Some(k), repeat: false, .. }=event {
                match power.input(k) {
                    power::Outcome::Stay => {},
                    power::Outcome::Close => self.power=None,
                    power::Outcome::RestartLauncher => self.restart=true,
                    power::Outcome::OpenUpdates => {
                        self.power=None; self.update_confirm=None; self.update_status=None;
                        self.update_cursor=0;self.maintenance=None; self.page=Page::Updates;
                    },
                    power::Outcome::ExitToRecovery => {
                        crate::boot_recovery::request_exit();
                        return false;
                    },
                }
            }
            return true;
        }
        if self.system.quick {
            if let Event::KeyDown { keycode: Some(k), repeat: false, .. }=event {
                if k==Keycode::M {self.system.toggle_quick();self.toggle_menu();}
                else {self.system.quick_key(k);}
            }
            return true;
        }
        if !self.menu_open && self.page == Page::Store {
            if let Event::TextInput { text, .. } = &event { self.system.input(text); return true; }
        }
        if !self.menu_open && self.page == Page::Library {
            if let Event::TextInput { text, .. } = &event {
                if let Some(edit) = self.search_edit.as_mut() { edit.append(text); }
                return true;
            }
        }
        let Event::KeyDown { keycode: Some(k), repeat: false, .. } = event else { return true; };
        self.notice = None;
        if self.menu_open {
            match k {
                Keycode::Escape | Keycode::M | Keycode::Tab => self.toggle_menu(),
                Keycode::Up => self.menu_cursor = (self.menu_cursor + MENU.len() - 1) % MENU.len(),
                Keycode::Down => self.menu_cursor = (self.menu_cursor + 1) % MENU.len(),
                Keycode::Return | Keycode::KpEnter => {
                    match self.menu_cursor {
                        0 => { self.page = Page::Home; self.toggle_menu(); }
                        1 => { self.page = Page::Library; self.toggle_menu(); }
                        2 => { self.page = Page::Apps; self.toggle_menu(); }
                        3 => { self.page=Page::Store; self.toggle_menu(); }
                        4 => { self.page=Page::Settings; self.toggle_menu(); }
                        5 => { self.toggle_menu(); self.power=Some(power::Power::for_port(self.system.wifi.portable)); }
                        _ => {}
                    }
                }
                _ => {}
            }
            return true;
        }
        if self.page==Page::Library && self.scan_view.is_some() {
            self.review_scan(k);
            return true;
        }
        if self.page == Page::Library && self.search_edit.is_some() {
            self.search_key(k,from_controller);
            return true;
        }
        if matches!(k,Keycode::Q|Keycode::E|Keycode::PageUp|Keycode::PageDown)
            && (!(matches!(k,Keycode::Q|Keycode::E)) || !(self.page==Page::Store && self.system.search.is_some())) {
            self.switch_tab(matches!(k,Keycode::E|Keycode::PageDown));
            return true;
        }
        if k==Keycode::F6 {
            self.system.toggle_quick();
            return true;
        }
        if self.page==Page::Store && self.system.search.is_some() {
            self.notice=self.system.store_key(k);
            return true;
        }
        match k {
            Keycode::M | Keycode::Tab => { self.toggle_menu(); return true; }
            Keycode::F1 => { self.page = Page::Home; return true; }
            Keycode::F2 => { self.page = Page::Library; return true; }
            Keycode::F3 => { self.page = Page::Apps; return true; }
            Keycode::F4 => { self.page = Page::Settings; return true; }
            Keycode::F5 => { self.page = Page::Store; return true; }
            _ => {}
        }
        if self.page==Page::Settings && self.system.opens_power_menu(k) {
            self.power=Some(power::Power::for_port(self.system.wifi.portable));
            return true;
        }
        match self.page {
            Page::Home => match k {
                Keycode::Return | Keycode::KpEnter => {
                    let id=self.catalog.home[self.home.selected];
                    if self.recent==Some(id) {
                        self.detail_from=Page::Home;
                        self.launch_error=None;
                        self.launch_request=Some(id);
                    } else {
                        self.details(id);
                    }
                }
                _ => {
                    if matches!(k,Keycode::Left | Keycode::Right) {self.launch_error=None;}
                    return self.home.handle(key(k),self.catalog.home.len());
                }
            },
            Page::Library => match k {
                Keycode::Escape if self.search.is_some() => {
                    self.search = None;
                    self.search_focus = false;
                    self.library_cursor = 0;
                }
                Keycode::Escape => { self.search_focus = false; self.page = Page::Home; }
                Keycode::Z | Keycode::C => {
                    self.search_focus = false;
                    self.filter = (self.filter + if k == Keycode::C { 1 } else { self.filters.len()-1 }) % self.filters.len();
                    self.library_cursor = 0;
                }
                Keycode::Slash => self.open_search(),
                Keycode::Return | Keycode::KpEnter if self.search_focus && self.scan_focus => self.open_scan(),
                Keycode::Return | Keycode::KpEnter if self.search_focus => self.open_search(),
                Keycode::Up if self.library_cursor < 5 => self.search_focus = true,
                Keycode::Down if self.search_focus => self.search_focus = false,
                Keycode::Left if self.search_focus => self.scan_focus=false,
                Keycode::Right if self.search_focus => self.scan_focus=true,
                Keycode::Return | Keycode::KpEnter => {
                    if let Some(&id) = self.visible_games().get(self.library_cursor) { self.details(id); }
                }
                _ => self.move_library(k),
            },
            Page::Details => match k {
                Keycode::Escape => {
                    self.page = self.detail_from;
                    self.library_cursor = self.library_cursor.min(self.visible_games().len().saturating_sub(1));
                }
                Keycode::F => {
                    self.favorites[self.detail_id] = !self.favorites[self.detail_id];
                    self.notice=if self.catalog.save_favorites(&self.favorites).is_err() {Some("Favorito atualizado só nesta sessão")} else {None};
                }
                Keycode::G => self.notice = Some("Configuração ainda não disponível"),
                Keycode::Return | Keycode::KpEnter if self.game().is_configured() => {self.launch_error=None;self.launch_request=Some(self.detail_id);},
                Keycode::Return | Keycode::KpEnter => self.notice=Some("Emulador ainda não configurado"),
                _ => {}
            },
            Page::Apps => match k {
                Keycode::Escape => self.page = Page::Home,
                Keycode::Left => self.app_cursor = self.app_cursor.saturating_sub(1),
                Keycode::Right => self.app_cursor = (self.app_cursor+1).min(APPS.len()-1),
                Keycode::Down if self.app_cursor<4 =>
                    self.app_cursor=(self.app_cursor+4).min(APPS.len()-1),
                Keycode::Up if self.app_cursor>=4 => self.app_cursor-=4,
                Keycode::Return | Keycode::KpEnter => match self.app_cursor {
                    0=>self.open_media(Page::Gallery),
                    1=>self.open_media(Page::Music),
                    2=>{self.achievements=achievement_ui::View::default();self.page=Page::Achievements;},
                    3=>self.page=Page::Store,
                    4=>{self.update_confirm=None;self.update_status=None;self.update_cursor=0;self.maintenance=None;self.page=Page::Updates;},
                    5=>{self.tools_cursor=0;self.notice=None;self.page=Page::Tools;},
                    _=>{},
                }
                _ => {}
            },
            Page::Tools => match k {
                Keycode::Escape=>{self.notice=None;self.page=Page::Apps;},
                Keycode::Up=>{self.tools_cursor=self.tools_cursor.saturating_sub(1);self.notice=None;},
                Keycode::Down=>{self.tools_cursor=(self.tools_cursor+1).min(5);self.notice=None;},
                Keycode::Return | Keycode::KpEnter=>match self.tools_cursor {
                    0=>if let Some(id)=self.recent.filter(|&id|self.catalog.can_resume(id)){
                        // Same normal launch/validation path as opening from the library.
                        self.details(id);
                        self.launch_request=Some(id);
                    }else{self.notice=Some("Nenhum jogo recente disponível");},
                    1..=3=>{
                        self.system.select_settings_section([4,1,6][self.tools_cursor-1]);
                        self.settings_from_tools=true;
                        self.page=Page::Settings;
                    },
                    5=>{self.receive_wifi=Some(receive_wifi::View::open());},
                    _=>{
                        self.update_confirm=None;self.update_status=None;self.update_cursor=2;
                        self.maintenance=Some(Maintenance::read());
                        self.page=Page::Updates;
                    },
                },
                _=>{},
            },
            Page::Updates => match k {
                Keycode::Escape if self.update_confirm.is_some()=>self.update_confirm=None,
                Keycode::Escape if self.maintenance.is_some()=>self.maintenance=None,
                Keycode::Escape=>self.page=Page::Apps,
                Keycode::Up if self.update_confirm.is_none() && self.maintenance.is_none()=>self.update_cursor=(self.update_cursor+2)%3,
                Keycode::Down if self.update_confirm.is_none() && self.maintenance.is_none()=>self.update_cursor=(self.update_cursor+1)%3,
                Keycode::Return | Keycode::KpEnter if self.update_confirm.is_some()=>self.update_request=self.update_confirm.take(),
                Keycode::Return | Keycode::KpEnter if self.maintenance.is_some()=>{
                    self.maintenance=Some(Maintenance::read());
                }
                Keycode::Return | Keycode::KpEnter=>{
                    self.update_status=None;
                    if self.update_cursor==2 {self.maintenance=Some(Maintenance::read());}
                    else if super::portable_runtime() {self.update_confirm=Some(self.update_cursor==1);}
                    else {self.update_status=Some("Disponível apenas no portátil.".into());}
                }
                _=>{}
            },
            Page::Music => match k {
                Keycode::Escape=>self.page=Page::Apps,
                Keycode::Left=>self.adjacent_track(false),
                Keycode::Right=>self.adjacent_track(true),
                Keycode::Up=>self.media_cursor=self.media_cursor.saturating_sub(1),
                Keycode::Down=>self.media_cursor=(self.media_cursor+1).min(self.media_files.len().saturating_sub(1)),
                Keycode::R=>self.repeat_track=!self.repeat_track,
                Keycode::Return|Keycode::KpEnter=>self.music_request=self.media_files.get(self.media_cursor).cloned(),
                _=>{},
            },
            Page::Gallery => match k {
                Keycode::Escape if self.gallery_full=>self.gallery_full=false,
                Keycode::Escape=>self.page=Page::Apps,
                Keycode::Left|Keycode::Up=>self.media_cursor=self.media_cursor.saturating_sub(1),
                Keycode::Right|Keycode::Down=>self.media_cursor=(self.media_cursor+1).min(self.media_files.len().saturating_sub(1)),
                Keycode::Return|Keycode::KpEnter if !self.media_files.is_empty() && self.page==Page::Gallery =>
                    self.gallery_full=!self.gallery_full,
                _=>{},
            },
            Page::Achievements=>if !self.achievements.key(k) {self.page=Page::Apps;},
            Page::Settings if k==Keycode::Escape && !self.system.editing() =>
                self.page=if std::mem::take(&mut self.settings_from_tools){Page::Tools}else{Page::Home},
            Page::Settings => self.notice=self.system.settings_key(k),
            Page::Store if k==Keycode::Escape => self.page=Page::Apps,
            Page::Store => self.notice=self.system.store_key(k),
        }
        true
    }

    fn open_scan(&mut self) {
        self.scan_view=Some(ScanView {preview:Some(self.catalog.scan_library()),
            offset:0,confirm:false,added:None,sd2:false,sd2_error:None});
    }

    fn review_scan(&mut self,k:Keycode) {
        let Some(view)=self.scan_view.as_mut() else{return;};
        let count=view.preview.as_ref().map_or(0,|p|p.len());
        match k {
            Keycode::Escape if view.confirm => view.confirm=false,
            Keycode::Escape => self.scan_view=None,
            Keycode::Left | Keycode::Right if !view.confirm && view.added.is_none() => {
                view.sd2=k==Keycode::Right;
                view.offset=0;
                let preview=if view.sd2 {self.catalog.preview_sd2()} else {Ok(self.catalog.scan_library())};
                (view.preview,view.sd2_error)=match preview {
                    Ok(p)=>(Some(p),None), Err(e)=>(None,Some(e)),
                };
            }
            Keycode::Up if !view.confirm => view.offset=view.offset.saturating_sub(1),
            Keycode::Down if !view.confirm => view.offset=(view.offset+1).min(count.saturating_sub(5)),
            Keycode::Return | Keycode::KpEnter if view.confirm => {
                if let Some(preview)=view.preview.take() {
                    let added=self.catalog.apply_library_scan(preview);
                    self.favorites.resize(self.catalog.games.len(),false);
                    if added>0 {
                        self.filter=0;
                        self.search=None;
                        self.search_focus=false;
                        self.library_cursor=self.catalog.games.len()-added;
                    }
                    view.confirm=false;
                    view.added=Some(added);
                }
            }
            Keycode::Return | Keycode::KpEnter if count>0 && !view.sd2 => view.confirm=true,
            _=>{}
        }
    }

    fn open_search(&mut self) {
        self.search_edit = Some(SearchEdit { text:self.search.clone().unwrap_or_default(), row:0, col:0 });
    }

    fn search_key(&mut self, k:Keycode, from_controller:bool) {
        let Some(edit)=self.search_edit.as_mut() else { return; };
        match k {
            Keycode::Escape => self.search_edit=None,
            Keycode::Backspace => { edit.text.pop(); }
            Keycode::Left => edit.col=edit.col.saturating_sub(1),
            Keycode::Right => edit.col=(edit.col+1).min(SEARCH_KEYS[edit.row].len()-1),
            Keycode::Up => edit.move_row(edit.row.saturating_sub(1)),
            Keycode::Down => edit.move_row((edit.row+1).min(SEARCH_KEYS.len()-1)),
            Keycode::Return | Keycode::KpEnter if !from_controller => self.apply_search(),
            Keycode::Return | Keycode::KpEnter => {
                match SEARCH_KEYS[edit.row][edit.col] {
                    "Buscar" => self.apply_search(),
                    "Apagar" => { edit.text.pop(); }
                    "Limpar" => edit.text.clear(),
                    "Espaço" => edit.append(" "),
                    ch => edit.append(ch),
                }
            }
            _ => {}
        }
    }

    fn apply_search(&mut self) {
        if let Some(edit)=self.search_edit.take() {
            let value=edit.text.trim();
            self.search=(!value.is_empty()).then(||value.to_owned());
            self.search_focus=false;
            self.library_cursor=0;
        }
    }

    fn move_library(&mut self, k: Keycode) {
        let last = self.visible_games().len().saturating_sub(1);
        self.library_cursor = match k {
            Keycode::Left => self.library_cursor.saturating_sub(1),
            Keycode::Right => (self.library_cursor+1).min(last),
            Keycode::Up if self.library_cursor >= 5 => self.library_cursor - 5,
            Keycode::Down if self.library_cursor + 5 <= last => self.library_cursor + 5,
            _ => self.library_cursor,
        };
    }
}

struct ScanView {
    preview:Option<crate::catalog::ScanResult>,
    sd2:bool,
    sd2_error:Option<&'static str>,
    offset:usize,
    confirm:bool,
    added:Option<usize>,
}

const SEARCH_KEYS:[&[&str];5]=[
    &["A","B","C","D","E","F","G","H","I","J"],
    &["K","L","M","N","O","P","Q","R","S","T"],
    &["U","V","W","X","Y","Z","0","1","2","3"],
    &["4","5","6","7","8","9","-","'","Espaço"],
    &["Apagar","Limpar","Buscar"],
];

struct SearchEdit { text:String, row:usize, col:usize }
impl SearchEdit {
    fn append(&mut self,text:&str) {
        for ch in text.chars().take(32-self.text.chars().count()) {
            if ch.is_alphanumeric() || matches!(ch,' ' | '-' | '\'' | '’') { self.text.push(ch); }
        }
    }
    fn move_row(&mut self,row:usize) {
        if self.row==row { return; }
        let from=SEARCH_KEYS[self.row].len()-1;
        let to=SEARCH_KEYS[row].len()-1;
        self.col=(self.col*to+from/2)/from;
        self.row=row;
    }
}

fn search_key(text:&str)->String {
    text.chars().flat_map(char::to_lowercase).filter_map(|ch| Some(match ch {
        'à'|'á'|'â'|'ã'|'ä' => 'a', 'è'|'é'|'ê'|'ë' => 'e',
        'ì'|'í'|'î'|'ï' => 'i', 'ò'|'ó'|'ô'|'õ'|'ö' => 'o',
        'ù'|'ú'|'û'|'ü' => 'u', 'ç' => 'c', 'ñ' => 'n',
        '\u{300}'..='\u{36f}' => return None, '’' => '\'', _ => ch,
    })).collect()
}

macro_rules! say {
    ($c:expr,$t:expr,$s:expr,$px:expr,$bold:expr,$x:expr,$y:expr,$align:expr,$color:expr) => {
        $t.ink($c, $s, $px, $bold, Point::new($x,$y), $align, $color)?
    };
}

#[path = "achievement_ui.rs"]
mod achievement_ui;
#[path="receive_wifi.rs"]
mod receive_wifi;
#[path = "system.rs"]
mod system;
#[path = "wifi_ui.rs"]
mod wifi_ui;
#[path = "power.rs"]
mod power;
pub(super) fn power_test() {power::test();}
pub(super) fn system_test() { system::test(); }

fn box_focus(c: &mut Canvas<Window>, x: i32, y: i32, w: u32, h: u32, selected: bool, fill: Color) -> Result<(), String> {
    if selected {
        rounded(c, x-3, y-3, w+6, h+6, 14, theme::palette().accent)?;
        rounded(c, x+1, y+1, w-2, h-2, 11, fill)?;
    } else {
        rounded(c, x, y, w, h, 11, fill)?;
    }
    Ok(())
}

fn brand(c: &mut Canvas<Window>, t: &mut Lettering, origin: i32) -> Result<(), String> {
    t.brand(c,origin,55)
}

fn foot(c: &mut Canvas<Window>, t: &mut Lettering, left: &str, right: &str) -> Result<(), String> {
    c.set_draw_color(theme::palette().line);
    c.draw_line(Point::new(48, 672), Point::new(976, 672))?;
    say!(c,t,left,19,false,46,709,0.0,MUTED);
    say!(c,t,right,19,false,977,709,1.0,MUTED);
    Ok(())
}

fn library(c: &mut Canvas<Window>, t: &mut Lettering, ui: &Ui) -> Result<(), String> {
    c.set_draw_color(theme::palette().background);
    c.clear();
    brand(c,t,46)?;
    say!(c,t,"Biblioteca",42,true,45,118,0.0,WHITE);
    let ids = ui.visible_games();
    let count = format!("{} {}", ids.len(), if ids.len()==1 { "jogo" } else { "jogos" });
    say!(c,t,&count,23,false,978,127,1.0,MUTED);
    let query=ui.search.as_deref().map(|q|format!("Buscar: {}",clip(q,19)))
        .unwrap_or_else(||"↑  Buscar jogo".to_owned());
    let search_selected=ui.search_focus && !ui.scan_focus;
    let scan_selected=ui.search_focus && ui.scan_focus;
    box_focus(c,349,95,278,52,search_selected,theme::palette().selected)?;
    say!(c,t,&clip(&query,23),20,true,363,121,0.0,if search_selected {theme::palette().accent} else {WHITE});
    box_focus(c,640,95,204,52,scan_selected,theme::palette().selected)?;
    say!(c,t,"Reexaminar",20,true,742,121,0.5,if scan_selected {theme::palette().accent} else {WHITE});
    let filter_start=ui.filter.saturating_sub(4).min(ui.filters.len().saturating_sub(6));
    for (slot,name) in ui.filters.iter().skip(filter_start).take(6).enumerate() {
        let i=slot+filter_start;
        let x = 102 + slot as i32*162;
        if i == ui.filter { rounded(c,x-68,165,136,47,10,theme::palette().selected)?; }
        say!(c,t,&clip(name,12),21,false,x,188,0.5,if i==ui.filter {theme::palette().accent} else {MUTED});
    }
    let first=(ui.library_cursor/10)*10;
    for (slot, id) in ids.iter().copied().skip(first).take(10).enumerate() {
        let cursor=first+slot;
        let game = &ui.catalog.games[id];
        let x = 48+(slot%5) as i32*188;
        let y = 237+(slot/5) as i32*202;
        box_focus(c,x,y,176,175,!ui.search_focus && ui.library_cursor==cursor,rgb(game.cover))?;
        let text = if ui.favorites[id] { format!("♥ {}", clip(&game.short,12)) } else {clip(&game.short,14)};
        let with_art=t.cover(c,ui.catalog.artwork(game),Rect::new(x+10,y+9,156,126))?;
        say!(c,t,&text,21,false,x+88,y+if with_art{153}else{87},0.5,WHITE);
    }
    if ids.is_empty() { say!(c,t,"Nenhum jogo nesta seleção",24,false,512,385,0.5,MUTED); }
    let right=if ui.search_focus { "← →  Escolher  ·  A  Abrir  ·  ↓ Jogos" } else if ui.search.is_some() {
        "A  Abrir  ·  B  Limpar busca"
    } else { "A  Abrir  ·  B  Voltar" };
    foot(c,t,"L2/LT · R2/RT  Categorias",right)?;
    if let Some(edit)=&ui.search_edit { search_dialog(c,t,edit)?; }
    if let Some(view)=&ui.scan_view { scan_dialog(c,t,view)?; }
    Ok(())
}

fn scan_dialog(c:&mut Canvas<Window>,t:&mut Lettering,view:&ScanView)->Result<(),String> {
    let p=theme::palette();
    rounded(c,52,87,920,582,19,p.background)?;
    rounded(c,57,92,910,572,15,p.selected)?;
    say!(c,t,"Reexaminar biblioteca",34,true,83,132,0.0,WHITE);
    if let Some(total)=view.added {
        let text=format!("{total} {} nesta sessão",if total==1 {"jogo incluído"} else {"jogos incluídos"});
        say!(c,t,&text,29,true,83,212,0.0,WHITE);
        say!(c,t,"O catálogo original e os saves não foram alterados.",22,false,83,260,0.0,WHITE);
        say!(c,t,"B  Voltar para a biblioteca",22,false,83,623,0.0,WHITE);
    } else if let Some(error)=view.sd2_error {
        say!(c,t,"Origem: SD2",23,true,83,187,0.0,p.accent);
        say!(c,t,error,23,false,83,270,0.0,WHITE);
        say!(c,t,"Nenhum cartão foi montado ou alterado pelo Felivium.",22,false,83,320,0.0,WHITE);
        say!(c,t,"← SD1  ·  → SD2 (conferir novamente)  ·  B Voltar",22,false,83,623,0.0,WHITE);
    } else if let Some(preview)=&view.preview {
        let source=if view.sd2 {"SD2"} else {"SD1"};
        let text=format!("{source}: {} {} em {} {}",preview.len(),if preview.len()==1 {"novo arquivo"}else{"novos arquivos"},
            preview.roots,if preview.roots==1 {"pasta"}else{"pastas"});
        say!(c,t,&text,23,true,83,187,0.0,WHITE);
        if view.confirm {
            say!(c,t,"Incluir estes arquivos nesta sessão?",30,true,83,267,0.0,WHITE);
            say!(c,t,"Não instala emuladores nem altera o catálogo ou saves.",22,false,83,320,0.0,WHITE);
            say!(c,t,"A  Confirmar inclusão  ·  B  Cancelar",22,false,83,623,0.0,WHITE);
        } else {
            for (i,(title,platform)) in preview.labels().skip(view.offset).take(5).enumerate() {
                let y=222+i as i32*60;
                rounded(c,83,y,858,51,8,p.background)?;
                say!(c,t,&clip(title,42),22,false,101,y+25,0.0,WHITE);
                say!(c,t,&clip(platform,17),18,false,922,y+25,1.0,p.accent);
            }
            if preview.len()==0 {
                say!(c,t,"Nenhuma ROM avulsa em uma rota já configurada.",22,false,83,290,0.0,WHITE);
            }
            let note=if view.sd2 {"Somente prévia: não inicia jogos nem altera saves."}
                else if preview.limited {"Prévia parcial: o limite de leitura foi atingido."}
                else {"Apenas ROMs avulsas; não lê arquivos compactados."};
            say!(c,t,note,20,false,83,558,0.0,WHITE);
            let hint=if view.sd2 || preview.len()==0 {"← SD1  ·  → SD2  ·  ↑ ↓ Ver lista  ·  B Voltar"}
                else {"← SD1  ·  → SD2  ·  ↑ ↓ Ver lista  ·  A Avançar  ·  B Voltar"};
            say!(c,t,hint,22,false,83,623,0.0,WHITE);
        }
    }
    Ok(())
}

fn search_dialog(c:&mut Canvas<Window>,t:&mut Lettering,edit:&SearchEdit)->Result<(),String> {
    let p=theme::palette();
    rounded(c,52,87,920,582,19,p.background)?;
    rounded(c,57,92,910,572,15,p.selected)?;
    say!(c,t,"Buscar na biblioteca",34,true,83,132,0.0,WHITE);
    rounded(c,82,164,860,57,9,p.background)?;
    say!(c,t,if edit.text.is_empty() {"Digite o nome do jogo"} else {&edit.text},
        25,true,102,192,0.0,if edit.text.is_empty(){MUTED}else{WHITE});
    for (row,keys) in SEARCH_KEYS.iter().enumerate() {
        let cell = 864 / keys.len() as i32;
        for (col,label) in keys.iter().enumerate() {
            let x=80+col as i32*cell;
            let y=245+row as i32*65;
            let selected=edit.row==row && edit.col==col;
            box_focus(c,x,y,(cell-7) as u32,53,selected,p.background)?;
            say!(c,t,label,if label.len()>2 {19}else{24},selected,
                x+(cell-7)/2,y+26,0.5,if selected {p.accent}else{WHITE});
        }
    }
    say!(c,t,"Direcional  Navegar  ·  A  Selecionar  ·  B  Cancelar",22,false,83,624,0.0,WHITE);
    Ok(())
}

fn details(c: &mut Canvas<Window>, t: &mut Lettering, ui: &Ui) -> Result<(), String> {
    let game = ui.game();
    let p=theme::palette();
    let tone = blend(game.cover,p.detail_top,p.detail_mix);
    for y in (0..SIZE.1).step_by(4) {
        c.set_draw_color(rgb(blend(tone,p.detail_bottom,y as f32 / SIZE.1 as f32)));
        c.fill_rect(Rect::new(0,y as i32,SIZE.0,4))?;
    }
    brand(c,t,46)?;
    say!(c,t,match ui.detail_from {Page::Home=>"‹ Início",Page::Tools=>"‹ Ferramentas",_=>"‹ Biblioteca"},22,false,45,111,0.0,MUTED);
    rounded(c,48,155,249,309,15,rgb(game.cover))?;
    if !t.cover(c,ui.catalog.artwork(game),Rect::new(60,166,225,287))? {
        say!(c,t,&clip(&game.short,15),27,true,172,309,0.5,WHITE);
    }
    say!(c,t,&clip(&game.title,27),42,true,329,209,0.0,WHITE);
    let metadata=if let Some(year)=game.year {format!("{} · {} · {year}",game.genre,game.platform)}
        else {format!("{} · {}",game.genre,game.platform)};
    say!(c,t,&clip(&metadata,49),23,false,330,263,0.0,MUTED);
    rounded(c,332,321,400,70,12,if game.is_configured(){PLAY_GREEN}else{theme::palette().selected})?;
    say!(c,t,if game.is_demo() {"▶ Jogar demo"} else if game.is_configured() {"▶ Jogar"} else {"Emulador pendente"},25,true,532,356,0.5,if game.is_configured(){PLAY_INK}else{WHITE});
    rounded(c,749,321,102,70,12,theme::palette().selected)?;
    rounded(c,873,321,102,70,12,theme::palette().selected)?;
    say!(c,t,if ui.favorites[ui.detail_id] {"♥ X"} else {"♡ X"},25,false,800,356,0.5,WHITE);
    say!(c,t,"⚙",25,false,924,356,0.5,WHITE);
    if let Some(message)=ui.launch_error.as_deref().or(ui.notice) {
        say!(c,t,&clip(message,53),20,false,330,433,0.0,MUTED);
    } else if let Some(description)=&game.description {
        let mut lines=vec![String::new()];
        for word in description.split_whitespace() {
            if lines.last().is_some_and(|s|s.chars().count()+word.chars().count()+1>58) && !lines.last().unwrap().is_empty() {
                if lines.len()==2 {lines[1]=format!("{}…",clip(&lines[1],57).trim_end_matches('…')); break;}
                lines.push(String::new());
            }
            let line=lines.last_mut().unwrap();
            if !line.is_empty() {line.push(' ');}
            line.push_str(&clip(word,58));
        }
        for (i,line) in lines.iter().enumerate() {
            say!(c,t,line,19,false,330,429+26*i as i32,0.0,MUTED);
        }
    } else {
        say!(c,t,"Sem sessões registradas",21,false,330,430,0.0,MUTED);
    }
    c.set_draw_color(theme::palette().line);
    c.draw_line(Point::new(48,500),Point::new(976,500))?;
    for (i, label) in ["Tempo jogado","Sessões","Conquistas"].iter().enumerate() {
        let x=46+i as i32*312;
        say!(c,t,label,21,false,x,551,0.0,MUTED);
        say!(c,t,"—",37,true,x,599,0.0,WHITE);
    }
    foot(c,t,"Informações do jogo","X  Favorito  ·  B  Voltar")
}

fn apps(c: &mut Canvas<Window>, t: &mut Lettering, ui: &Ui) -> Result<(), String> {
    c.set_draw_color(theme::palette().background);
    c.clear();
    brand(c,t,46)?;
    say!(c,t,"Aplicativos",42,true,45,119,0.0,WHITE);
    for (i, (name,icon,color)) in APPS.iter().enumerate() {
        let x = 48+(i%4) as i32*235;
        let y = 177+(i/4) as i32*226;
        if i==ui.app_cursor { box_focus(c,x,y,220,199,true,theme::palette().panel)?; }
        rounded(c,x+57,y+20,106,103,23,rgb(*color))?;
        if i==3 {t.mark(c,x+80,y+69,60,34)?;} else {say!(c,t,icon,40,false,x+110,y+68,0.5,WHITE);}
        say!(c,t,name,22,false,x+110,y+159,0.5,WHITE);
    }
    foot(c,t,ui.notice.unwrap_or("Mídia local e progresso"),"A  Selecionar  ·  B  Voltar")
}

fn tools_page(c:&mut Canvas<Window>,t:&mut Lettering,ui:&Ui)->Result<(),String>{
    c.set_draw_color(theme::palette().background);c.clear();
    brand(c,t,46)?;
    say!(c,t,"Ferramentas do sistema",42,true,45,119,0.0,WHITE);
    for (i,(label,description)) in [
        ("Continuar último jogo","Abre o último jogo disponível pelo Felivium, sem carregar estado à força."),
        ("Controles","Teste botões e analógicos sem mudar o mapeamento."),
        ("Internet","Veja a rede e abra os controles de Wi-Fi."),
        ("Armazenamento","Confira a capacidade e o espaço livre do cartão montado."),
        ("Manutenção","Verifique o pacote local sem instalar."),
        ("Receber por Wi-Fi","Receba arquivos do PC após confirmar o código."),
    ].into_iter().enumerate(){
        let y=180+i as i32*78;
        box_focus(c,48,y,928,67,ui.tools_cursor==i,theme::palette().panel)?;
        say!(c,t,label,22,true,69,y+19,0.0,WHITE);
        say!(c,t,description,17,false,69,y+47,0.0,MUTED);
    }
    foot(c,t,ui.notice.unwrap_or("Ferramentas locais"),"A  Abrir  ·  B  Voltar")
}

struct Maintenance {
    portable: bool,
    helper: bool,
    recovery: bool,
    package: crate::update_status::PackageState,
}
impl Maintenance {
    fn read() -> Self {
        let portable=super::portable_runtime();
        Self {
            portable,
            helper:portable && std::path::Path::new("/opt/felivium/atualizar.sh").is_file(),
            recovery:crate::boot_recovery::supervised() &&
                std::env::var("FELIVIUM_RECOVERY_INDEPENDENT").as_deref()==Ok("1"),
            package:crate::update_status::local_package_state(),
        }
    }
}
fn maintenance(c:&mut Canvas<Window>,t:&mut Lettering,diag:&Maintenance)->Result<(),String>{
    c.set_draw_color(theme::palette().background); c.clear();
    brand(c,t,46)?;
    say!(c,t,"Manutenção",42,true,45,118,0.0,WHITE);
    say!(c,t,"Verificações locais. Nenhuma alteração no sistema.",22,false,48,176,0.0,MUTED);
    let version=format!("Felivium {}",env!("CARGO_PKG_VERSION"));
    for (i,(label,value)) in [
        ("Versão em execução",version.as_str()),
        ("Ambiente",if diag.portable {"Portátil"} else {"Computador · simulação"}),
        ("Pacote no cartão",diag.package.label()),
        ("Atualizador",if diag.helper {"Presente; instalação verifica as permissões"} else {"Não disponível nesta sessão"}),
        ("Recuperação",if diag.recovery {"Energia › Recuperação › Abrir recuperação Felivium"} else {"Use Atualizações para restaurar o launcher anterior"}),
    ].into_iter().enumerate(){
        let y=221+i as i32*79;
        box_focus(c,48,y,928,69,false,theme::palette().panel)?;
        say!(c,t,label,19,true,70,y+19,0.0,MUTED);
        say!(c,t,value,24,true,70,y+47,0.0,WHITE);
    }
    foot(c,t,"Somente diagnóstico local","A  Verificar novamente  ·  B  Voltar")
}

fn updates(c:&mut Canvas<Window>,t:&mut Lettering,ui:&Ui)->Result<(),String>{
    if let Some(diag)=&ui.maintenance {return maintenance(c,t,diag);}
    c.set_draw_color(theme::palette().background); c.clear();
    brand(c,t,46)?;
    say!(c,t,"Atualizações",42,true,45,119,0.0,WHITE);
    say!(c,t,"Jogos, capas e saves não são alterados.",23,false,48,187,0.0,WHITE);
    for (i,label) in ["Instalar atualização do cartão","Restaurar launcher anterior","Manutenção · diagnóstico local"].into_iter().enumerate(){
        let y=245+i as i32*92;
        box_focus(c,48,y,928,74,ui.update_cursor==i,theme::palette().panel)?;
        say!(c,t,label,26,true,70,y+36,0.0,WHITE);
    }
    if let Some(undo)=ui.update_confirm{
        let question=if undo{"Restaurar a versão anterior do launcher?"}else{"Instalar o pacote local e reiniciar o launcher?"};
        say!(c,t,question,22,true,48,551,0.0,WHITE);
        return foot(c,t,"Confirme para continuar","A  Confirmar  ·  B  Cancelar");
    }
    if let Some(status)=&ui.update_status {say!(c,t,status.as_str(),21,false,48,551,0.0,WHITE);}
    foot(c,t,"Pacote local assinado","A  Selecionar  ·  B  Voltar")
}

fn media_files(dir:&str,ext:&str)->Vec<PathBuf>{
    let Some(dir)=super::media_dir(dir) else{return Vec::new();};
    let Ok(entries)=std::fs::read_dir(dir) else{return Vec::new();};
    let mut files:Vec<_>=entries.take(4000).flatten().filter_map(|entry|{
        if !entry.file_type().ok()?.is_file(){return None;}
        let path=entry.path();
        if !path.extension().and_then(|x|x.to_str()).is_some_and(|x| if ext=="audio" {
            (media_music::MP3_ENABLED && x.eq_ignore_ascii_case("mp3")) || x.eq_ignore_ascii_case("wav")
        } else {x.eq_ignore_ascii_case(ext)}){return None;}
        let modified=entry.metadata().ok().and_then(|m|m.modified().ok());
        Some((modified,path))
    }).collect();
    if ext=="png"{files.sort_unstable_by(|a,b|b.cmp(a));}
    else {files.sort_unstable_by(|a,b|a.1.cmp(&b.1));}
    files.into_iter().map(|entry|entry.1).collect()
}

fn media_name(path:&std::path::Path)->String{
    clip(&path.file_stem().map(|s|s.to_string_lossy().chars().filter(|c|!c.is_control()).collect::<String>()).unwrap_or_default(),37)
}

fn media(c:&mut Canvas<Window>,t:&mut Lettering,ui:&Ui)->Result<(),String>{
    c.set_draw_color(theme::palette().background); c.clear(); brand(c,t,46)?;
    let page=ui.page;
    if page==Page::Music {return music_page(c,t,ui);}
    let (title,sub)=match page{
        Page::Gallery=>("Galeria","Capturas de jogo"),
        Page::Music=>("Música","MP3 e WAV locais"),
        _=>("Conquistas","Piloto offline · The Minish Cap"),
    };
    say!(c,t,title,44,true,48,126,0.0,WHITE);
    say!(c,t,sub,22,false,48,182,0.0,MUTED);
    if ui.media_files.is_empty() {
        say!(c,t,if page==Page::Gallery{"Ainda não há capturas"}else{"Ainda não há faixas"},29,true,48,288,0.0,WHITE);
        say!(c,t,if page==Page::Gallery{"No jogo, abra o menu de pausa e selecione Capturar tela."}
            else{"Copie MP3 ou WAV PCM para a pasta de músicas do Felivium."},21,false,48,340,0.0,MUTED);
    } else if page==Page::Gallery{
        if ui.gallery_full {
            let path=&ui.media_files[ui.media_cursor];
            if !t.capture(c,path,Rect::new(48,220,928,448))? {
                say!(c,t,"Não consegui abrir este PNG.",22,false,48,290,0.0,MUTED);
            }
        } else {
            let start=(ui.media_cursor/3)*3;
            for (i,path) in ui.media_files.iter().enumerate().skip(start).take(3){
                let x=48+(i-start) as i32*312;
                box_focus(c,x,251,304,320,i==ui.media_cursor,theme::palette().panel)?;
                let _=t.capture(c,path,Rect::new(x+9,269,286,212))?;
                say!(c,t,&clip(&media_name(path),22),17,false,x+15,521,0.0,WHITE);
            }
        }
    } else {
        let start=(ui.media_cursor/5)*5;
        for (i,path) in ui.media_files.iter().enumerate().skip(start).take(5){
            let y=228+(i-start) as i32*74;
            box_focus(c,48,y,928,60,i==ui.media_cursor,theme::palette().panel)?;
            say!(c,t,&media_name(path),22,i==ui.media_cursor,74,y+30,0.0,WHITE);
        }
    }
    foot(c,t,if page==Page::Gallery{"Capturas locais"}else{ui.music_status.as_deref().unwrap_or("Reprodução local · MP3 e WAV")},
        if page==Page::Gallery && ui.gallery_full {"A  Miniaturas · B  Voltar"}else if page==Page::Gallery{"A  Ampliar · B  Voltar"}else{"A  Tocar/Pausar · B  Voltar"})
}

fn demo_artist(path:&std::path::Path)->Option<&'static str>{
    let demo=if super::portable_runtime(){PathBuf::from("/opt/felivium/musica-demo")}
        else {std::env::var_os("FELIVIUM_DEMO_MUSIC_DIR").map(PathBuf::from)?};
    if path.parent()!=Some(demo.as_path()){return None;}
    match path.file_stem()?.to_str()?{
        "Synth Wave"|"Space Synth Wave"=>Some("Pro Sensory"),
        "Nova"=>Some("SpringySpringo"),
        _=>None,
    }
}
fn transport_icon(c:&mut Canvas<Window>,x:i32,y:i32,next:bool)->Result<(),String>{
    // Draw the skip glyph, without shoulder-button labels or font fallback.
    c.set_draw_color(WHITE);
    for dy in -11_i32..=11 {
        let w=21-dy.abs()*20/11;
        let (lo,hi)=if next{(x-10,x-10+w)}else{(x+10-w,x+10)};
        c.draw_line(Point::new(lo,y+dy),Point::new(hi,y+dy))?;
    }
    c.fill_rect(Rect::new(if next{x+13}else{x-15},y-12,4,25))?;
    Ok(())
}
fn music_page(c:&mut Canvas<Window>,t:&mut Lettering,ui:&Ui)->Result<(),String>{
    let p=theme::palette();
    say!(c,t,"Música",44,true,48,126,0.0,WHITE);
    let count=format!("BIBLIOTECA LOCAL  ·  {} {}",ui.media_files.len(),if ui.media_files.len()==1{"FAIXA"}else{"FAIXAS"});
    say!(c,t,&count,16,true,976,128,1.0,MUTED);
    rounded(c,48,171,474,497,20,p.panel)?;
    rounded(c,540,171,436,497,20,p.panel)?;
    let selected=ui.media_files.get(ui.media_cursor);
    let playing=ui.music_track.is_some();
    let track=ui.music_track.as_ref().or(selected);
    let idle=track.is_none();
    let title=track.map_or_else(||"Nenhuma faixa".into(),|p|clip(&media_name(p),19));
    let state=if playing && !ui.music_paused {"TOCANDO AGORA"}else if ui.music_paused {"EM PAUSA"}else{"MÚSICA LOCAL"};
    say!(c,t,state,15,true,77,207,0.0,p.accent);
    say!(c,t,if media_music::MP3_ENABLED {"MP3 / WAV"}else{"WAV PCM"},14,true,491,207,1.0,MUTED);
    rounded(c,239,233,92,92,16,p.selected)?;
    say!(c,t,"♫",47,true,285,279,0.5,p.accent);
    say!(c,t,&title,34,true,285,364,0.5,WHITE);
    say!(c,t,if idle {"Copie WAV em felivium/musicas"}else{track.and_then(|x|demo_artist(x)).unwrap_or("Arquivo local")},20,false,285,401,0.5,MUTED);
    let (now,total)=ui.music_time;
    let fmt=|ms:u64|format!("{}:{:02}",ms/60000,ms/1000%60);
    rounded(c,80,430,410,6,3,p.line)?;
    if let Some(total)=total.filter(|v|*v>0){
        let w=(410*now.min(total)/total) as u32;
        if w>=7{rounded(c,80,430,w,6,3,PLAY_GREEN)?;}
        rounded(c,(80+w as i32-5).clamp(78,484),427,12,12,6,PLAY_GREEN)?;
    }
    say!(c,t,&fmt(now),16,false,80,451,0.0,MUTED);
    say!(c,t,&total.map(fmt).unwrap_or_else(||"—".into()),16,false,490,451,1.0,MUTED);
    transport_icon(c,178,514,false)?;
    transport_icon(c,392,514,true)?;
    rounded(c,239,468,92,92,46,WHITE)?;
    if playing && !ui.music_paused {
        rounded(c,275,500,7,28,3,PLAY_INK)?;
        rounded(c,288,500,7,28,3,PLAY_INK)?;
    }else{
        c.set_draw_color(PLAY_INK);
        for dy in -14_i32..=14{
            c.draw_line(Point::new(277,514+dy),Point::new(277+22-dy.abs()*21/14,514+dy))?;
        }
    }
    rounded(c,174,592,222,42,20,if ui.repeat_track{p.primary_fill}else{p.selected})?;
    say!(c,t,if ui.repeat_track{"↻  Repetir faixa"}else{"↻  Repetição desligada"},16,ui.repeat_track,285,613,0.5,if ui.repeat_track{p.primary_text}else{WHITE});
    say!(c,t,"Fila",32,true,571,217,0.0,WHITE);
    c.set_draw_color(p.line);c.draw_line(Point::new(570,249),Point::new(945,249))?;
    let start=ui.media_cursor/3*3;
    for (i,path) in ui.media_files.iter().enumerate().skip(start).take(3){
        let y=270+(i-start) as i32*103;
        let focused=i==ui.media_cursor;let active=ui.music_track.as_ref()==Some(path);
        box_focus(c,561,y,394,85,focused,if active{p.selected}else{p.panel})?;
        say!(c,t,&format!("{:02}",i+1),15,true,579,y+40,0.0,if active{PLAY_GREEN}else{MUTED});
        say!(c,t,&clip(&media_name(path),24),22,focused,620,y+28,0.0,WHITE);
        say!(c,t,demo_artist(path).unwrap_or("Arquivo local"),17,false,620,y+59,0.0,if active{PLAY_GREEN}else{MUTED});
    }
    if idle {say!(c,t,"A fila está vazia.",21,false,570,294,0.0,MUTED);}
    say!(c,t,ui.music_status.as_deref().unwrap_or("↑ ↓  Escolher faixa"),17,false,571,623,0.0,MUTED);
    foot(c,t,"← →  Trocar faixa  ·  ↑ ↓  Percorrer lista","A  Tocar/Pausar  ·  X  Repetir  ·  B  Voltar")
}

fn menu(c: &mut Canvas<Window>, t: &mut Lettering, ui: &Ui, now: Instant) -> Result<(), String> {
    let fraction=if ui.system.animations {ui.menu_fraction(now)} else if ui.menu_open {1.0} else {0.0};
    if fraction <= 0.0 { return Ok(()); }
    c.set_blend_mode(BlendMode::Blend);
    c.set_draw_color(Color::RGBA(0,0,0,(170.0*fraction) as u8));
    c.fill_rect(None)?;
    c.set_blend_mode(BlendMode::None);
    let x = (-425.0 * (1.0-fraction)).round() as i32;
    rounded(c,x,0,425,SIZE.1,13,theme::palette().panel)?;
    brand(c,t,x+46)?;
    for (i,(icon,title)) in MENU.iter().enumerate() {
        let y = 120+i as i32*76;
        if i==ui.menu_cursor { rounded(c,x+20,y,385,62,10,theme::palette().selected)?; }
        let icon_color = if i==ui.menu_cursor { theme::palette().accent } else { MUTED };
        if i == MENU.len()-1 {
            c.set_draw_color(icon_color);
            let center = Point::new(x+55,y+33);
            let points: Vec<Point> = (0..=20).map(|step| {
                let theta = (step as f32 * 14.0 - 50.0).to_radians();
                Point::new(center.x + (10.0 * theta.cos()).round() as i32, center.y + (10.0 * theta.sin()).round() as i32)
            }).collect();
            c.draw_lines(points.as_slice())?;
            c.draw_line(Point::new(center.x,center.y-13),Point::new(center.x,center.y-2))?;
        } else {
            say!(c,t,icon,24,false,x+55,y+30,0.5,icon_color);
        }
        say!(c,t,title,25,i==ui.menu_cursor,x+98,y+30,0.0,WHITE);
    }
    say!(c,t,ui.notice.unwrap_or(concat!("Felivium OS · v",env!("CARGO_PKG_VERSION"))),19,false,x+45,675,0.0,MUTED);
    say!(c,t,"↑ ↓ Navegar  ·  B Fechar",17,false,x+45,718,0.0,MUTED);
    Ok(())
}

pub(super) fn render(c: &mut Canvas<Window>, t: &mut Lettering, ui: &Ui, now: Instant) -> Result<(), String> {
    theme::scope(ui.theme(),||render_current(c,t,ui,now))
}

fn render_current(c:&mut Canvas<Window>,t:&mut Lettering,ui:&Ui,now:Instant)->Result<(),String>{
    if let Some(receive)=&ui.receive_wifi {receive.draw(c,t)?;c.present();return Ok(());}
    match ui.page {
        Page::Home => draw(c,t,&ui.home,&ui.catalog,ui.recent,ui.launch_error.as_deref().or(ui.notice),if ui.system.animations {now} else {now+TRANSITION})?,
        Page::Library => library(c,t,ui)?,
        Page::Details => details(c,t,ui)?,
        Page::Apps => apps(c,t,ui)?,
        Page::Tools => tools_page(c,t,ui)?,
        Page::Updates => updates(c,t,ui)?,
        Page::Gallery|Page::Music=>media(c,t,ui)?,
        Page::Achievements=>achievement_ui::render(c,t,&ui.achievements)?,
        Page::Settings => system::settings(c,t,&ui.system,ui.notice)?,
        Page::Store => system::store(c,t,&ui.system,ui.notice)?,
    }
    let battery_y=match ui.page { Page::Settings=>32, Page::Store=>29, _=>55 };
    say!(c,t,&ui.system.battery.reading.summary(),18,true,975,battery_y,1.0,MUTED);
    if let Some(power)=&ui.power { power.draw(c,t)?; }
    else { menu(c,t,ui,now)?; }
    if ui.system.quick { system::quick(c,t,&ui.system,now)?; }
    if ui.system.wifi.open { ui.system.wifi.draw(c,t)?; }
    c.present();
    Ok(())
}

pub(super) fn flow_test() {
    controller_search_test();
    controller_scan_test();
    let mut settings = Ui::new();
    settings.handle(key(Keycode::F4));
    for _ in 0..5 { settings.handle(key(Keycode::Down)); }
    settings.handle(key(Keycode::Right));
    for _ in 0..3 { settings.handle(key(Keycode::Down)); }
    settings.handle(key(Keycode::Return));
    assert!(settings.power.is_some());
    settings.handle(key(Keycode::Escape));
    assert!(settings.power.is_none());
    assert_eq!(settings.page,Page::Settings);

    let mut ui=Ui::new();
    assert!(ui.handle(key(Keycode::M)));
    assert!(ui.menu_open);
    assert!(ui.handle(key(Keycode::Down)));
    assert!(ui.handle(key(Keycode::Return)));
    assert_eq!(ui.page,Page::Library);
    assert!(!ui.menu_open);
    assert_eq!(ui.visible_games().len(),10);
    ui.handle(key(Keycode::Return));
    assert_eq!(ui.page,Page::Details);
    assert_eq!(ui.game().title,"Stardew Valley");
    ui.handle(key(Keycode::F));
    ui.handle(key(Keycode::Escape));
    ui.handle(key(Keycode::C));
    assert_eq!(ui.visible_games(),vec![0]);
    ui.handle(key(Keycode::Z));
    ui.handle(key(Keycode::Slash));
    ui.handle(Event::TextInput { timestamp:0, window_id:0, text:"chrono".into() });
    ui.handle(key(Keycode::Return));
    assert_eq!(ui.visible_games(),vec![9]);
    ui.handle(key(Keycode::Escape));
    ui.handle(key(Keycode::F3));
    assert_eq!(ui.page,Page::Apps);
    for (i,page) in [Page::Gallery,Page::Music,Page::Achievements,Page::Store].into_iter().enumerate(){
        if i>0 {ui.handle(key(Keycode::Right));}
        ui.handle(key(Keycode::Return));assert_eq!(ui.page,page);
        ui.handle(key(Keycode::Escape));assert_eq!(ui.page,Page::Apps);
    }
    ui.handle(key(Keycode::Escape));assert_eq!(ui.page,Page::Home);
    ui.handle(key(Keycode::F4));
    assert_eq!(ui.page,Page::Settings);
    ui.handle(key(Keycode::F6));
    assert!(ui.system.quick);
    ui.handle(key(Keycode::Escape));
    assert!(!ui.system.quick);
    assert_eq!(ui.page,Page::Settings);
    ui.handle(key(Keycode::F5));
    assert_eq!(ui.page,Page::Store);
    ui.handle(key(Keycode::F1));
    ui.handle(key(Keycode::Q));
    assert_eq!(ui.page,Page::Settings);
    ui.handle(Event::ControllerButtonDown {timestamp:0,which:0,button:Button::RightShoulder});
    assert_eq!(ui.page,Page::Home);
    ui.handle(Event::ControllerButtonDown {timestamp:0,which:0,button:Button::RightShoulder});
    assert_eq!(ui.page,Page::Library);
    ui.handle(key(Keycode::E));
    assert_eq!(ui.page,Page::Apps);
    ui.handle(key(Keycode::Q));
    assert_eq!(ui.page,Page::Library);
    ui.handle(Event::ControllerButtonDown {timestamp:0,which:0,button:Button::LeftShoulder});
    assert_eq!(ui.page,Page::Home);

    let pad = |button| Event::ControllerButtonDown {timestamp:0,which:0,button};
    assert!(ui.handle(pad(Button::B))); // Evita sair do launcher sem querer no portátil.
    ui.handle(pad(Button::DPadRight));
    assert_eq!(ui.home.selected,1);
    ui.handle(pad(Button::A));
    assert_eq!(ui.page,Page::Details);
    assert_eq!(ui.game().title,"Sonic");
    ui.handle(pad(Button::X));
    assert!(ui.favorites[ui.detail_id]);
    ui.handle(pad(Button::B));
    assert_eq!(ui.page,Page::Home);
    let release=|button| Event::ControllerButtonUp {timestamp:0,which:0,button};
    ui.handle(pad(Button::Guide));
    assert!(!ui.menu_open);
    ui.handle(pad(Button::Start));
    assert!(!ui.menu_open);
    ui.handle(pad(Button::Back));
    assert!(ui.menu_open);
    ui.handle(pad(Button::Start));
    assert!(ui.menu_open);
    ui.handle(release(Button::Start));
    ui.handle(release(Button::Back));
    assert!(!ui.system.quick);
    ui.handle(pad(Button::Back));
    ui.handle(pad(Button::Start));
    assert!(!ui.menu_open);
    ui.handle(release(Button::Back));
    ui.handle(release(Button::Start));
    ui.handle(pad(Button::Start));
    ui.handle(pad(Button::Back));
    ui.handle(release(Button::Back));
    ui.handle(release(Button::Start));
    assert!(ui.menu_open);
    ui.handle(pad(Button::DPadDown));
    ui.handle(pad(Button::A));
    assert_eq!(ui.page,Page::Library);
    assert!(!ui.menu_open);
    let axis = |axis, value| Event::ControllerAxisMotion { timestamp: 0, which: 0, axis, value };
    ui.handle(axis(Axis::TriggerRight, 0));
    ui.handle(axis(Axis::TriggerRight, 22_000));
    assert_eq!(ui.filter,1);
    ui.handle(axis(Axis::TriggerRight, 28_000));
    assert_eq!(ui.filter,1);
    ui.handle(axis(Axis::TriggerRight, 0));
    ui.handle(axis(Axis::TriggerRight, 22_000));
    assert_eq!(ui.filter,2);
    ui.handle(axis(Axis::TriggerLeft, i16::MAX));
    assert_eq!(ui.filter,1);
    ui.handle(axis(Axis::TriggerLeft, 0));
    ui.handle(axis(Axis::TriggerLeft, i16::MAX));
    assert_eq!(ui.filter,0);
    ui.handle(axis(Axis::TriggerLeft, 0));
    ui.handle(pad(Button::Y));
    assert_eq!(ui.filter,0);
    ui.handle(pad(Button::Back));
    assert!(!ui.system.quick);
    ui.handle(release(Button::Back));
    assert!(ui.system.quick);
    ui.handle(pad(Button::B));
    assert!(!ui.system.quick);
    assert_eq!(ui.page,Page::Library);
    ui.handle(pad(Button::B));
    ui.handle(axis(Axis::TriggerLeft, i16::MAX));
    assert_eq!(ui.page,Page::Home);
    assert_eq!(ui.filter,0);
}

pub(super) fn stick_test() {
    let mut ui = Ui::new();
    let axis = |axis, value| Event::ControllerAxisMotion { timestamp: 0, which: 1, axis, value };
    ui.handle(axis(Axis::LeftX, 5_000));
    assert_eq!(ui.home.selected, 0);
    ui.handle(axis(Axis::LeftX, 24_000));
    assert_eq!(ui.home.selected, 1);
    ui.handle(axis(Axis::LeftX, 30_000));
    assert_eq!(ui.home.selected, 1);
    ui.handle(axis(Axis::LeftX, 10_000));
    ui.handle(axis(Axis::LeftX, 23_000));
    assert_eq!(ui.home.selected, 1);
    ui.handle(axis(Axis::LeftX, 0));
    ui.handle(axis(Axis::LeftX, i16::MIN));
    assert_eq!(ui.home.selected, 0);
    ui.handle(axis(Axis::LeftX, 0));
    ui.handle(key(Keycode::F2));
    ui.handle(axis(Axis::LeftY, 22_000));
    assert_eq!(ui.library_cursor, 5);
    ui.handle(axis(Axis::LeftY, 0));
    ui.handle(axis(Axis::LeftY, -22_000));
    assert_eq!(ui.library_cursor, 0);
    ui.handle(axis(Axis::RightX, 27_000));
    assert_eq!(ui.library_cursor, 0);
    ui.handle(Event::ControllerDeviceRemoved { timestamp: 0, which: 1 });
    assert!(!ui.sticks.contains_key(&1));
}

pub(super) fn launch_test()->(Ui,usize) {
    let mut ui=Ui::new();
    ui.handle(key(Keycode::F2));
    ui.handle(key(Keycode::Right));
    let expected=ui.visible_games()[ui.library_cursor];
    assert_eq!(ui.catalog.games[expected].title,"Tekken 3");
    ui.handle(key(Keycode::Return));
    ui.handle(key(Keycode::Return));
    let id=ui.take_launch().expect("Jogar deve disparar uma sessão");
    assert_eq!(id,expected);
    (ui,id)
}


pub(super) fn recent_test(c: &mut Canvas<Window>, t: &mut Lettering) -> Result<(),String> {
    let dir=std::env::temp_dir().join(format!("felivium-history-test-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let io_err=|e:std::io::Error|e.to_string();
    std::fs::create_dir(&dir).map_err(io_err)?;
    let result=(|| -> Result<(),String> {
        let file=dir.join("catalogo.json");
        let mut fixture: serde_json::Value=serde_json::from_str(include_str!("../assets/catalogo-demo.json")).unwrap();
        // This catalog points only at temporary test files, not the user's ROMs or saves.
        std::fs::write(dir.join("stub"),[]).map_err(io_err)?;
        for n in [0,1] {
            fixture["games"][n]["launch"]=serde_json::json!({"kind":"retroarch","rom":"stub","core":"stub"});
        }
        std::fs::write(&file,fixture.to_string()).map_err(io_err)?;
        let mut ui=Ui::with_catalog(Catalog::load(Some(&file))?);
        assert_eq!(ui.recent,None);
        ui.favorites[0]=true;
        ui.catalog.save_favorites(&ui.favorites).map_err(io_err)?;
        ui.finish_session(1,Ok(()));
        ui.finish_session(0,Err("deliberate error".into()));
        let mut restarted=Ui::with_catalog(Catalog::load(Some(&file))?);
        assert_eq!(restarted.recent,Some(1));
        assert!(restarted.favorites[0]);
        assert!(!restarted.favorites[1]);
        assert_eq!(restarted.catalog.home[0],1);
        assert!(restarted.launch_error.is_none());
        restarted.show_portable_session_failure(true);
        assert_eq!(restarted.launch_error.as_deref(),Some("O jogo encerrou com erro."));
        render(c,t,&restarted,Instant::now())?;
        restarted.handle(Event::ControllerButtonDown {timestamp:0,which:1,button:Button::A});
        assert_eq!(restarted.take_launch(),Some(1));
        let history=file.with_extension("felivium-recentes.json");
        std::fs::write(history,"corrupt").map_err(io_err)?;
        assert_eq!(Catalog::load(Some(&file))?.last_played(),None);
        Ok(())
    })();
    let cleanup=std::fs::remove_dir_all(dir).map_err(io_err);
    result.and(cleanup)
}

#[test]
fn music_controller_dpad_queue_and_repeat(){
    let mut ui=Ui::new();
    ui.page=Page::Music;
    ui.media_files=["A.wav","B.wav","C.wav"].into_iter().map(PathBuf::from).collect();
    let send=|ui:&mut Ui,button|assert!(ui.handle(Event::ControllerButtonDown{timestamp:0,which:0,button}));
    send(&mut ui,Button::DPadDown);
    send(&mut ui,Button::A);
    assert_eq!(ui.take_music_request(),Some(PathBuf::from("B.wav")));
    ui.music_track=Some(PathBuf::from("B.wav"));
    send(&mut ui,Button::DPadLeft);
    assert_eq!(ui.take_music_request(),Some(PathBuf::from("A.wav")));
    send(&mut ui,Button::DPadRight);
    assert_eq!(ui.take_music_request(),Some(PathBuf::from("C.wav")));
    send(&mut ui,Button::X);
    ui.music_ended();
    assert_eq!(ui.take_music_request(),Some(PathBuf::from("B.wav")));
    send(&mut ui,Button::X);
    ui.music_ended();
    assert_eq!(ui.take_music_request(),Some(PathBuf::from("C.wav")));
    ui.music_track=Some(PathBuf::from("C.wav"));
    ui.music_ended();
    assert_eq!(ui.take_music_request(),None);
    assert_eq!(ui.music_status.as_deref(),Some("Fim da fila"));
    send(&mut ui,Button::B);assert_eq!(ui.page,Page::Apps);
}


#[test]
fn aplicativos_abrem_atualizacoes_sem_executar_no_pc(){
    let mut ui=Ui::new();
    ui.preview("--preview-apps");
    let dispatch=|ui:&mut Ui,k| {ui.handle(Event::KeyDown{timestamp:0,window_id:0,keycode:Some(k),
        scancode:None,keymod:sdl2::keyboard::Mod::NOMOD,repeat:false});};
    dispatch(&mut ui,Keycode::Down);
    dispatch(&mut ui,Keycode::Return);
    assert_eq!(ui.page,Page::Updates);
    dispatch(&mut ui,Keycode::Down);
    assert_eq!(ui.update_cursor,1);
    dispatch(&mut ui,Keycode::Return);
    assert_eq!(ui.take_update(),None);
    dispatch(&mut ui,Keycode::Down);
    assert_eq!(ui.update_cursor,2);
    dispatch(&mut ui,Keycode::Return);
    assert!(ui.maintenance.is_some());
    assert_eq!(ui.maintenance.as_ref().unwrap().package,crate::update_status::PackageState::Desktop);
    dispatch(&mut ui,Keycode::Return);
    assert!(ui.maintenance.is_some());
    assert_eq!(ui.take_update(),None);
    dispatch(&mut ui,Keycode::Escape);
    assert!(ui.maintenance.is_none());
    assert_eq!(ui.page,Page::Updates);
    dispatch(&mut ui,Keycode::Escape);
    assert_eq!(ui.page,Page::Apps);
    assert_eq!(ui.take_update(),None);
}

#[cfg_attr(test,test)]
fn controller_search_test() {
    let mut ui=Ui::new();
    let press=|u:&mut Ui,button| {
        assert!(u.handle(Event::ControllerButtonDown { timestamp:0, which:1, button }));
    };
    let choose=|u:&mut Ui, item:&str| {
        let (row,col)=SEARCH_KEYS.iter().enumerate().find_map(|(r,keys)|
            keys.iter().position(|key| *key==item).map(|c|(r,c))).unwrap();
        while u.search_edit.as_ref().unwrap().row<row { press(u,Button::DPadDown); }
        while u.search_edit.as_ref().unwrap().row>row { press(u,Button::DPadUp); }
        while u.search_edit.as_ref().unwrap().col<col { press(u,Button::DPadRight); }
        while u.search_edit.as_ref().unwrap().col>col { press(u,Button::DPadLeft); }
        press(u,Button::A);
    };
    press(&mut ui,Button::RightShoulder);
    assert_eq!(ui.page,Page::Library);
    press(&mut ui,Button::DPadUp);
    assert!(ui.search_focus);
    press(&mut ui,Button::A);
    assert!(ui.search_edit.is_some());
    for item in ["C","H","R","O","N","O","Espaço","Apagar","Buscar"] { choose(&mut ui,item); }
    assert_eq!(ui.search.as_deref(),Some("CHRONO"));
    assert_eq!(ui.visible_games(),vec![9]);
    press(&mut ui,Button::A);
    assert_eq!(ui.page,Page::Details);
    assert!(ui.game().title.contains("Chrono"));
    press(&mut ui,Button::B);
    press(&mut ui,Button::DPadUp);
    press(&mut ui,Button::A);
    choose(&mut ui,"Limpar");
    choose(&mut ui,"Z");
    press(&mut ui,Button::B);
    assert_eq!(ui.search.as_deref(),Some("CHRONO"));
    press(&mut ui,Button::B);
    assert!(ui.search.is_none());
    assert_eq!(ui.visible_games().len(),10);
    assert_eq!(search_key("Pokémon — João"), "pokemon — joao");
}

#[cfg_attr(test,test)]
fn controller_scan_test() {
    let root=std::env::temp_dir().join(format!("felivium-rescan-ui-{}",std::process::id()));
    std::fs::create_dir(&root).unwrap();
    std::fs::create_dir(root.join("nes")).unwrap();
    for entry in ["nes/base.nes","nes/novo.nes","core.so"] {
        std::fs::write(root.join(entry),b"fixture").unwrap();
    }
    let manifest=serde_json::json!({"home":["base"],"imported":true,"games":[{
        "id":"base","title":"Base","short":"Base","lines":["Base",""],
        "category":"other","platform":"NES","genre":"Aventura","year":1990,"cover":[3,2,1],
        "launch":{"kind":"retroarch","rom":"nes/base.nes","core":"core.so"}
    }]});
    let path=root.join("catalogo.json");
    std::fs::write(&path,manifest.to_string()).unwrap();
    let mut ui=Ui::with_catalog(Catalog::load(Some(&path)).unwrap());
    let press=|u:&mut Ui,button| {
        assert!(u.handle(Event::ControllerButtonDown { timestamp:0, which:1, button }));
    };
    press(&mut ui,Button::RightShoulder);
    press(&mut ui,Button::DPadUp);
    press(&mut ui,Button::DPadRight);
    press(&mut ui,Button::A);
    assert_eq!(ui.scan_view.as_ref().unwrap().preview.as_ref().unwrap().len(),1);
    assert_eq!(ui.catalog.games.len(),1);
    press(&mut ui,Button::DPadRight);
    assert!(ui.scan_view.as_ref().unwrap().sd2);
    press(&mut ui,Button::A);
    assert!(!ui.scan_view.as_ref().unwrap().confirm);
    assert_eq!(ui.catalog.games.len(),1);
    press(&mut ui,Button::DPadLeft);
    assert!(!ui.scan_view.as_ref().unwrap().sd2);
    press(&mut ui,Button::A);
    assert!(ui.scan_view.as_ref().unwrap().confirm);
    press(&mut ui,Button::B);
    assert_eq!(ui.catalog.games.len(),1);
    press(&mut ui,Button::A);
    press(&mut ui,Button::A);
    assert_eq!(ui.scan_view.as_ref().unwrap().added,Some(1));
    assert_eq!(std::fs::read_to_string(&path).unwrap(),manifest.to_string());
    press(&mut ui,Button::B);
    assert!(ui.scan_view.is_none());
    press(&mut ui,Button::A);
    assert_eq!(ui.page,Page::Details);
    assert_eq!(ui.game().title,"novo");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn ferramentas_nativas_funcionam_sem_configurar_o_resgate_legado(){
    let mut ui=Ui::new();
    ui.page=Page::Apps;
    ui.app_cursor=1;
    ui.handle(key(Keycode::Down));
    assert_eq!(ui.app_cursor,5);
    ui.handle(key(Keycode::Return));
    assert_eq!(ui.page,Page::Tools);
    ui.handle(key(Keycode::Return));
    assert_eq!(ui.take_launch(),None);
    for expected in [4,1,6]{
        ui.handle(key(Keycode::Down));
        ui.handle(key(Keycode::Return));
        assert_eq!(ui.page,Page::Settings);
        assert_eq!(ui.system.current_section(),expected);
        ui.handle(key(Keycode::Escape));
        assert_eq!(ui.page,Page::Tools);
    }
    ui.handle(key(Keycode::Down));
    ui.handle(key(Keycode::Return));
    assert_eq!(ui.page,Page::Updates);
    assert!(ui.maintenance.is_some());
    assert_eq!(ui.take_update(),None);
}
