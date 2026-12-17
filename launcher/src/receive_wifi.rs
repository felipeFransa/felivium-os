use super::*;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::Ipv4Addr,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
};

const HELPER:&str=include_str!("../assets/felivium-receber.py");
const INBOX:&str="/roms/felivium/recebidos";

#[derive(Debug,Eq,PartialEq)]
enum Status {
    Disabled(&'static str),
    Starting,
    Ready,
    Pair{ip:Ipv4Addr,code:String},
    Receiving,
    Rejected,
    Expired,
    Saved{name:String,size:u64},
    Failed,
}

pub(super) struct View {
    status:Status,
    address:Option<(Ipv4Addr,u16)>,
    child:Option<Child>,
    stdin:Option<ChildStdin>,
    message:Option<Receiver<String>>,
}

fn roms_mounted(data:&[u8])->bool {
    data.split(|b| *b==b'\n').any(|line| line.split(|b| *b==b' ').nth(4)==Some(b"/roms".as_slice()))
}

fn private_ip(value:&serde_json::Value)->Option<Ipv4Addr>{
    value.as_str()?.parse::<Ipv4Addr>().ok().filter(Ipv4Addr::is_private)
}

fn pair_code(raw:&str)->Option<String>{
    // Accept 16 hexadecimal digits, ungrouped or grouped with a space/dash.
    let digits:String=raw.chars().filter(|c| !matches!(*c,' '|'-')).collect();
    if digits.len()!=16 || !digits.bytes().all(|b| b.is_ascii_hexdigit()){return None;}
    Some(digits.to_ascii_uppercase().as_bytes().chunks(4)
        .map(|chunk|std::str::from_utf8(chunk).unwrap()).collect::<Vec<_>>().join("-"))
}

impl View {
    fn disabled(reason:&'static str)->Self{
        Self{status:Status::Disabled(reason),address:None,child:None,stdin:None,message:None}
    }

    pub(super) fn preview()->Self{
        let mut view=Self::disabled("Prévia");
        view.address=Some((Ipv4Addr::new(192,168,1,42),8743));
        view.status=Status::Pair{ip:Ipv4Addr::new(192,168,1,21),code:"1A2B-3C4D-5E6F-AABB".into()};
        view
    }

    pub(super) fn open()->Self {
        if !crate::portable_runtime(){return Self::disabled("Disponível só no portátil.");}
        if !std::fs::read("/proc/self/mountinfo").is_ok_and(|data|roms_mounted(&data)){
            return Self::disabled("O cartão de jogos não está montado em /roms.");
        }
        if !std::path::Path::new("/usr/bin/python3").is_file(){
            return Self::disabled("Recebedor Wi-Fi indisponível: Python não encontrado.");
        }
        let mut process=Command::new("/usr/bin/python3");
        process.args(["-I","-B","-c",HELPER,"--inbox",INBOX,"--cartao-felivium"]);
        Self::spawn(process).unwrap_or_else(|_|Self::disabled("Não foi possível iniciar o recebedor."))
    }

    fn spawn(mut process:Command)->std::io::Result<Self>{
        let mut child=process.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let input=child.stdin.take();
        let output=child.stdout.take().expect("stdout is piped");
        let (tx,rx)=mpsc::sync_channel(16);
        std::thread::spawn(move || {
            let mut stream=BufReader::new(output);
            loop {
                // Avoid trusting arbitrary output size or buffering the UI thread.
                let mut line=String::new();
                match stream.by_ref().take(4097).read_line(&mut line){
                    Ok(n) if n>0 && n<=4096 && line.ends_with('\n')=>{
                        if let Err(mpsc::TrySendError::Disconnected(_))=tx.try_send(line){break;}
                    },
                    _=>break,
                }
            }
        });
        Ok(Self{status:Status::Starting,address:None,child:Some(child),stdin:input,message:Some(rx)})
    }

    pub(super) fn wait_ms(&self)->Option<u32>{self.child.as_ref().map(|_|100)}

