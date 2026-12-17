use std::{fs::{self, File}, io::{self, Read}, os::unix::fs::DirBuilderExt, path::{Path, PathBuf}, process::Command};

const LAUNCHER_MAX: u64 = 16 * 1024 * 1024;

pub(super) fn package_already_installed() -> bool {
    already_installed(
        Path::new("/roms/felivium/atualizacao"),
        Path::new("/opt/felivium/felivium-launcher"),
        Path::new("/opt/felivium/atualizacoes.pem"),
    ).unwrap_or(false)
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(super) enum PackageState { Desktop, Missing, Unverified, Ready, Installed, DifferentBase, Invalid }

impl PackageState {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Desktop => "Verificação disponível no portátil",
            Self::Missing => "Nenhum pacote completo no cartão",
            Self::Unverified => "Não foi possível verificar o pacote",
            Self::Ready => "Assinatura válida para a versão instalada",
            Self::Installed => "Assinado e já instalado",
            Self::DifferentBase => "Assinado, mas exige outra versão de base",
            Self::Invalid => "Assinatura, manifesto ou arquivo inválido",
        }
    }
}

pub(super) fn local_package_state() -> PackageState {
    if !super::portable_runtime() { return PackageState::Desktop; }
    inspect_package(
        Path::new("/roms/felivium/atualizacao"),
        Path::new("/opt/felivium/felivium-launcher"),
        Path::new("/opt/felivium/atualizacoes.pem"),
    ).unwrap_or(PackageState::Unverified)
}

fn already_installed(package: &Path, installed: &Path, key: &Path) -> io::Result<bool> {
    Ok(inspect_package(package, installed, key)? == PackageState::Installed)
}

fn inspect_package(package: &Path, installed: &Path, key: &Path) -> io::Result<PackageState> {
    use PackageState::*;
    let meta = match fs::symlink_metadata(package) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Missing),
        Err(err) => return Err(err),
    };
    if !meta.is_dir() { return Ok(Invalid); }
    if !fs::symlink_metadata(key).is_ok_and(|meta|meta.is_file()) { return Ok(Unverified); }
    let package_executable = package.join("launcher.elf");
    let manifesto=package.join("manifesto");
    let assinatura=package.join("manifesto.sig");
    for path in [&package_executable, &manifesto, &assinatura] {
        match fs::symlink_metadata(path) {
            Ok(meta) if !meta.is_file() => return Ok(Invalid),
            Ok(_) => {},
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Missing),
            Err(err) => return Err(err),
        }
    }
    if !fs::symlink_metadata(installed).is_ok_and(|m| m.is_file() && m.len()>0 && m.len()<=LAUNCHER_MAX) {
        return Ok(Unverified);
    }
    if !fs::symlink_metadata(&package_executable).is_ok_and(|m|m.len()>0 && m.len()<=LAUNCHER_MAX) {
        return Ok(Invalid);
    }
    let read_invalid = |err:io::Error| if err.kind()==io::ErrorKind::InvalidData {Ok(Invalid)} else {Err(err)};
    let manifest = match bounded_read(&manifesto,512) {Ok(v)=>v,Err(e)=>return read_invalid(e)};
    let signature = match bounded_read(&assinatura,1024) {Ok(v)=>v,Err(e)=>return read_invalid(e)};
    let Some((previous,target))=parse_manifest(&manifest) else {return Ok(Invalid)};
    if previous == target || digest(&package_executable)? != target { return Ok(Invalid); }

    // Read-only diagnosis. The privileged helper still decides if it can install.
    let staged=Scratch::new()?;
    let manifest_path=staged.0.join("manifest");
    let signature_path=staged.0.join("signature");
    fs::write(&manifest_path,&manifest)?;
    fs::write(&signature_path,signature)?;
    let result=Command::new("/usr/bin/openssl").args(["dgst","-sha256","-verify"])
        .arg(key).arg("-signature").arg(signature_path).arg(manifest_path).output()?;
    if !result.status.success() { return Ok(Invalid); }
    let active=digest(installed)?;
    Ok(if active==target {Installed} else if active==previous {Ready} else {DifferentBase})
}

