use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path},
    process::{Command, Stdio},
};

const SCRIPT_MAX: u64 = 64 * 1024;

pub(super) fn command(root: &Path, entry: &Path, sha256: &str) -> Result<Command, String> {
    if sha256.len() != 64 || !sha256.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) {
        return Err("SHA-256 do port não foi informado corretamente.".into());
    }
    let mut parts = entry.components();
    let (Some(Component::Normal(folder)), Some(Component::Normal(script)), None) =
        (parts.next(), parts.next(), parts.next()) else {
            return Err("Caminho do port não permitido.".into());
        };
    if !folder.to_str().is_some_and(|s| (1..=64).contains(&s.len()) &&
        s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'))
        || script != "iniciar.sh" || entry != Path::new(folder).join(script) {
        return Err("Use <pasta>/iniciar.sh para cadastrar o port.".into());
    }
    let expected = root.join(entry);
    let actual = expected.canonicalize().map_err(|_| "Port não foi instalado na pasta do Felivium.")?;
    let path_is_regular = fs::symlink_metadata(&expected).is_ok_and(|m| m.is_file());
    if actual != expected || !path_is_regular {
        return Err("Atalhos e arquivos fora da pasta de ports não são permitidos.".into());
    }
    let mut bytes = Vec::new();
    File::open(&actual).and_then(|f|f.take(SCRIPT_MAX + 1).read_to_end(&mut bytes))
        .map_err(|_| "Não consegui ler o início do port.")?;
    if bytes.is_empty() || bytes.len() as u64 > SCRIPT_MAX || bytes.contains(&0) {
        return Err("Script de início do port inválido ou maior que 64 KiB.".into());
    }
    if let Ok(hash) = digest(&bytes) {
        if hash != sha256 { return Err("O início do port foi alterado depois do cadastro.".into()); }
    } else {
        return Err("Não consegui conferir o SHA-256 do port.".into());
    }
    let text = String::from_utf8(bytes).map_err(|_|"O script do port precisa estar em UTF-8.")?;
    if !text.starts_with("#!/bin/bash\n") && !text.starts_with("#!/usr/bin/env bash\n") {
        return Err("O início do port precisa declarar Bash.".into());
    }
    let mut cmd = Command::new("/usr/bin/bash");
    // Execute the exact checked bytes, not a second read of a removable file.
    // Set $0 and cwd for ports that load neighbouring data. No user arguments,
    // inherited startup scripts, privilege elevation, or recovery integration.
    cmd.args(["--noprofile", "--norc", "-c", &text])
        .arg(&actual).current_dir(root.join(folder)).stdin(Stdio::null())
        .env_remove("BASH_ENV").env_remove("ENV");
    Ok(cmd)
}

fn digest(bytes: &[u8]) -> std::io::Result<String> {
    let mut child = Command::new("/usr/bin/sha256sum").stdin(Stdio::piped()).stdout(Stdio::piped())
        .stderr(Stdio::null()).spawn()?;
    let input = child.stdin.take().expect("sha256sum stdin");
    let write = write_and_close(input, bytes);
    let out = child.wait_with_output()?;
    write?;
    if !out.status.success() { return Err(std::io::Error::other("sha256sum failed")); }
    let text = String::from_utf8_lossy(&out.stdout);
    text.split_whitespace().next().map(str::to_owned)
        .ok_or_else(|| std::io::Error::other("no digest"))
}

fn write_and_close(mut input: impl Write, bytes: &[u8]) -> std::io::Result<()> {
    input.write_all(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    #[test]
    fn rejects_unapproved_ports_before_executing() {
        let temp = std::env::temp_dir().join(format!("felivium-ports-test-{}", std::process::id()));
        fs::create_dir(&temp).unwrap();
        let temp = temp.canonicalize().unwrap();
        let bundle = temp.join("demo");
        fs::create_dir(&bundle).unwrap();
        let code = b"#!/bin/bash\nprintf ok > teste.txt\n";
        let hash = digest(code).unwrap();
        let entry = Path::new("demo/iniciar.sh");
        fs::write(temp.join(entry), code).unwrap();
        assert!(command(&temp, entry, &"a".repeat(64)).is_err());
        assert!(command(&temp, Path::new("demo/../demo/iniciar.sh"), &hash).is_err());
        assert!(command(&temp, Path::new("demo/helper.sh"), &hash).is_err());
        assert!(command(&temp, &temp.join(entry), &hash).is_err());
        symlink(&bundle, temp.join("atalho")).unwrap();
        assert!(command(&temp, Path::new("atalho/iniciar.sh"), &hash).is_err());
        assert!(!bundle.join("teste.txt").exists());
        let mut cmd = command(&temp, entry, &hash).unwrap();
        assert!(cmd.status().unwrap().success());
        assert_eq!(fs::read_to_string(bundle.join("teste.txt")).unwrap(),"ok");
        fs::remove_dir_all(&temp).unwrap();
    }
}
