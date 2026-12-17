use std::process::{Command, Stdio};

const SINK: &str = "@DEFAULT_AUDIO_SINK@";
const ALSA_CHANNEL: &str = "Playback";

#[derive(Clone, Copy)]
enum Backend { Preview, PipeWire, PortableAlsa }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Level {
    pub percent: u16,
    pub muted: bool,
}

fn parse_level(output: &str) -> Option<Level> {
    let info=output.lines().find_map(|line|line.trim_start().strip_prefix("Volume:"))?;
    let mut values=info.split_whitespace();
    let value: f64=values.next()?.parse().ok()?;
    if !(0.0..=10.0).contains(&value) {return None;}
    Some(Level { percent:(value*100.0).round() as u16, muted:values.any(|s|s=="[MUTED]") })
}

fn parse_alsa(output: &str) -> Option<Level> {
    let mut sum = 0u32;
    let mut count = 0u32;
    let mut all_muted = true;
    for line in output.lines() {
        let Some((_,channel)) = line.trim().split_once(": Playback ") else {continue;};
        let fields = channel.split('[').skip(1).filter_map(|b|b.split_once(']').map(|(v,_)|v));
        let mut percent = None;
        let mut off = false;
        for field in fields {
            if field == "off" {off=true;}
            if let Some(p) = field.strip_suffix('%').and_then(|v|v.parse::<u16>().ok()).filter(|&v|v<=100){
                percent=Some(p);
            }
        }
        if let Some(p)=percent {
            sum+=u32::from(p);
            count+=1;
            all_muted&=off;
        }
    }
    (count>0).then(||Level{percent:((sum+count/2)/count) as u16,muted:all_muted})
}

pub(super) struct Audio {
    backend: Backend,
    level: Option<Level>,
}

impl Audio {
    pub fn preview() -> Self {
        Self { backend:Backend::Preview, level:Some(Level {percent:55, muted:false}) }
    }
    pub fn system() -> Self {
        Self { backend:if super::portable_runtime(){Backend::PortableAlsa}else{Backend::PipeWire},level:None }
    }
    pub fn level(&self) -> Option<Level> { self.level }
    pub fn description(&self) -> &'static str {
        match (self.backend,self.level) {
            (Backend::Preview,_)=>"Simulação",
            (Backend::PortableAlsa,Some(_))=>"Volume do console",
            (Backend::PipeWire,Some(_))=>"Saída padrão do sistema",
            _=>"Saída indisponível",
        }
    }
    pub fn label(&self) -> String {
        if let Some(level)=self.level {
            if level.muted {format!("{}% · Mudo",level.percent)} else {format!("{}%",level.percent)}
        } else { "Indisponível".into() }
    }
    pub fn refresh(&mut self) -> bool {
        let before=self.level;
        let backend=self.backend;
        self.read_with(|args|run_mixer(backend,args));
        self.level!=before
    }
    pub fn adjust(&mut self, increase: bool) -> bool {
        let backend=self.backend;
        self.adjust_with(increase,|args|run_mixer(backend,args))
    }
    fn read_with(&mut self, run: impl Fn(&[&str]) -> Option<String>) {
        match self.backend {
            Backend::Preview=>{},
            Backend::PipeWire=>self.level=run(&["get-volume",SINK]).and_then(|o|parse_level(&o)),
            Backend::PortableAlsa=>self.level=run(&["-c","0","sget",ALSA_CHANNEL]).and_then(|o|parse_alsa(&o)),
        }
    }
    fn adjust_with(&mut self, increase: bool, run: impl Fn(&[&str]) -> Option<String>) -> bool {
        if matches!(self.backend,Backend::Preview) {
            if let Some(level)=&mut self.level {
                level.percent=if increase { (level.percent+5).min(100) } else { level.percent.saturating_sub(5) };
            }
            return true;
        }
        if matches!(self.backend,Backend::PortableAlsa){
            // Same hardware master as the firmware. A relative ALSA adjustment
            // preserves mute and channel balance, and respects the mixer bounds.
            let step=if increase {"5%+"} else {"5%-"};
            self.level=run(&["-c","0","sset",ALSA_CHANNEL,step]).and_then(|o|parse_alsa(&o));
            return self.level.is_some();
        }
        self.read_with(&run);
        let Some(level)=self.level else {return false;};
        if (increase && level.percent>=100) || (!increase && level.percent==0) {return true;}
        let step=if increase {"5%+"} else {"5%-"};
        if run(&["set-volume","--limit","1.0",SINK,step]).is_none() {
            self.level=None;
            return false;
        }
        self.read_with(run);
        self.level.is_some()
    }
}