    pub(super) fn poll(&mut self)->bool {
        let mut changed=false;
        for _ in 0..17 {
            match self.message.as_ref().map(Receiver::try_recv){
                Some(Ok(line))=>changed|=self.event(&line),
                Some(Err(mpsc::TryRecvError::Empty))=>break,
                Some(Err(mpsc::TryRecvError::Disconnected))=>{
                    self.message=None;
                    break;
                }
                None=>break,
            }
        }
        let exited=self.child.as_mut().is_some_and(|child|child.try_wait().ok().flatten().is_some());
        if exited && self.message.is_none(){
            self.child=None;
            self.stdin=None;
            if !matches!(self.status,Status::Saved{..}|Status::Rejected|Status::Expired|Status::Failed){
                self.status=Status::Failed;
            }
            return true;
        }
        changed
    }

    fn event(&mut self,line:&str)->bool {
        let Ok(value)=serde_json::from_str::<serde_json::Value>(line) else {return false;};
        let tag=value.get("event").or_else(||value.get("type")).and_then(|v|v.as_str());
        match tag {
            Some("ready")=>{
                let Some(ip)=value.get("ip").or_else(||value.get("address")).and_then(private_ip) else {return false;};
                let Some(port)=value["port"].as_u64().and_then(|v|u16::try_from(v).ok()).filter(|p|*p!=0) else {return false;};
                self.address=Some((ip,port)); self.status=Status::Ready;
            }
            Some("pair") if self.address.is_some()=>{
                let Some(ip)=private_ip(&value["ip"]) else {return false;};
                let Some(code)=value["code"].as_str().and_then(pair_code) else {return false;};
                self.status=Status::Pair{ip,code};
            }
            Some("saved") if matches!(self.status,Status::Receiving|Status::Saved{..})=>{
                let Some(name)=value["name"].as_str() else {return false;};
                let Some(size)=value["size"].as_u64() else {return false;};
                self.status=Status::Saved{name:name.chars().filter(|c|!c.is_control()).take(44).collect(),size};
            }
            Some("rejected") if !matches!(self.status,Status::Saved{..})=>self.status=Status::Rejected,
            Some("expired") if !matches!(self.status,Status::Saved{..})=>self.status=Status::Expired,
            Some("error"|"failed")=>self.status=Status::Failed,
            _=>return false,
        }
        true
    }

    fn send(&mut self,command:&[u8])->bool{
        self.stdin.as_mut().is_some_and(|pipe|pipe.write_all(command).is_ok())
    }

    pub(super) fn approve(&mut self) {
        if let Status::Pair{code,..}=&self.status {
            let command=format!("approve {code}\n");
            self.status=if self.send(command.as_bytes()){Status::Receiving}else{Status::Failed};
        }
    }

    // true means close; if pairing is pending, B rejects without leaving.
    pub(super) fn back(&mut self)->bool{
        let Status::Pair{code,..}=&self.status else {return true;};
        let command=format!("reject {code}\n");
        self.status=if self.send(command.as_bytes()){Status::Rejected}else{Status::Failed};
        false
    }

