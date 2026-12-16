use super::*;

const BASE_IMAGE: &str = "dArkOSen-base.img";
const VERIFY: &str = "VERIFICACAO.txt";

struct Image {
    path: PathBuf,
    size: u64,
    checksum: String,
    layout: String,
}

fn inspect_image(path: &Path, expected: &str) -> io::Result<Image> {
    let meta=fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len()<512 || meta.len()%512!=0 {
        return Err(bad("Informe um arquivo .img regular e descompactado, sem links nem dispositivos."));
    }
    if !path.extension().is_some_and(|extension|extension.eq_ignore_ascii_case("img")) {
        return Err(bad("Este passo lê só imagem bruta .img, não .xz, .zip ou cartão."));
    }
    let path=path.canonicalize()?;
    let checksum=digest(File::open(&path)?)?;
    if !expected.eq_ignore_ascii_case(&checksum) {return Err(bad("SHA-256 da imagem divergente."));}
    // --verify and --dump are read-only; the input is a regular file, never /dev/....
    let checked=Command::new("/usr/sbin/sfdisk").arg("--verify").arg(&path)
        .env("LC_ALL","C").stdin(Stdio::null()).output()?;
    let listing=Command::new("/usr/sbin/sfdisk").arg("--dump").arg(&path)
        .env("LC_ALL","C").stdin(Stdio::null()).output()?;
    if !checked.status.success() || !listing.status.success() {
        return Err(bad("Tabela de partições ausente ou inválida na imagem."));
    }
    let dump=String::from_utf8_lossy(&listing.stdout);
    let clean=dump.lines().filter_map(|line| {
        if line.starts_with("label:") || line.starts_with("sector-size:") {Some(line.to_string())}
        else {line.split_once(" : ").map(|(_,entry)|entry.trim().to_string())}
    }).collect::<Vec<_>>();
    if !clean.iter().any(|line|line.starts_with("start=")) {
        return Err(bad("Não encontrei partições na imagem."));
    }
    Ok(Image {path,size:meta.len(), checksum,layout:clean.join("\n")})
}

fn local_destination(path: &Path) -> io::Result<PathBuf> {
    let name=path.file_name().ok_or_else(||bad("Informe uma pasta de saída nova."))?;
    let parent=path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new(".")).canonicalize()?;
    let target=parent.join(name);
    if ["/dev","/proc","/sys","/run","/media","/mnt","/boot"].iter().any(|prefix|target.starts_with(prefix)) {
        return Err(bad("Escolha uma pasta local, não um dispositivo ou ponto de montagem de cartão."));
    }
    Ok(target)
}

fn report(image: &Image, package: Option<&Package>) -> String {
    let shell=package.map_or_else(||"Pacote do Shell: ainda não fornecido.".to_string(),|package|
        format!("Shell ELF AArch64: {} bytes\nSHA-256 do Shell: {}",package.size,package.sha256));
    format!(
        "Imagem base: {} bytes\nSHA-256 da imagem: {}\nPartições:\n{}\n\n{shell}\n\
         Verificação de arquivo e tabela de partições, não de boot, revisão do hardware ou compatibilidade do driver.\n\
         Nenhum disco foi selecionado ou gravado.",
        image.size,image.checksum,image.layout,
    )
}

