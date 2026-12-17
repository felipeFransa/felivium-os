use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt;

const MAX_ENTRIES:usize=4096;
const MAX_ROOTS:usize=64;
const MAX_FILES:usize=48;
const MAX_BYTES:u64=64*1024*1024;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct FileStamp(u64,u64,u64,i64,i64);
impl FileStamp {
    fn inspect(path:&Path)->Option<Self> {
        // Reject symlinks in any component and non-regular files without opening them.
        if path.canonicalize().ok().as_deref()!=Some(path) {return None;}
        let m=fs::symlink_metadata(path).ok()?;
        if !m.is_file() || m.len()==0 || m.len()>MAX_BYTES {return None;}
        Some(Self(m.dev(),m.ino(),m.len(),m.mtime(),m.mtime_nsec()))
    }
    fn key(self)->(u64,u64) {(self.0,self.1)}
}

pub(crate) struct ScanResult {
    items:Vec<(Game,FileStamp)>,
    pub roots:usize,
    pub limited:bool,
    preview_only:bool,
}
impl ScanResult {
    pub fn len(&self)->usize {self.items.len()}
    pub fn labels(&self)->impl Iterator<Item=(&str,&str)> {
        self.items.iter().map(|(g,_)|(g.title.as_str(),g.platform.as_str()))
    }
}

fn extensions(platform:&str)->&'static [&'static str] {
    match platform {
        "GBA"=>&["gba"],
        "Game Boy"|"GB"=>&["gb"],
        "Game Boy Color"|"GBC"=>&["gbc"],
        "NES"|"Famicom"=>&["nes"],
        "SNES"|"Super Famicom"|"SNES Hacks"=>&["sfc","smc"],
        "Mega Drive"=>&["md","gen"],
        "Game Gear"=>&["gg"],
        "PC Engine"=>&["pce"],
        "Sega 32X"=>&["32x"],
        "Atari 2600"=>&["a26"],
        "Atari 5200"=>&["a52"],
        "ColecoVision"=>&["col"],
        _=>&[],
    }
}

#[derive(PartialEq,Eq)]
struct Route<'a> { platform:&'a str, category:Category, core:&'a Path, runner:&'a Runner }
fn plain_scope(base:&Path,root:&Path)->bool {
    !root.starts_with("/roms2") &&
        (root!=base && root.starts_with(base) || root!=Path::new("/roms") && root.starts_with("/roms"))
}

// The RK3326 firmware's second slot is mmcblk1. An ordinary /roms2
// directory, a bind of a subtree or a writable mount is not a safe SD2.
fn sd2_mount_id(mounts:&str)->Option<u64> {
    mounts.lines().filter_map(|line| {
        let (head,tail)=line.split_once(" - ")?;
        let mut fields=head.split_ascii_whitespace();
        let id=fields.next()?.parse().ok()?;
        let root=fields.nth(2)?;
        let mount=fields.next()?;
        let options=fields.next()?;
        if mount!="/roms2" {return None;}
        let mut dev=tail.split_ascii_whitespace();
        dev.next()?;
        let source=dev.next()?;
        let super_opts=dev.next()?;
        Some((root=="/" && matches!(source,"/dev/mmcblk1p1"|"/dev/mmcblk1") &&
            options.split(',').any(|o|o=="ro") && super_opts.split(',').any(|o|o=="ro")).then_some(id))
    }).last().flatten()
}

fn current_sd2_mount_id()->Option<u64> {
    sd2_mount_id(&fs::read_to_string("/proc/self/mountinfo").ok()?)
}

fn slot2_dir(route:&Path,sd1:&Path,sd2:&Path)->Option<PathBuf> {
    let name=route.strip_prefix(sd1).ok()?;
    (name.components().count()==1).then(||sd2.join(name))
}
fn scoped_path(base:&Path,entry:&Path)->Option<PathBuf> {
    use std::path::Component::{Normal,RootDir};
    if !entry.components().all(|p| matches!(p,Normal(_)|RootDir)) {return None;}
    Some(base.join(entry))
}

impl Catalog {
    pub fn scan_library(&self)->ScanResult {
        self.scan_at(None)
    }

