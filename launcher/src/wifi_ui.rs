use super::*;
use shell_wifi::{Action, Network, State, Wifi};

const KEYS:&[u8]=b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";
const COLS:usize=12;
const REMEMBER:usize=KEYS.len();
const SUBMIT:usize=REMEMBER+1;
struct Password { network:Network, value:Vec<u8>, cell:usize, remember:bool }
impl Drop for Password {fn drop(&mut self){self.value.fill(0);}}

pub(super) struct WifiView {
    pub backend:Wifi,
    pub open:bool,
    pub portable:bool,
    cursor:usize,
    secret:Option<Password>,
    notice:Option<&'static str>,
}
impl Default for WifiView {
    fn default()->Self {Self{backend:Wifi::default(),open:false,portable:false,cursor:0,secret:None,notice:None}}
}
fn short(text:&str,limit:usize)->String {
    let mut run=text.chars();
    let mut result=run.by_ref().take(limit).collect::<String>();
    if run.next().is_some(){result.push('…');}
    result
}
impl WifiView {
    pub fn show(&mut self) {
        self.open=true;self.cursor=0;self.secret=None;self.notice=None;
        self.backend.request(Action::Status);
    }
    pub fn input(&mut self,text:&str) {
        if let Some(input)=&mut self.secret && !input.network.open() {
            for c in text.bytes().filter(|b|(32..=126).contains(b)) {
                if input.value.len()<64 {input.value.push(c);}
            }
        }
    }
    pub fn key(&mut self,k:Keycode) {
        if self.secret.is_some() {
            if k==Keycode::Escape {self.secret=None;self.notice=None;return;}
            let secret=self.secret.as_mut().unwrap();
            let yes=matches!(k,Keycode::Return|Keycode::KpEnter);
            match k {
                Keycode::Backspace=>{if let Some(tail)=secret.value.last_mut(){*tail=0;}secret.value.pop();}
                Keycode::Left if secret.cell<REMEMBER=>secret.cell=secret.cell.saturating_sub(1),
                Keycode::Right if secret.cell<REMEMBER=>secret.cell=(secret.cell+1).min(KEYS.len()-1),
                Keycode::Up=>secret.cell=match secret.cell {
                    SUBMIT=>REMEMBER, REMEMBER if !secret.network.open()=>KEYS.len()-1,
                    REMEMBER=>REMEMBER, cell=>cell.saturating_sub(COLS),
                },
                Keycode::Down=>secret.cell=match secret.cell {
                    REMEMBER|SUBMIT=>SUBMIT, cell if cell>=KEYS.len()-COLS=>REMEMBER, cell=>cell+COLS,
                },
                _ if yes && secret.cell==REMEMBER=>{secret.remember=!secret.remember;self.notice=None;}
                _ if yes && secret.cell<SUBMIT=>{
                    if secret.value.len()<64 {secret.value.push(KEYS[secret.cell]);}
                }
                _ if yes=>{
                    if self.backend.busy(){return;}
                    if secret.remember && !secret.network.open() && secret.value.is_empty() {
                        self.notice=Some("Digite a senha para lembrar a rede");return;
                    }
                    if !secret.value.is_empty() && !shell_wifi::valid_pass(&secret.value) {
                        self.notice=Some("Senha: 8 a 63 caracteres, ou 64 dígitos hexadecimais");return;
                    }
                    let mut entry=self.secret.take().unwrap();
                    self.backend.request(Action::Connect(entry.network.clone(),std::mem::take(&mut entry.value),entry.remember));
                    self.notice=None;
                }
                _=>{},
            }
            return;
        }
        let size=self.backend.networks.len()+2;
        self.cursor=self.cursor.min(size-1);
        match k {
            Keycode::Escape|Keycode::F6=>{self.open=false;self.notice=None;}
            Keycode::Up=>self.cursor=self.cursor.saturating_sub(1),
            Keycode::Down=>self.cursor=(self.cursor+1).min(size-1),
            Keycode::Return|Keycode::KpEnter if !self.backend.busy()=>{
                self.notice=None;
                match self.cursor {
                    0 if !self.portable=>self.notice=Some("O rádio não é alterado no PC."),
                    0=> match self.backend.state {
                        State::On|State::Connected(_)=>self.backend.request(Action::Toggle(false)),
                        State::Off=>self.backend.request(Action::Toggle(true)),
                        _=>self.notice=Some("Confira o adaptador ou ative o Wi-Fi no firmware."),
                    },
                    1 if matches!(self.backend.state,State::On|State::Connected(_))=>self.backend.request(Action::Scan),
                    1=>self.notice=Some("A busca precisa de Wi-Fi ligado e adaptador reconhecido."),
                    _ if !self.portable=>self.notice=Some("A conexão pelo Felivium só é habilitada no portátil."),
                    _=>{
                        let n=self.backend.networks[self.cursor-2].clone();
                        if n.open() || n.personal(){
                            let cell=if n.open(){REMEMBER}else{0};
                            self.secret=Some(Password{network:n,value:Vec::new(),cell,remember:false});
                        }
                        else {self.notice=Some("Tipo de segurança não suportado nesta versão.");}
                    }
                }
            }
            _=>{}
        }
    }
    pub fn erase(&mut self) {
        if self.secret.is_some(){self.key(Keycode::Backspace);}
    }
    pub fn draw(&self,c:&mut Canvas<Window>,t:&mut Lettering)->Result<(),String> {
        c.set_draw_color(theme::palette().background);c.clear();
        brand(c,t,32)?;
        say!(c,t,"Wi-Fi",42,true,36,108,0.0,WHITE);
        let label=match &self.backend.state {
            State::Connected(name) if !name.is_empty()=>format!("Conectado · {}",short(name,28)),
            s=>s.label().to_owned(),
        };
        say!(c,t,&label,22,true,981,108,1.0,theme::palette().accent);
        if let Some(secret)=&self.secret {
            let title=if secret.network.open() {"Rede aberta"} else {"Senha de"};
            say!(c,t,&format!("{title} {}",short(&secret.network.ssid,30)),27,true,46,174,0.0,WHITE);
            if !secret.network.open() {
            rounded(c,44,203,930,55,8,theme::palette().panel)?;
            let display=if secret.value.is_empty(){"Deixe em branco para tentar um perfil já salvo".to_string()}else{format!("{}  ({} caracteres)","•".repeat(secret.value.len().min(32)),secret.value.len())};
            say!(c,t,&display,21,false,64,231,0.0,MUTED);
            for (i,&ch) in KEYS.iter().enumerate() {
                let x=45+(i%COLS) as i32*78;let y=277+(i/COLS) as i32*43;
                box_focus(c,x,y,72,39,secret.cell==i,if secret.cell==i{theme::palette().selected}else{theme::palette().panel})?;
                let l=if ch==b' ' {"Espaço".to_string()} else {(ch as char).to_string()};
                say!(c,t,&l,20,true,x+36,y+20,0.5,WHITE);
            }
            }
            box_focus(c,44,633,380,48,secret.cell==REMEMBER,if secret.cell==REMEMBER{theme::palette().selected}else{theme::palette().panel})?;
            let remember=if secret.remember {"Lembrar esta rede: Sim"}else{"Lembrar esta rede: Não"};
            say!(c,t,remember,22,true,63,657,0.0,WHITE);
            box_focus(c,716,633,250,48,secret.cell==SUBMIT,if secret.cell==SUBMIT{theme::palette().selected}else{theme::palette().panel})?;
            say!(c,t,"Conectar",24,true,841,657,0.5,WHITE);
            if let Some(e)=self.notice {say!(c,t,e,18,false,45,700,0.0,theme::palette().accent);}
            say!(c,t,"A  Digitar / confirmar  ·  X  Apagar  ·  B  Cancelar",19,false,46,724,0.0,MUTED);
            return Ok(());
        }
        let action=match self.backend.state {State::On|State::Connected(_)=>"Desligar Wi-Fi", _=>"Ligar Wi-Fi"};
        let notice=if self.backend.busy(){Some("Aguarde…")}else{self.notice.or(self.backend.notice)};
        if let Some(msg)=notice {say!(c,t,msg,20,false,46,157,0.0,theme::palette().accent);}
        let total=self.backend.networks.len()+2;
        let cursor=self.cursor.min(total-1);
        let first=cursor.saturating_sub(7);
        for idx in first..total.min(first+8) {
            let y=194+(idx-first) as i32*59;
            let name=match idx {0=>action.to_string(),1=>"Buscar redes".to_string(),_=>short(&self.backend.networks[idx-2].ssid,32)};
            box_focus(c,44,y,933,50,idx==cursor,if idx==cursor{theme::palette().selected}else{theme::palette().panel})?;
            say!(c,t,&name,24,idx==cursor,65,y+25,0.0,WHITE);
            if let Some(n)=idx.checked_sub(2).and_then(|i|self.backend.networks.get(i)) {
                let security=short(if n.open(){"Aberta"}else{&n.security},18);
                say!(c,t,&format!("{security}  ·  {}%",n.signal),20,false,954,y+25,1.0,MUTED);
            }
        }
        foot(c,t,"Rede local, não é teste de internet","A  Selecionar  ·  B  Voltar")
    }
}