fn prepare(image: &Image, package: &Package, path: &Path) -> io::Result<()> {
    let target=local_destination(path)?;
    if target.starts_with(&package.root) {return Err(bad("A saída precisa ficar fora do pacote original."));}
    fs::create_dir(&target)?;
    let result=(||{
        let copy_path=target.join(BASE_IMAGE);
        let mut copy=create_file(&copy_path)?;
        let mut source=File::open(&image.path)?.take(image.size.saturating_add(1));
        if io::copy(&mut source,&mut copy)?!=image.size {
            return Err(bad("O tamanho da imagem mudou durante a cópia."));
        }
        copy.sync_all()?;
        drop(copy);
        if digest(File::open(&copy_path)?)?!=image.checksum {
            return Err(bad("O SHA-256 da cópia da imagem não confere."));
        }
        stage(package,&target.join("pacote-shell"))?;
        let mut summary=create_file(&target.join(VERIFY))?;
        writeln!(summary,"{}",report(image,Some(package)))?;
        writeln!(summary,"\n\
        1. Confirme a versão da placa e da tela e preserve o cartão original.\n\
        2. Use um cartão separado para gravar a imagem base com uma ferramenta compatível.\n\
        3. Inicialize o dArkOSen uma vez e confirme o perfil de hardware.\n\
        4. Só então instale o pacote-shell/ports na partição de jogos da cópia.\n\
        5. Inicie Felivium pelo menu Ports. A imagem continua sendo a base não modificada.")?;
        summary.sync_all()
    })();
    if result.is_err() {
        for name in [BASE_IMAGE,VERIFY,"pacote-shell/SHA256SUMS","pacote-shell/ports/Felivium - teste.sh",
                     "pacote-shell/ports/felivium/felivium-launcher"] {
            let _=fs::remove_file(target.join(name));
        }
        for name in ["pacote-shell/ports/felivium","pacote-shell/ports","pacote-shell",""] {
            let _=fs::remove_dir(target.join(name));
        }
    } else {
        println!("Kit local criado em {}\nImagem base e pacote Ports verificados. Nenhum cartão gravado.",target.display());
    }
    result
}

pub(super) fn run(write_kit: bool, mut args: impl Iterator<Item=std::ffi::OsString>) -> io::Result<()> {
    let (mut image,mut package,mut out,mut expected,mut shell_hash)=(None,None,None,None,None);
    while let Some(flag)=args.next() {
        let val=args.next().ok_or_else(||bad(format!("Falta valor para {}",flag.to_string_lossy())))?;
        match flag.to_str() {
            Some("--imagem") if image.is_none()=>image=Some(PathBuf::from(val)),
            Some("--pacote") if package.is_none()=>package=Some(PathBuf::from(val)),
            Some("--saida") if out.is_none() && write_kit=>out=Some(PathBuf::from(val)),
            Some("--sha256-imagem") | Some("--sha256-pacote")=>{
                let hash=val.into_string().ok().filter(|hash|valid_hash(hash)).ok_or_else(||bad("Informe um SHA-256 de 64 caracteres hexadecimais."))?;
                let slot=if flag=="--sha256-imagem" {&mut expected} else {&mut shell_hash};
                if slot.replace(hash).is_some() {return Err(bad("Opção SHA-256 repetida."));}
            }
            _=>return Err(bad(format!("Opção incompatível ou repetida: {}",flag.to_string_lossy()))),
        }
    }
    let expected=expected.ok_or_else(||bad("Falta --sha256-imagem da fonte confiável."))?;
    let path=image.ok_or_else(||bad("Falta --imagem."))?;
    if write_kit && (package.is_none() || out.is_none()) {return Err(bad("Preparar o sistema exige --pacote ARM64 e --saida."));}
    if shell_hash.is_some() && package.is_none() {return Err(bad("--sha256-pacote exige --pacote."));}
    // Stop before scanning a large image if the requested launcher is invalid.
    let shell=package.as_deref().map(|path|inspect(path,shell_hash.as_deref())).transpose()?;
    let image=inspect_image(&path,&expected)?;
    println!("{}",report(&image,shell.as_ref()));
    match (write_kit,shell.as_ref(),out) {
        (true,Some(shell),Some(path))=>prepare(&image,shell,&path),
        _=>Ok(()),
    }
}

pub(super) fn list_devices(mut args: impl Iterator<Item=std::ffi::OsString>) -> io::Result<()> {
    if args.next().is_some() {return Err(bad("listar-discos não recebe argumentos."));}
    let output=Command::new("/usr/bin/lsblk").args([
        "--paths","--exclude","7","--output","NAME,TYPE,TRAN,RM,RO,SIZE,MODEL,MOUNTPOINTS",
    ]).stdin(Stdio::null()).output()?;
    if !output.status.success() {return Err(bad("Não consegui ler a lista de discos."));}
    print!("{}",String::from_utf8_lossy(&output.stdout));
    println!("Só leitura. O Connect não escolhe nem grava um destino.");
    Ok(())
}

const WORK_COPY: &str=".felivium-cartao-teste";
const WORK_ID: &[u8]=b"FELIVIUM-COPIA-DE-TESTE\n";