    pub fn preview_sd2(&self)->Result<ScanResult,&'static str> {
        let missing="SD2 não está montado em modo somente leitura.";
        let id=current_sd2_mount_id().ok_or(missing)?;
        let sd2=Path::new("/roms2");
        if sd2.canonicalize().ok().as_deref()!=Some(sd2) {return Err(missing);}
        let result=self.scan_at(Some((Path::new("/roms"),sd2)));
        if current_sd2_mount_id()!=Some(id) {return Err("O SD2 mudou durante a leitura.");}
        Ok(result)
    }

    fn scan_at(&self,slot2:Option<(&Path,&Path)>)->ScanResult {
        let mut result=ScanResult{items:Vec::new(),roots:0,limited:false,preview_only:slot2.is_some()};
        let Ok(base)=self.base.canonicalize() else{return result;};
        let mut known_paths=BTreeSet::new();
        let mut known_files=HashSet::new();
        let mut ids:HashSet<_>=self.games.iter().map(|g|g.id.clone()).collect();
        let mut roots:BTreeMap<PathBuf,Option<Route<'_>>>=BTreeMap::new();
        for game in &self.games {
            let rom=match &game.launch {
                Launch::Retroarch{rom,..}|Launch::Standalone{rom,..}=>rom,
                _=>continue,
            };
            let Some(path)=scoped_path(&base,rom) else{continue;};
            let track=slot2.map_or_else(||!path.starts_with("/roms2"),|(_,sd2)|path.starts_with(sd2));
            if track {
                let canonical=path.canonicalize().unwrap_or_else(|_|path.clone());
                if let Some(stamp)=FileStamp::inspect(&canonical) {known_files.insert(stamp.key());}
                known_paths.insert(canonical);
            }
            let Some(dir)=path.parent() else{continue;};
            let folder=if let Some((sd1,sd2))=slot2 {
                // A manifest may already name an SD2 route, or we can reuse
                // a same-name route from the corresponding SD1 directory.
                let Some(folder)=slot2_dir(dir,sd1,sd2).or_else(||slot2_dir(dir,sd2,sd2)) else{continue;};
                folder
            } else {
                if !plain_scope(&base,dir) {continue;}
                dir.to_path_buf()
            };
            let route=match &game.launch {
                Launch::Retroarch{core,runner,..} if game.in_library && !extensions(&game.platform).is_empty()=>
                    Some(Route{platform:&game.platform,category:game.category,core,runner}),
                _=>None,
            };
            // A directory must have exactly one unambiguous route in the existing catalog.
            roots.entry(folder).and_modify(|prev| {
                if prev.as_ref()!=route.as_ref() {*prev=None;}
            }).or_insert(route);
        }
        let device=slot2.and_then(|(_,p)|fs::metadata(p).ok()).map(|m|m.dev());
        if slot2.is_some() && device.is_none() {return result;}
        let mut examined=0usize;
        'dirs: for (root,route) in roots {
            let Some(route)=route else{continue;};
            if root.canonicalize().ok().as_deref()!=Some(root.as_path()) ||
                device.is_some_and(|expected| !fs::metadata(&root).is_ok_and(|m|m.dev()==expected)) ||
                self.file(route.core,"núcleo").is_err() {continue;}
            if result.roots==MAX_ROOTS {result.limited=true;break;}
            let Ok(entries)=fs::read_dir(&root) else{continue;};
            result.roots+=1;
            let mut paths=Vec::new();
            for entry in entries {
                if examined==MAX_ENTRIES {result.limited=true;break;}
                examined+=1;
                let Ok(entry)=entry else{continue;};
                if !entry.file_type().is_ok_and(|t|t.is_file()) {continue;}
                paths.push(entry.path());
            }
            paths.sort();
            for path in paths {
                if known_paths.contains(&path) ||
                    !path.extension().and_then(|e|e.to_str()).is_some_and(|ext|
                        extensions(route.platform).iter().any(|v|ext.eq_ignore_ascii_case(v))) {continue;}
                let Some(stem)=path.file_stem().and_then(|n|n.to_str()) else{continue;};
                if stem.trim().is_empty() || stem.chars().any(char::is_control) || stem.chars().count()>100 {continue;}
                let Some(stamp)=FileStamp::inspect(&path) else{continue;};
                if device.is_some_and(|expected|stamp.0!=expected) || !known_files.insert(stamp.key()) {continue;}
                if result.items.len()==MAX_FILES || self.games.len()+result.items.len()>=10_000 {
                    result.limited=true;break 'dirs;
                }
                let hash=path.as_os_str().as_encoded_bytes().iter().fold(0xcbf29ce484222325u64,
                    |state,byte|(state^u64::from(*byte)).wrapping_mul(0x100000001b3));
                let id=format!("scan-{hash:016x}");
                if !ids.insert(id.clone()) {continue;}
                result.items.push((Game {
                    id,title:stem.into(),short:stem.into(),lines:[stem.into(),String::new()],
                    category:route.category,platform:route.platform.into(),genre:"Gênero não cadastrado".into(),
                    year:None,description:None,favorite:false,cover:[53,76,94],artwork:None,in_library:true,
                    launch:Launch::Retroarch {rom:path,core:route.core.to_path_buf(),runner:route.runner.clone()}
                },stamp));
            }
            if result.limited {break;}
        }
        result
    }

    pub fn apply_library_scan(&mut self,scan:ScanResult)->usize {
        // RAM only; no changes to the original manifest, metadata, saves or ROMs.
        if scan.preview_only {return 0;}
        let mut added=0;
        let mut ids:HashSet<_>=self.games.iter().map(|g|g.id.clone()).collect();
        for (game,stamp) in scan.items {
            let Launch::Retroarch{rom,..}=&game.launch else{continue;};
            if self.games.len()==10_000 || !ids.insert(game.id.clone()) ||
                FileStamp::inspect(rom)!=Some(stamp) {continue;}
            self.scanned.insert(game.id.clone(),stamp);
            self.games.push(game);
            added+=1;
        }
        added
    }

    pub(super) fn verify_scan_item(&self, game:&Game)->bool {
        let Some(stamp)=self.scanned.get(&game.id) else{return true;};
        let Launch::Retroarch{rom,..}=&game.launch else{return false;};
        FileStamp::inspect(rom)==Some(*stamp)
    }
}

