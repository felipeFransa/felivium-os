mod system_install;

use std::{
    env, fs::{self, File, OpenOptions}, io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf}, process::{Command, ExitCode, Stdio},
};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

const ENTRY_NAME: &str = "Felivium - teste.sh";
const PAYLOAD: &str = "ports/felivium/felivium-launcher";
const MAX_SIZE: u64 = 64 * 1024 * 1024;
const ENTRY: &str = r#"#!/bin/sh
# Felivium Connect: entrada local de teste. Não substitui o boot.
set -eu
case "$(uname -m)" in
    aarch64|arm64) ;;
    *) printf '%s\n' "Felivium requer Linux ARM64." >&2; exit 1 ;;
esac
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$here/felivium"
exec ./felivium-launcher
"#;

const HELP: &str = "\
Felivium Connect 0.1 — preparação local do instalador
  verificar --pacote PASTA [--sha256 HASH]
  preparar  --pacote PASTA --saida PASTA_NOVA [--sha256 HASH]
  listar-discos
  verificar-sistema --imagem BASE.img --sha256-imagem HASH [--pacote PASTA]
  preparar-sistema  --imagem BASE.img --sha256-imagem HASH --pacote PASTA --saida PASTA_NOVA
  instalar-shell    --kit PASTA --roms COPIA [--confirmar-cartao-teste]

O pacote é a pasta produzida pelo gerador Ports do Felivium.
Verificar só lê dados. Preparar copia somente o executável ARM64,
gera a entrada Ports a partir do Connect e confere a cópia com SHA-256.
Não grava imagem em dispositivos, não formata e não roda nada do pacote.";

struct Package {
    executable: PathBuf,
    root: PathBuf,
    size: u64,
    sha256: String,
}
fn bad(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}
fn read_u16(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(data[offset..offset+2].try_into().unwrap())
}
fn read_u32(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset+4].try_into().unwrap())
}
fn read_u64(data: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(data[offset..offset+8].try_into().unwrap())
}

fn validate_arm64(file: &mut File, size: u64) -> io::Result<()> {
    let mut header=[0u8;64];
    if size>MAX_SIZE || file.read_exact(&mut header).is_err() {
        return Err(bad("Executável ausente, truncado ou maior que 64 MiB."));
    }
    if &header[..7]!=b"\x7fELF\x02\x01\x01" || read_u16(&header,18)!=183 ||
        !matches!(read_u16(&header,16),2|3) || read_u32(&header,20)!=1 || read_u16(&header,52)!=64 {
        return Err(bad("O pacote precisa conter um executável ELF AArch64, não o launcher do PC."));
    }
    let offset=read_u64(&header,32);
    let entsize=u64::from(read_u16(&header,54));
    let count=u64::from(read_u16(&header,56));
    if offset<64 || count==0 || count>1024 || entsize!=56 || offset.checked_add(entsize*count).is_none_or(|end|end>size) {
        return Err(bad("Cabeçalho incompleto: tabela de segmentos ELF inválida."));
    }
    let entry=read_u64(&header,24);
    if entry==0 { return Err(bad("ELF sem ponto de entrada.")); }
    file.seek(SeekFrom::Start(offset))?;
    let mut executable=false;
    for _ in 0..count {
        let mut segment=[0u8;56];
        file.read_exact(&mut segment)?;
        if read_u32(&segment,0)!=1 {continue;} // PT_LOAD
        let flags=read_u32(&segment,4);
        let start=read_u64(&segment,16);
        let length=read_u64(&segment,32);
        let offset=read_u64(&segment,8);
        if offset.checked_add(length).is_none_or(|end|end>size) {
            return Err(bad("Segmento ELF truncado."));
        }
        executable |= flags & 1 != 0 && entry>=start && entry-start<length;
    }
    if !executable {return Err(bad("O ponto de entrada não está em um segmento executável."));}
    Ok(())
}

fn valid_hash(hash: &str) -> bool {
    hash.len()==64 && hash.as_bytes().iter().all(u8::is_ascii_hexdigit)
}

fn digest(file: File) -> io::Result<String> {
    // Use the system implementation without a shell, filename parsing, or dependencies.
    let result=Command::new("/usr/bin/sha256sum").arg("-").stdin(Stdio::from(file)).output()?;
    if !result.status.success() { return Err(bad("Não consegui calcular SHA-256.")); }
    let line=std::str::from_utf8(&result.stdout).map_err(|_|bad("Resposta de SHA-256 inválida."))?;
    let hash=line.split_whitespace().next().filter(|hash|valid_hash(hash))
        .ok_or_else(||bad("Resposta de SHA-256 inválida."))?;
    Ok(hash.to_string())
}

fn inspect(root: &Path, expected: Option<&str>) -> io::Result<Package> {
    let base=root.canonicalize()?;
    if !base.is_dir() {return Err(bad("Informe a pasta do pacote, não um dispositivo ou imagem."));}
    // Fixed payload path, and every component must be a real directory or file.
    let mut path=base.clone();
    for (i,part) in PAYLOAD.split('/').enumerate() {
        path.push(part);
        let meta=fs::symlink_metadata(&path)?;
        if (i<2 && !meta.is_dir()) || (i==2 && !meta.is_file()) {
            return Err(bad("O pacote não pode usar links ou arquivos especiais no executável."));
        }
    }
    let mut file=File::open(&path)?;
    let size=file.metadata()?.len();
    validate_arm64(&mut file,size)?;
    let sha256=digest(File::open(&path)?)?;
    if expected.is_some_and(|hash|!hash.eq_ignore_ascii_case(&sha256)) {
        return Err(bad("SHA-256 do executável não confere com o fornecido."));
    }
    Ok(Package { executable:path, root:base, size, sha256 })
}

