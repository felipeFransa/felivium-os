// Read-only Linux power_supply integration. Never infer charge from voltage.
use std::{fs, path::{Path, PathBuf}, time::{Duration,Instant}};

const PERIOD: Duration = Duration::from_secs(15);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Status { Charging, Discharging, Full, NotCharging, Unknown }

impl Status {
    fn read(value: &str) -> Self {
        match value.trim() {
            "Charging"=>Self::Charging, "Discharging"=>Self::Discharging, "Full"=>Self::Full,
            "Not charging"=>Self::NotCharging, _=>Self::Unknown,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Charging=>"Carregando", Self::Discharging=>"Descarregando", Self::Full=>"Cheia",
            Self::NotCharging=>"Sem carregar", Self::Unknown=>"Estado indisponível",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Reading {
    #[default] Absent,
    Unavailable,
    Multiple,
    Battery { percent: Option<u8>, status: Status },
}
impl Reading {
    pub fn percent_label(self) -> String {
        match self {
            Self::Absent=>"Sem bateria detectada".into(),
            Self::Unavailable | Self::Battery {percent:None,..}=>"Indisponível".into(),
            Self::Multiple=>"Várias baterias detectadas".into(),
            Self::Battery {percent:Some(n),..}=>format!("{n}%"),
        }
    }
    pub fn state_label(self) -> &'static str {
        match self { Self::Battery {status,..}=>status.label(), _=>"—" }
    }
    pub fn summary(self) -> String {
        match self {
            Self::Battery {percent:Some(n),status:Status::Unknown}=>format!("Bateria {n}%"),
            Self::Battery {percent:None,status:Status::Unknown}=>"Bateria indisponível".into(),
            Self::Battery {percent:None,status}=>status.label().into(),
            Self::Battery {percent:Some(n),status}=>format!("{n}% · {}",status.label()),
            Self::Unavailable=>"Bateria indisponível".into(),
            _=>self.percent_label(),
        }
    }
}

#[derive(Default)]
pub(super) struct Monitor {
    root: Option<PathBuf>,
    pub reading: Reading,
    next: Option<Instant>,
}
impl Monitor {
    pub fn system(now: Instant) -> Self { Self::start(PathBuf::from("/sys/class/power_supply"),now) }
    fn start(root: PathBuf, now: Instant) -> Self {
        let mut this=Self {root:Some(root), ..Self::default()};
        this.refresh(now);
        this
    }
    pub fn wait_ms(&self, now: Instant) -> Option<u32> {
        self.next.map(|next|next.saturating_duration_since(now).as_millis().clamp(1,PERIOD.as_millis()) as u32)
    }
    pub fn refresh(&mut self, now: Instant) -> bool {
        if self.next.is_some_and(|next| now<next) {return false;}
        let Some(root)=&self.root else {return false;};
        self.next=Some(now+PERIOD);
        let new=read(root);
        let changed=new!=self.reading;
        self.reading=new;
        changed
    }
}

fn read(root: &Path) -> Reading {
    let Ok(entries)=fs::read_dir(root) else {return Reading::Unavailable;};
    let mut batteries=Vec::new();
    for entry in entries {
        let Ok(entry)=entry else {return Reading::Unavailable;};
        let path=entry.path();
        let get=|key|fs::read_to_string(path.join(key));
        let kind=match get("type") {
            Ok(value)=>value,
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>continue,
            Err(_)=>return Reading::Unavailable,
        };
        if kind.trim()!="Battery" {continue;}
        let scope=get("scope").unwrap_or_default();
        if scope.trim()=="Device" {continue;} // e.g. controller battery, not system power
        if get("present").is_ok_and(|v|v.trim()=="0") {continue;}
        let percent=get("capacity").ok().and_then(|v|v.trim().parse::<u8>().ok()).filter(|v|*v<=100);
        let status=get("status").ok().map_or(Status::Unknown,|v|Status::read(&v));
        batteries.push((scope.trim()=="System",Reading::Battery {percent,status}));
    }
    if batteries.iter().any(|(system,_)|*system) { batteries.retain(|(system,_)|*system); }
    match batteries.as_slice() {
        []=>Reading::Absent,
        [(_,reading)]=>*reading,
        _=>Reading::Multiple,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_battery_changes_and_distinguishes_absence_from_zero() -> std::io::Result<()> {
        let root=std::env::temp_dir().join(format!("felivium-battery-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root)?;
        let b=root.join("rk-bat");
        let external=root.join("controller");
        fs::create_dir(&external)?;
        fs::write(external.join("type"),"Battery\n")?;
        fs::write(external.join("scope"),"Device\n")?;
        fs::write(external.join("capacity"),"62\n")?;
        assert_eq!(read(&root),Reading::Absent);
        fs::create_dir(&b)?;
        fs::write(b.join("type"),"Battery\n")?;
        fs::write(b.join("present"),"1\n")?;
        fs::write(b.join("capacity"),"84\n")?;
        fs::write(b.join("status"),"Discharging\n")?;
        let now=Instant::now();
        let mut monitor=Monitor::start(root.clone(),now);
        assert_eq!(monitor.reading.summary(),"84% · Descarregando");
        fs::write(b.join("capacity"),"79\n")?;
        assert!(!monitor.refresh(now+Duration::from_secs(1)));
        assert!(monitor.refresh(now+PERIOD));
        assert_eq!(monitor.reading.summary(),"79% · Descarregando");
        fs::write(b.join("capacity"),"82\n")?;
        assert!(monitor.refresh(now+PERIOD*2));
        assert_eq!(monitor.reading.summary(),"82% · Descarregando");
        fs::write(b.join("capacity"),"0\n")?;
        fs::write(b.join("status"),"Charging\n")?;
        assert_eq!(read(&root).summary(),"0% · Carregando");
        fs::write(b.join("capacity"),"100\n")?;
        fs::write(b.join("status"),"Full\n")?;
        assert_eq!(read(&root).summary(),"100% · Cheia");
        fs::write(b.join("capacity"),"135\n")?;
        assert_eq!(read(&root).percent_label(),"Indisponível");
        fs::write(b.join("present"),"0\n")?;
        assert_eq!(read(&root),Reading::Absent);
        fs::remove_dir_all(&root)?;
        assert_eq!(read(&root),Reading::Unavailable);
        Ok(())
    }
}
