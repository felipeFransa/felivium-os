// Linux standard backlight only. No fallback to gamma, DDC, GPIO, sudo or scripts.
use std::{fs::{self, OpenOptions}, io::Write, path::{Path, PathBuf}};

const MIN_PERCENT: u32 = 10;
const STEP_PERCENT: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State { Preview, Available, ReadOnly, Ambiguous, Missing, Failed }

#[derive(Clone, Copy)]
struct Panel {
    requested: u32,
    reported: u32,
    max: u32,
}

pub(super) struct Brightness {
    root: Option<PathBuf>,
    state: State,
    level: Option<u16>,
}

impl Brightness {
    pub fn preview() -> Self {
        Self { root:None,state:State::Preview,level:Some(70) }
    }
    pub fn system() -> Self {
        Self::for_root(PathBuf::from("/sys/class/backlight"))
    }
    pub(super) fn for_root(root: PathBuf) -> Self {
        Self { root:Some(root),state:State::Missing,level:None }
    }
    pub fn level(&self) -> Option<u16> { self.level }
    pub fn label(&self) -> String {
        self.level.map_or_else(||"Indisponível".into(),|v|format!("{v}%"))
    }
    pub fn description(&self) -> &'static str {
        match self.state {
            State::Preview => "Demonstração",
            State::Available => "Controle disponível",
            State::ReadOnly => "Somente leitura",
            State::Ambiguous => "Mais de uma tela",
            State::Missing => "Sem controle compatível",
            State::Failed => "Não foi possível ajustar",
        }
    }
    pub fn unavailable_notice(&self) -> &'static str {
        match self.state {
            State::ReadOnly => "O sistema não permite ajustar o brilho",
            State::Ambiguous => "Mais de um controle detectado; não alterei nenhum",
            State::Failed => "O sistema não confirmou o ajuste",
            _ => "Nenhum controle de brilho compatível",
        }
    }

    fn device(&self) -> Result<(PathBuf,Panel),State> {
        let root=self.root.as_ref().ok_or(State::Missing)?;
        let mut panels=fs::read_dir(root).map_err(|_|State::Missing)?.filter_map(Result::ok)
            .map(|entry|entry.path()).filter(|path|path.join("brightness").exists() && path.join("max_brightness").exists());
        let path=panels.next().ok_or(State::Missing)?;
        if panels.next().is_some() { return Err(State::Ambiguous); }
        let panel=read_panel(&path).ok_or(State::Missing)?;
        Ok((path,panel))
    }

    pub fn refresh(&mut self) -> bool {
        if self.root.is_none() {return false;}
        let before=(self.level,self.state);
        match self.device() {
            Ok((path,panel))=>{
                self.level=Some(percent(panel.reported,panel.max));
                // Check access without requesting truncation or writing anything.
                self.state=if OpenOptions::new().write(true).open(path.join("brightness")).is_ok() {
                    State::Available
                } else { State::ReadOnly };
            }
            Err(state)=>{ self.state=state; self.level=None; }
        }
        before!=(self.level,self.state)
    }

    pub fn adjust(&mut self,increase: bool) -> bool {
        if self.root.is_none() {
            let value=u32::from(self.level.unwrap_or(70));
            self.level=Some(next_level(value,100,increase) as u16);
            return true;
        }
        let (path,panel)=match self.device() {
            Ok(info)=>info,
            Err(state)=>{self.state=state;self.level=None;return false;}
        };
        self.level=Some(percent(panel.reported,panel.max));
        let file=path.join("brightness");
        // Opening without truncation verifies permission even if already at a limit.
        if OpenOptions::new().write(true).open(&file).is_err() {
            self.state=State::ReadOnly;
            return false;
        }
        let wanted=next_level(panel.requested,panel.max,increase);
        self.state=State::Available;
        if wanted==panel.requested { return true; }
        // The kernel backlight attribute expects a plain integer, not a percent string.
        if OpenOptions::new().write(true).truncate(true).open(&file).and_then(|mut f|writeln!(f,"{wanted}")).is_err() {
            self.state=State::Failed;
            return false;
        }
        if let Some(updated)=read_panel(&path) {
            self.level=Some(percent(updated.reported,updated.max));
            if updated.requested==wanted { return true; }
        }
        self.state=State::Failed;
        false
    }
}

fn read_panel(path: &Path) -> Option<Panel> {
    let read = |name| fs::read_to_string(path.join(name)).ok()?.trim().parse::<u32>().ok();
    let max=read("max_brightness")?;
    let requested=read("brightness")?;
    if max==0 || requested>max {return None;}
    let reported=read("actual_brightness").filter(|v|*v<=max).unwrap_or(requested);
    Some(Panel { requested, reported, max })
}

fn percent(level: u32, max: u32) -> u16 {
    ((u64::from(level)*100+u64::from(max)/2)/u64::from(max)) as u16
}

fn next_level(now: u32, max: u32, increase: bool) -> u32 {
    let units=|p| (u64::from(max)*u64::from(p)).div_ceil(100) as u32;
    let min=units(MIN_PERCENT).max(1);
    let step=units(STEP_PERCENT).max(1);
    if increase { now.saturating_add(step).clamp(min,max) }
    else if now<=min { now }
    else { now.saturating_sub(step).max(min) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn floor_and_low_resolution() {
        assert_eq!(next_level(12,100,false),10);
        assert_eq!(next_level(10,100,false),10);
        assert_eq!(next_level(0,100,false),0); // do not turn on a blanked screen
        assert_eq!(next_level(0,100,true),10);
        assert_eq!(next_level(98,100,true),100);
        assert_eq!(next_level(2,7,false),1);
        assert_eq!(next_level(1,7,false),1);
        assert_eq!(next_level(1,u32::MAX,true),429496730);
    }
}
