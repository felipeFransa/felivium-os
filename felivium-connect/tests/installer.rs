use std::{fs, path::{Path, PathBuf}, process::{Command, Output}, time::{SystemTime,UNIX_EPOCH}};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let dir=std::env::temp_dir().join(format!("felivium-connect-{}-{}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn path(&self, name: &str) -> PathBuf {self.0.join(name)}
}
impl Drop for Scratch {fn drop(&mut self) {let _=fs::remove_dir_all(&self.0);}}

fn fake_elf(machine:u16) -> Vec<u8> {
    let mut v=vec![0;128];
    v[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    v[16..18].copy_from_slice(&2u16.to_le_bytes());
    v[18..20].copy_from_slice(&machine.to_le_bytes());
    v[20..24].copy_from_slice(&1u32.to_le_bytes());
    v[24..32].copy_from_slice(&0x400078u64.to_le_bytes());
    v[32..40].copy_from_slice(&64u64.to_le_bytes());
    v[52..54].copy_from_slice(&64u16.to_le_bytes());
    v[54..56].copy_from_slice(&56u16.to_le_bytes());
    v[56..58].copy_from_slice(&1u16.to_le_bytes());
    v[64..68].copy_from_slice(&1u32.to_le_bytes());
    v[68..72].copy_from_slice(&5u32.to_le_bytes());
    v[80..88].copy_from_slice(&0x400000u64.to_le_bytes());
    v[96..104].copy_from_slice(&128u64.to_le_bytes());
    v
}
fn run(action:&str, input:&Path, opts: &[&str])->Output {
    Command::new(env!("CARGO_BIN_EXE_felivium-connect")).arg(action).arg("--pacote").arg(input).args(opts).output().unwrap()
}

#[test]
fn creates_a_verified_ports_bundle_without_running_input() {
    let temp=Scratch::new();
    let elf=temp.path("arm64-fixture");
    let pkg=temp.path("pacote do launcher");
    let staged=temp.path("saida separada");
    let sentinel=temp.path("would-execute");
    let bytes=fake_elf(183);
    fs::write(&elf,&bytes).unwrap();
    // Exercise the actual existing launcher packager, not a parallel layout fixture.
    let launcher=Path::new(env!("CARGO_MANIFEST_DIR")).join("../launcher/tools/preparar_port_r36h.py");
    let packaged=Command::new("python3").arg(launcher).arg("--binario").arg(&elf).arg("--saida").arg(&pkg).output().unwrap();
    assert!(packaged.status.success(),"{}",String::from_utf8_lossy(&packaged.stderr));
    fs::write(pkg.join("ports/Felivium - teste.sh"),format!("touch '{}'\n",sentinel.display())).unwrap();
    let checked=run("verificar",&pkg,&[]);
    assert!(checked.status.success(),"{}",String::from_utf8_lossy(&checked.stderr));
    assert!(!staged.exists());
    let wrong=run("preparar",&pkg,&["--saida",staged.to_str().unwrap(),"--sha256",&"0".repeat(64)]);
    assert!(!wrong.status.success());
    assert!(!staged.exists());
    let passed=run("preparar",&pkg,&["--saida",staged.to_str().unwrap()]);
    assert!(passed.status.success(),"{}",String::from_utf8_lossy(&passed.stderr));
    assert!(!sentinel.exists());
    assert_eq!(fs::read(staged.join("ports/felivium/felivium-launcher")).unwrap(),bytes);
    let entry=fs::read_to_string(staged.join("ports/Felivium - teste.sh")).unwrap();
    assert!(entry.contains("exec ./felivium-launcher")&&!entry.contains("touch"));
    assert!(Command::new("/usr/bin/sha256sum").args(["--check","SHA256SUMS"]).current_dir(&staged).output().unwrap().status.success());
    assert!(!run("preparar",&pkg,&["--saida",staged.to_str().unwrap()]).status.success());
    assert_eq!(fs::read(staged.join("ports/felivium/felivium-launcher")).unwrap(),bytes);
}

#[test]
fn rejects_x86_64_truncated_and_symlink_payloads() {
    let temp=Scratch::new();
    let pkg=temp.path("bad");
    fs::create_dir_all(pkg.join("ports/felivium")).unwrap();
    let payload=pkg.join("ports/felivium/felivium-launcher");
    fs::write(&payload,fake_elf(62)).unwrap();
    assert!(!run("verificar",&pkg,&[]).status.success());
    let mut truncated=fake_elf(183);
    truncated.truncate(71);
    fs::write(&payload,truncated).unwrap();
    assert!(!run("verificar",&pkg,&[]).status.success());
    fs::remove_file(&payload).unwrap();
    let external=temp.path("externo");
    fs::write(&external,fake_elf(183)).unwrap();
    #[cfg(unix)] {
        std::os::unix::fs::symlink(external,&payload).unwrap();
        assert!(!run("verificar",&pkg,&[]).status.success());
    }
}

fn hash(path: &Path)->String {
    let result=Command::new("/usr/bin/sha256sum").arg(path).output().unwrap();
    assert!(result.status.success());
    String::from_utf8(result.stdout).unwrap().split_whitespace().next().unwrap().to_string()
}
fn cli(args: &[&str])->Output {
    Command::new(env!("CARGO_BIN_EXE_felivium-connect")).args(args).output().unwrap()
}

#[test]
fn checks_base_image_builds_kit_and_installs_only_ports_on_a_marked_copy() {
    let temp=Scratch::new();
    let img=temp.path("base.img");
    let mut bytes=vec![0u8; 2*1024*1024];
    // A coherent MBR with one Linux partition. It is not a bootable test image.
    bytes[446+4]=0x83;
    bytes[446+8..446+12].copy_from_slice(&2048u32.to_le_bytes());
    bytes[446+12..446+16].copy_from_slice(&1024u32.to_le_bytes());
    bytes[510..512].copy_from_slice(&[0x55,0xaa]);
    fs::write(&img,&bytes).unwrap();
    let checksum=hash(&img);
    let pkg=temp.path("arm pacote");
    fs::create_dir_all(pkg.join("ports/felivium")).unwrap();
    fs::write(pkg.join("ports/felivium/felivium-launcher"),fake_elf(183)).unwrap();
    let kit=temp.path("kit novo");
    let base_args=["--imagem",img.to_str().unwrap(),"--sha256-imagem",&checksum];
    let read=cli(&[vec!["verificar-sistema"],base_args.to_vec()].concat());
    assert!(read.status.success(),"{}",String::from_utf8_lossy(&read.stderr));
    let invalid=cli(&["verificar-sistema","--imagem",img.to_str().unwrap(),"--sha256-imagem",&"0".repeat(64)]);
    assert!(!invalid.status.success());
    let invalid_disk=temp.path("vazio.img");
    fs::write(&invalid_disk,vec![0u8;2*1024*1024]).unwrap();
    assert!(!cli(&["verificar-sistema","--imagem",invalid_disk.to_str().unwrap(),"--sha256-imagem",&hash(&invalid_disk)]).status.success());
    let invalid_target=cli(&["verificar-sistema","--imagem","/dev/null","--sha256-imagem",&checksum]);
    assert!(!invalid_target.status.success());
    let ready=cli(&[vec!["preparar-sistema"],base_args.to_vec(),vec!["--pacote",pkg.to_str().unwrap(),"--saida",kit.to_str().unwrap()]].concat());
    assert!(ready.status.success(),"{}",String::from_utf8_lossy(&ready.stderr));
    assert_eq!(hash(&kit.join("dArkOSen-base.img")),checksum);
    assert!(kit.join("VERIFICACAO.txt").is_file());
    assert!(kit.join("pacote-shell/ports/Felivium - teste.sh").is_file());

    let work=temp.path("cartao-teste-simulado");
    fs::create_dir_all(work.join("ports")).unwrap();
    fs::write(work.join("save-existente"),b"preservar").unwrap();
    let install=["instalar-shell","--kit",kit.to_str().unwrap(),"--roms",work.to_str().unwrap()];
    assert!(cli(&install).status.success());
    assert!(!work.join("ports/felivium").exists());
    let apply=[install.to_vec(),vec!["--confirmar-cartao-teste"]].concat();
    assert!(!cli(&apply).status.success());
    assert!(!work.join("ports/felivium").exists());
    fs::write(work.join(".felivium-cartao-teste"),b"FELIVIUM-COPIA-DE-TESTE\n").unwrap();
    let deployed=cli(&apply);
    assert!(deployed.status.success(),"{}",String::from_utf8_lossy(&deployed.stderr));
    assert!(!cli(&apply).status.success());
    assert_eq!(fs::read(work.join("save-existente")).unwrap(),b"preservar");
    assert_eq!(hash(&img),checksum);
}