#[test]
fn read_only_preview_and_validated_session_append() {
    let tmp=std::env::temp_dir().join(format!("felivium-library-scan-{}",std::process::id()));
    fs::create_dir(&tmp).unwrap();
    let tmp=tmp.canonicalize().unwrap();
    for dir in ["nes","unmapped"] {fs::create_dir(tmp.join(dir)).unwrap();}
    for f in ["nes/base.nes","nes/new.NES","nes/changed.nes","nes/archive.zip","nes/script.sh","unmapped/unseen.nes","core.so"] {
        fs::write(tmp.join(f),b"fixture").unwrap();
    }
    fs::hard_link(tmp.join("nes/base.nes"),tmp.join("nes/duplicate.nes")).unwrap();
    std::os::unix::fs::symlink(tmp.join("unmapped/unseen.nes"),tmp.join("nes/linked.nes")).unwrap();
    fs::File::create(tmp.join("nes/huge.nes")).unwrap().set_len(MAX_BYTES+1).unwrap();
    let manifest=serde_json::json!({"home":["base"],"games":[{
        "id":"base","title":"Título original","short":"Original","lines":["Original",""],
        "category":"other","platform":"NES","genre":"Aventura","year":1990,
        "description":"Descrição original","cover":[3,2,1],"favorite":true,
        "launch":{"kind":"retroarch","rom":"nes/base.nes","core":"core.so"}
    }]});
    fs::write(tmp.join("catalogo.json"),manifest.to_string()).unwrap();
    let mut catalog=Catalog::load(Some(&tmp.join("catalogo.json"))).unwrap();
    let preview=catalog.scan_library();
    assert_eq!(preview.labels().collect::<Vec<_>>(),vec![("changed","NES"),("new","NES")]);
    assert_eq!(catalog.games.len(),1);
    fs::create_dir_all(tmp.join("sd2/nes")).unwrap();
    fs::create_dir_all(tmp.join("sd2/unmapped")).unwrap();
    fs::write(tmp.join("sd2/nes/isolado.nes"),b"fixture").unwrap();
    fs::write(tmp.join("sd2/unmapped/sem-rota.nes"),b"fixture").unwrap();
    let second=catalog.scan_at(Some((&tmp,&tmp.join("sd2"))));
    assert_eq!(second.labels().collect::<Vec<_>>(),vec![("isolado","NES")]);
    assert_eq!(catalog.apply_library_scan(second),0);
    assert_eq!(catalog.games.len(),1);
    fs::write(tmp.join("nes/changed.nes"),b"different length").unwrap();
    assert_eq!(catalog.apply_library_scan(preview),1);
    assert_eq!(catalog.games[0].title,"Título original");
    assert!(catalog.games[0].favorite);
    assert_eq!(fs::read_to_string(tmp.join("catalogo.json")).unwrap(),manifest.to_string());
    assert!(catalog.can_resume(1));
    fs::remove_file(tmp.join("nes/new.NES")).unwrap();
    std::os::unix::fs::symlink(tmp.join("unmapped/unseen.nes"),tmp.join("nes/new.NES")).unwrap();
    assert!(!catalog.can_resume(1));
    assert!(catalog.command(1).is_err());
    fs::remove_dir_all(tmp).unwrap();
}

#[test]
fn recognizes_only_read_only_slot2() {
    let valid="34 21 179:9 / /roms2 ro,relatime - exfat /dev/mmcblk1p1 ro";
    assert_eq!(sd2_mount_id(valid),Some(34));
    for fake in [
        valid.replace("mmcblk1p1","sdb1"),
        valid.replace("ro,relatime","rw,relatime"),
        valid.replace("p1 ro","p1 rw"),
        valid.replace(" / /roms2 ", " /snes /roms2 "),
        valid.replace(" /roms2 ", " /roms2/snes "),
    ] {assert_eq!(sd2_mount_id(&fake),None,"{fake}");}
    assert_eq!(sd2_mount_id(&format!("{valid}\n{}",valid.replace("ro,relatime","rw,relatime"))),None);
    assert_eq!(sd2_mount_id(&valid.replace("mmcblk1p1","mmcblk1")),Some(34));
}