    pub(super) fn draw(&self,c:&mut Canvas<Window>,t:&mut Lettering)->Result<(),String>{
        c.set_draw_color(theme::palette().background);c.clear();
        brand(c,t,46)?;
        say!(c,t,"Receber por Wi-Fi",42,true,45,119,0.0,WHITE);
        say!(c,t,"Ferramentas do sistema",19,false,47,165,0.0,MUTED);
        rounded(c,48,205,928,360,12,theme::palette().panel)?;
        if let Some((ip,port))=self.address {
            let address=format!("{ip}:{port}");
            say!(c,t,&address,29,true,76,250,0.0,WHITE);
        }
        let (headline,detail)=match &self.status{
            Status::Disabled(message)=>(*message,"Nenhuma conexão iniciada.".into()),
            Status::Starting=>("Iniciando…","O recebedor fica aberto só nesta tela.".into()),
            Status::Ready=>("Aguardando pedido","Use o endereço acima no Felivium Connect no PC.".into()),
            Status::Pair{ip,code}=>{
                say!(c,t,code,40,true,76,428,0.0,theme::palette().accent);
                ("Compare o código com o do PC",format!("Pedido de {ip}. Confirme apenas se for seu PC."))
            }
            Status::Rejected=>("Pedido recusado","Feche e abra esta tela para iniciar outro recebimento.".into()),
            Status::Expired=>("Pedido expirado","Feche e abra esta tela para tentar de novo.".into()),
            Status::Receiving=>("Recebendo arquivo…","Ainda não feche a tela.".into()),
            Status::Saved{name,size}=>("Arquivo recebido",format!("{name} · {size} bytes")),
            Status::Failed=>("Recebedor indisponível","Confira o Wi-Fi e tente abrir novamente.".into()),
        };
        say!(c,t,headline,31,true,76,319,0.0,WHITE);
        say!(c,t,&detail,23,false,76,373,0.0,MUTED);
        say!(c,t,"Destino: /roms/felivium/recebidos",19,false,76,520,0.0,MUTED);
        foot(c,t,"Transferência local",if matches!(self.status,Status::Pair{..}){"A  Aprovar  ·  B  Recusar"}else{"B  Fechar"})
    }
}

impl Drop for View {
    fn drop(&mut self){
        let Some(mut child)=self.child.take() else {return;};
        let _=self.send(b"stop\n");
        self.stdin=None;
        // Give the helper a chance to clean an incomplete upload. Do not
        // stall the launcher and never leave the helper running permanently.
        std::thread::spawn(move || {
            for _ in 0..450 {
                if child.try_wait().ok().flatten().is_some(){return;}
                std::thread::sleep(Duration::from_millis(10));
            }
            let _=child.kill();
            let _=child.wait();
        });
    }
}

#[cfg(test)]
#[test]
fn receiver_requires_private_address_and_pair_then_approve(){
    let mut view=View::disabled("fixture");
    assert!(!view.event(r#"{"event":"ready","ip":"8.8.8.8","port":8743}"#));
    assert!(view.event(r#"{"event":"ready","ip":"192.168.1.10","port":8743}"#));
    assert!(!view.event(r#"{"event":"pair","ip":"192.168.1.11","code":"bad"}"#));
    assert!(view.event(r#"{"event":"pair","ip":"192.168.1.11","code":"1a2b 3c4d-5e6f aabb"}"#));
    match &view.status{Status::Pair{code,..}=>assert_eq!(code,"1A2B-3C4D-5E6F-AABB"),v=>panic!("{v:?}")}
    assert!(!view.event(r#"{"event":"saved","name":"untrusted","size":10}"#));
    assert!(!view.back()); // pending request is rejected, it does not close
    assert!(view.back());
    assert!(roms_mounted(b"2 1 179:2 / /roms rw - exfat /dev/mmcblk0p2 rw\n"));
    assert!(!roms_mounted(b"2 1 179:2 / /roms/child rw - exfat /dev/mmcblk0p2 rw\n"));
}

#[cfg(test)]
#[test]
fn receiver_pipe_approves_exact_visible_code() {
    let mut process=Command::new("/usr/bin/python3");
    process.args(["-I","-B","-c",r#"
import sys,json
def out(value): print(json.dumps(value),flush=True)
out({"event":"ready","ip":"192.168.1.10","port":8743})
out({"event":"pair","ip":"192.168.1.11","code":"1A2B-3C4D-5E6F-AABB"})
assert sys.stdin.readline()=="approve 1A2B-3C4D-5E6F-AABB\n"
out({"event":"saved","name":"fixture.zip","size":10})
"#]);
    let mut v=View::spawn(process).unwrap();
    let deadline=Instant::now()+Duration::from_secs(3);
    while !matches!(v.status,Status::Pair{..}){
        assert!(Instant::now()<deadline,"never entered pairing: {:?}",v.status);
        v.poll(); std::thread::sleep(Duration::from_millis(10));
    }
    v.approve();
    while v.child.is_some(){
        assert!(Instant::now()<deadline,"not exited: {:?}",v.status);
        v.poll(); std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(v.status,Status::Saved{name:"fixture.zip".into(),size:10});
}