pub(super) fn install_shell(mut args: impl Iterator<Item=std::ffi::OsString>) -> io::Result<()> {
    let (mut kit,mut roms,mut apply)=(None,None,false);
    while let Some(option)=args.next() {
        match option.to_str() {
            Some("--kit") if kit.is_none()=>kit=Some(PathBuf::from(args.next().ok_or_else(||bad("Falta valor para --kit."))?)),
            Some("--roms") if roms.is_none()=>roms=Some(PathBuf::from(args.next().ok_or_else(||bad("Falta valor para --roms."))?)),
            Some("--confirmar-cartao-teste") if !apply=>apply=true,
            _=>return Err(bad("Opção incompatível ou repetida.")),
        }
    }
    let kit=kit.ok_or_else(||bad("Falta --kit."))?.canonicalize()?;
    let work=roms.ok_or_else(||bad("Falta --roms."))?;
    if !fs::symlink_metadata(&work)?.is_dir() { return Err(bad("A pasta de destino não pode ser um link.")); }
    let work=work.canonicalize()?;
    if work==Path::new("/") || work.starts_with("/boot") || work.starts_with("/dev")
        || work.starts_with("/sys") || work.starts_with("/proc") || work.starts_with(&kit) {
        return Err(bad("Selecione a pasta de jogos da cópia, não o disco, boot ou kit."));
    }
    let package_root=kit.join("pacote-shell");
    if !fs::symlink_metadata(&package_root)?.is_dir() {return Err(bad("O kit não contém um pacote Shell regular."));}
    let manifest=package_root.join("SHA256SUMS");
    if !fs::symlink_metadata(&manifest)?.is_file() {return Err(bad("Checksum do pacote não é arquivo regular."));}
    let mut contents=String::new();
    File::open(manifest)?.take(512).read_to_string(&mut contents)?;
    let (hash,path)=contents.trim_end().split_once("  ").ok_or_else(||bad("Checksum do kit inválido."))?;
    if !valid_hash(hash) || path!=PAYLOAD {return Err(bad("Checksum do kit inválido."));}
    let package=inspect(&package_root,Some(hash))?;
    let ports=work.join("ports");
    if !fs::symlink_metadata(&ports)?.is_dir() {return Err(bad("Pasta Ports real não encontrada na cópia."));}
    let entry=ports.join(ENTRY_NAME);
    let payload=ports.join("felivium");
    if read_exists(&entry)? || read_exists(&payload)? {
        return Err(bad("Já existe uma instalação Felivium no destino; este fluxo não sobrescreve."));
    }
    println!("Destino: {}\nApenas ports/{ENTRY_NAME} e ports/felivium/felivium-launcher.",work.display());
    if !apply {
        println!("Prévia: nada foi copiado.");
        return Ok(());
    }
    let marker=work.join(WORK_COPY);
    if !fs::symlink_metadata(&marker).is_ok_and(|meta|meta.is_file() && meta.len()==WORK_ID.len() as u64) ||
        fs::read(&marker)?!=WORK_ID {
        return Err(bad("A cópia não foi marcada manualmente como cartão de teste; não copiei nada."));
    }

    fs::create_dir(&payload)?;
    let binary=payload.join("felivium-launcher");
    let mut created_entry=false;
    let result=(||{
        let mut file=create_file(&binary)?;
        let copied=io::copy(&mut File::open(&package.executable)?.take(MAX_SIZE+1),&mut file)?;
        if copied!=package.size {return Err(bad("O executável mudou durante a cópia."));}
        make_executable(&file)?;
        file.sync_all()?;
        drop(file);
        if digest(File::open(&binary)?)?!=package.sha256 {return Err(bad("SHA-256 da cópia divergente."));}
        let mut script=create_file(&entry)?;
        created_entry=true;
        script.write_all(ENTRY.as_bytes())?;
        make_executable(&script)?;
        script.sync_all()
    })();
    if result.is_err() {
        if created_entry {let _=fs::remove_file(&entry);}
        let _=fs::remove_file(&binary);
        let _=fs::remove_dir(&payload);
    } else {
        println!("Shell copiado e verificado na cópia de teste. Boot original mantido.");
    }
    result
}

fn read_exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_)=>Ok(true),
        Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(false),
        Err(e)=>Err(e),
    }
}
