use std::process::{Command, Stdio};

const SINK: &str = "@DEFAULT_AUDIO_SINK@";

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

pub(super) struct Audio {
    live: bool,
    level: Option<Level>,
}

impl Audio {
    pub fn preview() -> Self {
        Self { live:false, level:Some(Level {percent:55, muted:false}) }
    }
    pub fn system() -> Self { Self { live:true,level:None } }
    pub fn level(&self) -> Option<Level> { self.level }
    pub fn description(&self) -> &'static str {
        if !self.live {"Simulação"} else if self.level.is_some() {"Saída padrão do sistema"} else {"Saída indisponível"}
    }
    pub fn label(&self) -> String {
        if let Some(level)=self.level {
            if level.muted {format!("{}% · Mudo",level.percent)} else {format!("{}%",level.percent)}
        } else { "Indisponível".into() }
    }
    pub fn refresh(&mut self) {
        if self.live { self.read_with(run_wpctl); }
    }
    pub fn adjust(&mut self, increase: bool) -> bool { self.adjust_with(increase,run_wpctl) }
    fn read_with(&mut self, run: impl Fn(&[&str]) -> Option<String>) {
        self.level=run(&["get-volume",SINK]).and_then(|output|parse_level(&output));
    }
    fn adjust_with(&mut self, increase: bool, run: impl Fn(&[&str]) -> Option<String>) -> bool {
        if !self.live {
            if let Some(level)=&mut self.level {
                level.percent=if increase { (level.percent+5).min(100) } else { level.percent.saturating_sub(5) };
            }
            return true;
        }
        // Recheck immediately in case the output or volume changed outside Felivium.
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

fn run_wpctl(args: &[&str]) -> Option<String> {
    // Standard Ubuntu binaries; no shell, no terminal session and no installation fallback.
    let output=Command::new("/usr/bin/timeout").args(["--kill-after=0.1s","0.35s","/usr/bin/wpctl"])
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
        let mut audio=Audio::system();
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
}
