#[path="wifi_persistence.inc"]
mod persistence;

use std::{io::Write, process::{Command, Stdio}, sync::mpsc, time::{Duration, Instant}};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State { Unavailable, NoAdapter, Off, Blocked, On, Connected(String) }
impl State {
    pub fn label(&self) -> &'static str {
        match self { Self::Unavailable=>"Indisponível", Self::NoAdapter=>"Sem adaptador", Self::Off=>"Desligado",
            Self::Blocked=>"Bloqueado", Self::On=>"Ligado", Self::Connected(_)=>"Conectado" }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {pub ssid:String, pub bssid:String, pub signal:u8, pub security:String}
impl Network {
    pub fn open(&self)->bool {self.security.is_empty() || self.security=="--"}
    pub fn personal(&self)->bool {
        !self.security.contains("802.1X") && !self.security.contains("EAP") &&
            (self.security.contains("WPA2") || self.security.contains("WPA3"))
    }
}
fn fields(line:&str) -> Vec<String> {
    let mut result=vec![String::new()];
    let mut escaped=false;
    for ch in line.chars() {
        if escaped { result.last_mut().unwrap().push(ch); escaped=false; }
        else if ch=='\\' { escaped=true; }
        else if ch==':' { result.push(String::new()); }
        else {result.last_mut().unwrap().push(ch);}
    }
    if escaped {result.last_mut().unwrap().push('\\');}
    result
}
fn parse_networks(text:&str) -> Vec<Network> {
    let mut result:Vec<Network>=text.lines().filter_map(|line| {
        let [ssid,bssid,signal,security]:[String;4]=fields(line).try_into().ok()?;
        if ssid.is_empty() || ssid=="--" || ssid.chars().any(char::is_control)
            || bssid.split(':').count()!=6
            || !bssid.split(':').all(|v|v.len()==2 && v.bytes().all(|b|b.is_ascii_hexdigit())) {return None;}
        let signal=signal.parse::<u8>().ok()?.min(100);
        Some(Network{ssid,bssid,signal,security})
    }).collect();
    result.sort_by(|a,b| b.signal.cmp(&a.signal).then(a.ssid.cmp(&b.ssid)));
    let mut seen=std::collections::HashSet::new();
    result.retain(|n|seen.insert((n.ssid.clone(),n.security.clone())));
    result.truncate(64);
    result
}
#[derive(Clone)]
struct Nm(&'static str);
impl Nm {
    fn call(&self, time:&str, args:&[&str], secret:Option<&[u8]>) -> Result<String, &'static str> {
        let mut child=Command::new(self.0)
            .env("LC_ALL","C").args(["--wait",time,"--terse","--colors","no"]).args(args)
            .stdin(if secret.is_some(){Stdio::piped()}else{Stdio::null()})
            .stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_|"NetworkManager indisponível")?;
        if let Some(data)=secret {
            let input=child.stdin.take().and_then(|mut p|p.write_all(data).ok());
            if input.is_none() {let _=child.kill();let _=child.wait();return Err("Não foi possível enviar a senha");}
        }
        let out=child.wait_with_output().map_err(|_|"NetworkManager não respondeu")?;
        if !out.status.success() {return Err(match out.status.code(){
            Some(3)=>"Tempo de conexão esgotado", Some(8)=>"NetworkManager indisponível",
            _=>"Operação recusada. Confira a senha ou as permissões",
        });}
        let mut output=String::from_utf8_lossy(&out.stdout).into_owned();
        // Strip terminal controls while preserving line separators.
        output.retain(|ch|ch=='\n' || !ch.is_control());
        Ok(output)
    }
    fn state(&self)->State {
        let Ok(radios)=self.call("4",&["-f","WIFI-HW,WIFI","radio"],None) else {return State::Unavailable;};
        let Ok(devices)=self.call("4",&["-f","TYPE,STATE","device","status"],None) else {return State::Unavailable;};
        if !devices.lines().any(|l|fields(l).first().is_some_and(|s|s=="wifi")) {
            return State::NoAdapter;
        }
        match radios.trim() {
            "disabled:enabled" | "disabled:disabled"=>return State::Blocked,
            "enabled:disabled"=>return State::Off,
            "enabled:enabled"=>{},
            _=>return State::Unavailable,
        }
        if let Ok(aps)=self.call("4",&["-f","IN-USE,SSID","device","wifi","list","--rescan","no"],None) {
            for line in aps.lines() {
                let p=fields(line);
                if p.len()==2 && p[0]=="*" { return State::Connected(p[1].clone()); }
            }
        }
        if devices.lines().any(|l|l=="wifi:connected"){State::Connected(String::new())}else{State::On}
    }
    fn networks(&self)->Result<Vec<Network>,&'static str> {
        self.call("12",&["-f","SSID,BSSID,SIGNAL,SECURITY","device","wifi","list","--rescan","yes"],None)
            .map(|text|parse_networks(&text))
    }
    fn connect(&self,n:&Network,mut password:Vec<u8>,remember:bool)->Result<(),&'static str> {
        let result=self.activate(n,&password,remember,persistence::remember);
        for byte in &mut password {unsafe{std::ptr::write_volatile(byte,0);}}
        result
    }
    fn activate(&self,n:&Network,password:&[u8],remember:bool,
                persist:impl FnOnce(&str,&[u8])->Result<(),&'static str>)->Result<(),&'static str> {
        if !n.open() {
            if !n.personal() {return Err("Esta segurança Wi-Fi não é suportada");}
            if password.is_empty() {
                if remember {return Err("Digite a senha para lembrar esta rede");}
                return self.call("30",&["device","wifi","connect",&n.bssid],None).map(|_|());
            }
            if !valid_pass(password) {return Err("Use de 8 a 63 caracteres ou 64 dígitos hexadecimais");}
        } else if !password.is_empty() {
            return Err("Rede aberta não precisa de senha");
        }
        let id=std::fs::read_to_string("/proc/sys/kernel/random/uuid").map_err(|_|"Perfil temporário indisponível")?;
        let id=id.trim();
        let name=if remember {format!("Felivium Wi-Fi: {}",n.ssid)} else {"Felivium (sessão)".to_owned()};
        let mut add=vec!["connection","add","save","no","type","wifi","ifname","*",
            "ssid",&n.ssid,"con-name",&name,"connection.uuid",id,"connection.autoconnect","no"];
        if !n.open(){
            let key=if n.security.contains("WPA3") && !n.security.contains("WPA2") {"sae"} else {"wpa-psk"};
            add.extend(["wifi-sec.key-mgmt",key,"wifi-sec.psk-flags","2"]);
        }
        self.call("5",&add,None)?;
        let mut up=vec!["connection","up","uuid",id,"ap",&n.bssid];
        let mut secret=Vec::new();
        if !n.open(){
            secret.extend_from_slice(b"802-11-wireless-security.psk:");
            secret.extend_from_slice(password);
            secret.push(b'\n');
            up.extend(["passwd-file","/dev/stdin"]);
        }
        let result=self.call("30",&up,(!secret.is_empty()).then_some(&secret[..]));
        for byte in &mut secret {unsafe{std::ptr::write_volatile(byte,0);}}
        if let Err(e)=result {
            let _=self.call("5",&["connection","delete","uuid",id],None);
            return Err(e);
        }
        if remember {persist(id,password)?;}
        Ok(())
    }

}
pub fn valid_pass(pass:&[u8])->bool {
    (8..=63).contains(&pass.len()) && pass.iter().all(|b|(32..=126).contains(b))
        || pass.len()==64 && pass.iter().all(|b|b.is_ascii_hexdigit())
}
pub enum Action {Status, Scan, Toggle(bool), Connect(Network, Vec<u8>, bool)}
pub struct Wifi {
    pub state:State, pub networks:Vec<Network>, pub notice:Option<&'static str>,
    active: bool, backend:Nm, pending:Option<mpsc::Receiver<Reply>>, checked:Option<Instant>,
}
struct Reply {state:State, networks:Option<Vec<Network>>, notice:Option<&'static str>}
impl Default for Wifi {
    fn default()->Self {Self{state:State::Unavailable,networks:Vec::new(),notice:None,
        active:false,backend:Nm("/usr/bin/nmcli"),pending:None,checked:None}}
}
impl Wifi {
    pub fn system()->Self {Self{active:true,..Self::default()}}
    pub fn busy(&self)->bool {self.pending.is_some()}
    pub fn wait_ms(&self,visible:bool)->Option<u32> {
        if self.busy(){Some(80)}else if self.active && visible {Some(2500)}else{None}
    }
    pub fn request(&mut self, action:Action) {
        if !self.active || self.busy() {return;}
        let (send,receive)=mpsc::channel();
        let nm=self.backend.clone();
        self.notice=None;
        self.pending=Some(receive);
        std::thread::spawn(move || {
            let mut reply=Reply{state:State::Unavailable,networks:None,notice:None};
            match action {
                Action::Status=>{},
                Action::Scan=> match nm.networks() {
                    Ok(list)=>{if list.is_empty(){reply.notice=Some("Nenhuma rede encontrada");} reply.networks=Some(list);},
                    Err(e)=>{reply.notice=Some(e);reply.networks=Some(Vec::new());},
                },
                Action::Toggle(on)=>{
                    reply.notice=nm.call("6",&["radio","wifi",if on{"on"}else{"off"}],None).err();
                    reply.networks=Some(Vec::new());
                },
                Action::Connect(n,pass,remember)=>{
                    reply.notice=match nm.connect(&n,pass,remember) {
                        Ok(()) if remember=>Some("Rede lembrada. Reconexão automática ativada."),
                        Ok(())=>None,
                        Err(e)=>Some(e),
                    };
                }
            }
            reply.state=nm.state();
            let _=send.send(reply);
        });
    }
    pub fn tick(&mut self,now:Instant,visible:bool)->bool {
        if let Some(pending)=&self.pending {
            match pending.try_recv() {
                Ok(reply)=>{
                    self.pending=None; self.checked=Some(now); self.state=reply.state;
                    if let Some(networks)=reply.networks {self.networks=networks;}
                    if !matches!(self.state,State::On|State::Connected(_)){self.networks.clear();}
                    self.notice=reply.notice.or(self.notice); return true;
                }
                Err(mpsc::TryRecvError::Disconnected)=>{
                    self.pending=None;self.checked=Some(now);self.notice=Some("Falha no serviço de Wi-Fi");return true;
                }
                Err(mpsc::TryRecvError::Empty)=>return false,
            }
        }
        if visible && self.active && self.checked.is_none_or(|t|now.saturating_duration_since(t)>=Duration::from_secs(8)) {
            // Poll quietly; don't erase a visible connection error.
            let old=self.notice;
            self.request(Action::Status);
            self.notice=old;
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nmcli_password_is_only_on_stdin() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let root=std::env::temp_dir().join(format!("felivium-nmcli-fixture-{}",std::process::id()));
        fs::create_dir(&root).unwrap();
        let fixture=root.join("fake-nmcli");
        fs::write(&fixture,r#"#!/bin/sh
set -eu
shift 5
case "$1 $2" in
  "connection add") case "$*" in *"save no"*"psk-flags 2") exit 0;; esac;;
  "connection up")
      case "$*" in *"passwd-file /dev/stdin") ;; *) exit 5;; esac
      case "$*" in *"teste:12345"*) exit 6;; esac
      IFS= read -r senha
      test "$senha" = "802-11-wireless-security.psk:teste:12345"
      exit $?;;