fn create_file(path: &Path) -> io::Result<File> {
    OpenOptions::new().create_new(true).write(true).open(path)
}

#[cfg(unix)]
fn make_executable(file: &File) -> io::Result<()> { file.set_permissions(fs::Permissions::from_mode(0o755)) }
#[cfg(not(unix))]
fn make_executable(_: &File) -> io::Result<()> { Ok(()) }

fn stage(package: &Package, out: &Path) -> io::Result<PathBuf> {
    let name=out.file_name().ok_or_else(||bad("Informe uma pasta de saída nova."))?;
    let parent=out.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new(".")).canonicalize()?;
    let destination=parent.join(name);
    let blocked=["/dev","/proc","/sys","/run","/media","/mnt","/boot"];
    if blocked.iter().any(|folder|destination.starts_with(folder)) || destination.starts_with(&package.root) {
        return Err(bad("Prepare o pacote numa pasta local fora do original e fora do cartão montado."));
    }
    // Fails for existing files, directories, and symlinks. Never replaces user files.
    fs::create_dir(&destination)?;
    let result=(|| -> io::Result<()> {
        let ports=destination.join("ports");
        fs::create_dir(&ports)?;
        fs::create_dir(ports.join("felivium"))?;
        let installed=destination.join(PAYLOAD);
        let mut copied=create_file(&installed)?;
        let copy_size=io::copy(&mut File::open(&package.executable)?.take(MAX_SIZE + 1),&mut copied)?;
        if copy_size!=package.size {return Err(bad("O executável de origem mudou durante a cópia."));}
        make_executable(&copied)?;
        copied.sync_all()?;
        drop(copied);
        if digest(File::open(&installed)?)?!=package.sha256 {
            return Err(bad("O SHA-256 da cópia não confere."));
        }
        let mut digest_file=create_file(&destination.join("SHA256SUMS"))?;
        writeln!(digest_file,"{}  {}",package.sha256,PAYLOAD)?;
        digest_file.sync_all()?;
        // Expose the launch entry only after integrity checks have passed.
        let mut entry=create_file(&ports.join(ENTRY_NAME))?;
        entry.write_all(ENTRY.as_bytes())?;
        make_executable(&entry)?;
        entry.sync_all()?;
        Ok(())
    })();
    if let Err(error)=result {
        // Only remove known paths we could have created in our fresh directory.
        for rel in ["ports/Felivium - teste.sh",PAYLOAD,"SHA256SUMS"] {
            let _=fs::remove_file(destination.join(rel));
        }
        for rel in ["ports/felivium","ports",""] {let _=fs::remove_dir(destination.join(rel));}
        return Err(error);
    }
    Ok(destination)
}

fn run() -> io::Result<()> {
    let mut args=env::args_os().skip(1);
    let Some(command)=args.next() else {println!("{HELP}");return Ok(());};
    if command=="--help" || command=="-h" {println!("{HELP}");return Ok(());}
    let stage_requested=match command.to_str() {
        Some("listar-discos")=>return system_install::list_devices(args),
        Some("instalar-shell")=>return system_install::install_shell(args),
        Some("verificar-sistema")=>return system_install::run(false,args),
        Some("preparar-sistema")=>return system_install::run(true,args),
        Some("verificar")=>false,
        Some("preparar")=>true,
        _=>return Err(bad("Comando desconhecido. Use --help.")),
    };
    let mut input=None;
    let mut output=None;
    let mut expected=None;
    while let Some(arg)=args.next() {
        let value=args.next().ok_or_else(||bad(format!("Valor ausente para {}",arg.to_string_lossy())))?;
        match arg.to_str() {
            Some("--pacote") if input.is_none()=>input=Some(PathBuf::from(value)),
            Some("--saida") if output.is_none() && stage_requested=>output=Some(PathBuf::from(value)),
            Some("--sha256") if expected.is_none()=>{
                let hash=value.into_string().map_err(|_|bad("Hash inválido."))?;
                if !valid_hash(&hash) {return Err(bad("O SHA-256 precisa ter 64 caracteres hexadecimais."));}
                expected=Some(hash);
            }
            _=>return Err(bad(format!("Opção incompatível ou repetida: {}",arg.to_string_lossy()))),
        }
    }
    let root=input.ok_or_else(||bad("Falta --pacote."))?;
    if stage_requested && output.is_none() {return Err(bad("Falta --saida."));}
    let package=inspect(&root,expected.as_deref())?;
    println!("ELF AArch64: {} bytes\nSHA-256: {}",package.size,package.sha256);
    if let Some(out)=output {
        let staged=stage(&package,&out)?;
        println!("Pacote preparado: {}\nNenhum cartão foi gravado.",staged.display());
    } else {
        println!("Verificação local; compatibilidade da imagem ainda precisa ser confirmada no R36H.");
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(())=>ExitCode::SUCCESS,
        Err(e)=>{eprintln!("Felivium Connect: {e}");ExitCode::from(2)}
    }
}