fn bounded_read(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Not a regular file"));
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "File exceeds size limit"));
    }
    Ok(bytes)
}

fn parse_manifest(bytes: &[u8]) -> Option<(&str, &str)> {
    let source = std::str::from_utf8(bytes).ok()?.strip_suffix('\n')?;
    let mut rows = source.split('\n');
    if rows.next()? != "FELIVIUM-LAUNCHER-1" { return None; }
    let previous = rows.next()?;
    let target = rows.next()?;
    let sha = |x: &str| x.len() == 64 && x.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    (rows.next().is_none() && sha(previous) && sha(target)).then_some((previous, target))
}

fn digest(path: &Path) -> io::Result<String> {
    let out = Command::new("/usr/bin/sha256sum").arg("--").arg(path).output()?;
    if !out.status.success() { return Err(io::Error::other("Unable to verify digest")); }
    Ok(String::from_utf8_lossy(&out.stdout).split_whitespace().next().unwrap_or("").to_owned())
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> io::Result<Self> {
        let mut random = [0u8; 16];
        File::open("/dev/urandom")?.read_exact(&mut random)?;
        let suffix = u128::from_ne_bytes(random);
        let path = std::env::temp_dir().join(format!(".felivium-update.{suffix:032x}"));
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_reports_already_installed_for_an_authentic_exact_package() {
        let dir = Scratch::new().unwrap();
        let installed = dir.0.join("installed");
        let private = dir.0.join("test-private.pem");
        let public = dir.0.join("test-public.pem");
        let package = dir.0.join("package");
        fs::create_dir(&package).unwrap();
        let executable = package.join("launcher.elf");
        let sig = package.join("manifesto.sig");
        let manifest = package.join("manifesto");
        let openssl = |args: &[&str]| {
            let r = Command::new("/usr/bin/openssl").args(args).output().unwrap();
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        };
        let p = |x: &PathBuf| -> String { x.to_str().unwrap().to_owned() };
        openssl(&["genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048", "-out", &p(&private)]);
        openssl(&["pkey", "-in", &p(&private), "-pubout", "-out", &p(&public)]);
        fs::write(&executable, b"next").unwrap();
        fs::write(&installed, b"before").unwrap();
        let data = format!("FELIVIUM-LAUNCHER-1\n{}\n{}\n", digest(&installed).unwrap(), digest(&executable).unwrap());
        fs::write(&manifest, &data).unwrap();
        openssl(&["dgst", "-sha256", "-sign", &p(&private), "-out", &p(&sig), &p(&manifest)]);
        let check = || already_installed(&package, &installed, &public).unwrap_or(false);
        assert!(!check(), "valid update not yet installed");
        assert_eq!(inspect_package(&package, &installed, &public).unwrap(), PackageState::Ready);
        fs::write(&installed,b"other").unwrap();
        assert_eq!(inspect_package(&package, &installed, &public).unwrap(), PackageState::DifferentBase);
        fs::write(&installed, b"next").unwrap();
        assert!(check(), "valid update installed");
        assert_eq!(inspect_package(&package, &installed, &public).unwrap(), PackageState::Installed);
        fs::write(&executable, b"modified").unwrap();
        assert!(!check(), "modified executable is refused");
        fs::write(&executable, b"next").unwrap();
        fs::write(&manifest, data.replace("FELIVIUM-LAUNCHER-1", "FELIVIUM-LAUNCHER-2")).unwrap();
        assert!(!check(), "modified manifest is refused");
        fs::write(&manifest, &data).unwrap();
        fs::write(&sig, b"bad signature").unwrap();
        assert!(!check(), "invalid signature is refused");
        assert_eq!(inspect_package(&package, &installed, &public).unwrap(), PackageState::Invalid);
        fs::remove_file(&sig).unwrap();
        assert_eq!(inspect_package(&package, &installed, &public).unwrap(), PackageState::Missing);
        assert_eq!(inspect_package(&package, &installed, &private.with_extension("missing")).unwrap(),
            PackageState::Unverified);
    }
}