esac
exit 7
"#).unwrap();
        fs::set_permissions(&fixture,fs::Permissions::from_mode(0o700)).unwrap();
        let path=fixture.to_str().unwrap().to_owned().leak();
        let backend=Nm(path);
        let network=Network{ssid:"Teste".into(),bssid:"AA:BB:CC:DD:EE:FF".into(),signal:90,security:"WPA2".into()};
        let result=backend.connect(&network,b"teste:12345".to_vec(),false);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(result,Ok(()));
    }
    #[test]
    fn keeps_session_temporary_until_successful_opt_in() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let root=std::env::temp_dir().join(format!("felivium-nmcli-remember-{}",std::process::id()));
        fs::create_dir(&root).unwrap();
        let fixture=root.join("fake-nmcli");
        fs::write(&fixture,r#"#!/bin/sh
set -eu
log="$0.log"
shift 5
printf '%s\n' "$1 $2" >> "$log"
case "$1 $2" in
  "connection add")
      case "$*" in *"save no"*"autoconnect no"*) :;; *) exit 1;; esac
      case "$*" in *"teste:12345"*) exit 1;; esac
      printf '%s\n' "$*" >> "$log"
      exit 0;;
  "connection up")
      if test -f "$0.reject"; then exit 2; fi
      case "$*" in
        *"passwd-file /dev/stdin")
          IFS= read -r password
          test "$password" = '802-11-wireless-security.psk:teste:12345';;
        *) exit 0;;
      esac
      ;;
  "connection delete") exit 0;;
  *) exit 1;;
