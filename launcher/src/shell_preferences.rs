use serde::{Deserialize, Serialize};
use crate::theme::Theme;
use std::{fs::{self, File, OpenOptions}, io::{self, Read, Write}, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

#[derive(Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Settings { animations: bool, game_fps: bool, navigation_sounds: bool, theme:Theme }

impl Default for Settings {
    fn default() -> Self { Self { animations: true, game_fps: true, navigation_sounds: true, theme:Theme::default() } }
}

#[derive(Default)]
pub(super) struct Preferences { path: Option<PathBuf> }

impl Preferences {
    pub fn local() -> Self {
        let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p|p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from).filter(|p|p.is_absolute()).map(|p|p.join(".config")));
        Self { path: base.map(|p|p.join("felivium").join("settings.json")) }
    }

    pub fn load_theme(&self)->io::Result<Theme> {
        self.path.as_deref().map_or(Ok(Theme::default()),|path|Ok(read_settings(path)?.theme))
    }
    pub fn save_theme(&self,theme:Theme)->io::Result<()> {
        self.update(|s|s.theme=theme)
    }

    pub fn load_animations(&self) -> io::Result<bool> {
        if let Some(path)=&self.path { Ok(read_settings(path)?.animations) }
        else { Ok(true) }
    }

    pub fn load_navigation_sounds(&self)->io::Result<bool> {
        self.path.as_deref().map_or(Ok(true),|path|Ok(read_settings(path)?.navigation_sounds))
    }
    pub fn save_navigation_sounds(&self,enabled:bool)->io::Result<()> {
        self.update(|s|s.navigation_sounds=enabled)
    }

    pub fn load_game_fps(&self) -> io::Result<bool> {
        self.path.as_deref().map_or(Ok(true),|path|Ok(read_settings(path)?.game_fps))
    }

    pub fn save_game_fps(&self,enabled:bool)->io::Result<()> {
        self.update(|s|s.game_fps=enabled)
    }

    pub fn save_animations(&self, animations: bool) -> io::Result<()> {
        self.update(|s|s.animations=animations)
    }

    fn update(&self, change: impl FnOnce(&mut Settings)) -> io::Result<()> {
        let Some(path)=&self.path else { return Ok(()); }; // ephemeral demo/test UI
        // Don't overwrite a malformed or newer settings file with defaults.
        let mut settings=read_settings(path)?;
        change(&mut settings);
        let dir=path.parent().ok_or(io::Error::new(io::ErrorKind::InvalidInput,"Pasta de configurações inválida"))?;
        fs::create_dir_all(dir)?;
        let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let temp=dir.join(format!(".settings-{}-{stamp}.tmp",std::process::id()));
        let mut opts=OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)] {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file=opts.open(&temp)?;
        let result=(|| {
            serde_json::to_writer(&mut file,&settings)?;
            file.write_all(b"\n")?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp,path)
        })();
        if result.is_err() { let _ = fs::remove_file(temp); }
        result
    }
}

fn read_settings(path: &Path) -> io::Result<Settings> {
    let meta=match fs::symlink_metadata(path) {
        Ok(meta)=>meta,
        Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(Settings::default()),
        Err(e)=>return Err(e),
    };
    if !meta.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidData,"Arquivo de preferências inválido"));
    }
    let mut raw=Vec::new();
    File::open(path)?.take(4097).read_to_end(&mut raw)?;
    if raw.len()>4096 {
        return Err(io::Error::new(io::ErrorKind::InvalidData,"Arquivo de preferências muito grande"));
    }
    Ok(serde_json::from_slice(&raw)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saves_reopens_and_preserves_invalid_file() -> io::Result<()> {
        let root=std::env::temp_dir().join(format!("felivium-prefs-{}-{}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root)?;
        let path=root.join("felivium/settings.json");
        let p=Preferences {path:Some(path.clone())};
        assert!(p.load_animations()?);
        assert_eq!(p.load_theme()?,Theme::Grafite);
        p.save_theme(Theme::Original)?;
        p.save_game_fps(false)?;
        assert_eq!(Preferences {path:Some(path.clone())}.load_theme()?,Theme::Original);
        p.save_animations(false)?;
        assert!(!p.load_game_fps()?);
        p.save_game_fps(false)?;
        assert!(p.load_navigation_sounds()?);
        p.save_navigation_sounds(false)?;
        assert!(!Preferences {path:Some(path.clone())}.load_animations()?);
        p.save_animations(true)?;
        assert!(Preferences {path:Some(path.clone())}.load_animations()?);
        assert!(!Preferences {path:Some(path.clone())}.load_game_fps()?);
        assert!(!Preferences {path:Some(path.clone())}.load_navigation_sounds()?);
        fs::write(&path, b"invalid")?;
        assert!(p.save_animations(false).is_err());
        assert_eq!(fs::read(&path)?, b"invalid");
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
