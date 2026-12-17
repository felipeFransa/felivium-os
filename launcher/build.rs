use std::{env, fs, io, path::{Path, PathBuf}};

fn main() -> io::Result<()> {
    let source = Path::new("assets/conquistas-minish.rgb");
    println!("cargo:rerun-if-changed={}", source.display());
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo provides OUT_DIR"));
    let bytes = match fs::read(source) {
        Ok(bytes) if bytes.len() == 277 * 88 * 3 => bytes,
        Ok(_) => return Err(io::Error::new(io::ErrorKind::InvalidData, "arte opcional tem tamanho inválido")),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(err) => return Err(err),
    };
    fs::write(out.join("conquistas-minish.rgb"), bytes)
}