fn run_mixer(backend:Backend,args: &[&str]) -> Option<String> {
    let (program,limit)=match backend {
        Backend::PipeWire=>("/usr/bin/wpctl","0.35s"),
        Backend::PortableAlsa=>("/usr/bin/amixer","0.15s"),
        Backend::Preview=>return None,
    };
    let output=Command::new("/usr/bin/timeout").args(["--kill-after=0.05s",limit,program])
        .args(args).env("LC_ALL","C")
        .stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    if !output.status.success() {return None;}
    String::from_utf8(output.stdout).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[test]
    fn adjusts_isolated_output_without_unmuting_or_amplifying() {
        let level=Cell::new(55u16);
        let calls=RefCell::new(Vec::new());
        let run=|args: &[&str]| {
            calls.borrow_mut().push(args[0].to_string());
            match args {
                ["get-volume",SINK]=>Some(format!("Volume: {:.2} [MUTED]\n",f32::from(level.get())/100.0)),
                ["set-volume","--limit","1.0", SINK, "5%+"] => {level.set((level.get()+5).min(100));Some(String::new())}
                ["set-volume","--limit","1.0", SINK, "5%-"] => {level.set(level.get().saturating_sub(5).min(100));Some(String::new())}
                _=>panic!("Unexpected command: {args:?}"),
            }
        };
        let mut audio=Audio { backend: Backend::PipeWire, level:None };
        audio.read_with(&run);
        assert_eq!(calls.borrow().as_slice(),["get-volume"]);
        assert_eq!(audio.label(),"55% · Mudo");
        assert!(audio.adjust_with(true,&run));
        assert_eq!(audio.label(),"60% · Mudo");
        assert!(audio.adjust_with(false,&run));
        assert_eq!(level.get(),55);
        level.set(98);
        assert!(audio.adjust_with(true,&run));
        assert!(audio.adjust_with(true,&run));
        assert_eq!(level.get(),100);
        assert!(!audio.adjust_with(false,|_|None));
        assert_eq!(audio.label(),"Indisponível");
        assert_eq!(parse_level("Volume: NaN"),None);
    }

    #[test]
    fn portable_uses_stock_mixer_and_reflects_external_volume() {
        let level=Cell::new(40u16);
        let calls=RefCell::new(Vec::new());
        let run=|args:&[&str]| {
            calls.borrow_mut().push(args.iter().map(|v|v.to_string()).collect::<Vec<_>>());
            match args {
                ["-c","0","sget","Playback"]=>{},
                ["-c","0","sset","Playback","5%+"]=>level.set((level.get()+5).min(100)),
                ["-c","0","sset","Playback","5%-"]=>level.set(level.get().saturating_sub(5)),
                _=>panic!("Não deve haver outro comando: {args:?}"),
            }
            Some(format!("Mono: Playback 11 [{}%] [off]\n",level.get()))
        };
        let mut audio=Audio {backend:Backend::PortableAlsa,level:None};
        audio.read_with(&run);
        assert_eq!(audio.label(),"40% · Mudo");
        assert!(audio.adjust_with(true,&run));
        assert_eq!(audio.label(),"45% · Mudo");
        level.set(62);
        audio.read_with(&run);
        assert_eq!(audio.label(),"62% · Mudo");
        level.set(98);
        assert!(audio.adjust_with(true,&run));
        assert_eq!(audio.label(),"100% · Mudo");
        level.set(2);
        assert!(audio.adjust_with(false,&run));
        assert_eq!(audio.label(),"0% · Mudo");
        assert_eq!(calls.borrow().len(),5);
    }

    #[test]
    fn parses_alsa_mono_stereo_and_invalid_controls() {
        assert_eq!(parse_alsa("  Front Left: Playback 30 [40%] [-15.2dB] [on]\n  Front Right: Playback 45 [62%] [on]"),
            Some(Level{percent:51,muted:false}));
        assert_eq!(parse_alsa("  Mono: Playback 52 [75%]"),Some(Level{percent:75,muted:false}));
        assert_eq!(parse_alsa("Limits: Playback 0 - 100\nLeft: Capture 40 [60%] [off]"),None);
        assert_eq!(parse_alsa("Mono: Playback 120 [120%]"),None);
    }
}