esac
"#).unwrap();
        fs::set_permissions(&fixture,fs::Permissions::from_mode(0o700)).unwrap();
        let path=fixture.to_str().unwrap().to_owned().leak();
        let backend=Nm(path);
        let log=root.join("fake-nmcli.log");
        let n=Network{ssid:"Teste".into(),bssid:"AA:BB:CC:DD:EE:FF".into(),signal:90,security:"WPA2".into()};
        assert_eq!(backend.activate(&n,b"teste:12345",false,|_,_|panic!("sessão gravada")),Ok(()));
        fs::write(&log,"").unwrap();
        assert_eq!(backend.activate(&n,b"teste:12345",true,|uuid,pass|{
            let ordered=fs::read_to_string(&log).unwrap();
            assert!(ordered.ends_with("connection up\n"));
            assert!(ordered.contains(uuid));
            assert!(!ordered.contains("teste:12345"));
            assert_eq!(pass,b"teste:12345");
            Ok(())
        }),Ok(()));
        assert_eq!(backend.activate(&n,b"teste:12345",true,|_,_|Err("mock refused")),Err("mock refused"));
        assert!(!fs::read_to_string(&log).unwrap().contains("connection delete"));
        fs::write(root.join("fake-nmcli.reject"),"").unwrap();
        assert!(backend.activate(&n,b"teste:12345",true,|_,_|panic!("perfil inválido gravado")).is_err());
        assert!(fs::read_to_string(&log).unwrap().ends_with("connection delete\n"));
        fs::remove_file(root.join("fake-nmcli.reject")).unwrap();
        let open=Network{security:"--".into(),..n};
        assert_eq!(backend.activate(&open,b"",true,|_,pass|{assert!(pass.is_empty());Ok(())}),Ok(()));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn network_fields_and_sorting() {
        let text=r"Casa\:5G:11\:22\:33\:44\:55\:66:70:WPA2
Casa\:5G:22\:22\:33\:44\:55\:66:90:WPA2
Café\\WiFi:33\:22\:33\:44\:55\:66:80:--
Enterprise:44\:22\:33\:44\:55\:66:35:WPA2 802.1X
--:55\:22\:33\:44\:55\:66:99:WPA2";
        let entries=parse_networks(text);
        assert_eq!(entries.len(),3);
        assert_eq!(entries[0].ssid,"Casa:5G");
        assert_eq!(entries[0].signal,90);
        assert_eq!(entries[1].ssid,"Café\\WiFi");
        assert!(entries[1].open() && entries[0].personal() && !entries[2].personal());
        assert!(valid_pass(b"uma senha:valida"));
        assert!(!valid_pass(b"uma\nsenha") && !valid_pass(&[b'g';64]));
    }
}

