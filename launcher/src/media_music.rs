//! Local, streaming PCM WAV and MP3 playback. No global configuration or external player.
use sdl2::{AudioSubsystem, audio::{AudioQueue, AudioSpecDesired, AudioStatus}};
use std::{fs::File, io::{self, Read, Seek, SeekFrom}, path::{Path, PathBuf}};

const CHUNK: usize = 4096;
const MAX_QUEUE: u32 = 16 * 1024;
type Result<T> = std::result::Result<T, String>;
pub(super) const MP3_ENABLED: bool = option_env!("FELIVIUM_MUSIC_MP3").is_some();

#[derive(Default)]
pub struct MediaMusic(Option<Playing>);

struct Playing {
    audio: AudioQueue<i16>,
    source: Source,
    exhausted: bool,
    path: PathBuf,
    paused: bool,
    rate: u32,
    channels: u32,
    written_bytes: u64,
    length_bytes: Option<u64>,
}

enum Source {
    Wav { file: File, left: u32 },
    Mp3(mp3::Decoder),
}

impl Source {
    fn open(path: &Path) -> Result<(Self, i32, u8)> {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp3")) {
            if !MP3_ENABLED && !cfg!(test) {return Err("Esta versão usa WAV PCM.".into());}
            let (decoder, rate, channels) = mp3::Decoder::open(path)?;
            return Ok((Self::Mp3(decoder), rate, channels));
        }
        let mut file = File::open(path).map_err(|e| e.to_string())?;
        let len = file.metadata().map_err(|e| e.to_string())?.len();
        let spec = wav(&mut file, len).map_err(|e| e.to_string())?;
        file.seek(SeekFrom::Start(spec.offset)).map_err(|e| e.to_string())?;
        Ok((Self::Wav { file, left: spec.size }, spec.rate, spec.channels))
    }

    fn read(&mut self, samples: &mut [i16; CHUNK / 2]) -> Result<usize> {
        match self {
            Self::Wav { file, left } => {
                let mut bytes = [0; CHUNK];
                let n = (*left).min(CHUNK as u32) as usize;
                file.read_exact(&mut bytes[..n]).map_err(|e| e.to_string())?;
                for (out, pair) in samples.iter_mut().zip(bytes[..n].chunks_exact(2)) {
                    *out = i16::from_le_bytes([pair[0], pair[1]]);
                }
                *left -= n as u32;
                Ok(n / 2)
            }
            Self::Mp3(decoder) => decoder.read(samples),
        }
    }
}

pub(super) fn smoke_decode(path:&Path)->Result<()> {
    let (mut source,rate,channels)=Source::open(path)?;
    let mut data=[0i16;CHUNK/2];
    let mut total=0usize;
    let mut signal=false;
    loop {
        let n=source.read(&mut data)?;
        if n==0{break;}
        total+=n;
        signal|=data[..n].iter().any(|&v|v!=0);
        if total>rate as usize*usize::from(channels)*10{return Err("Faixa de teste longa demais.".into());}
    }
    if total==0 || !signal {return Err("A faixa de teste não tem amostras audíveis.".into());}
    println!("Felivium: decodificação concluída ({rate} Hz, {channels} canal/is, {total} amostras).");
    Ok(())
}

// mpg123 is already part of the target firmware's audio runtime. Loading it
// only for MP3 keeps WAV playback usable on machines without that library.
mod mp3 {
    use super::{Path, Result};
    use std::{
        ffi::{CStr, CString, c_char, c_int, c_long, c_void},
        os::unix::ffi::OsStrExt,
        ptr::{self, NonNull},
    };

    const OK: c_int = 0;
    const NEW_FORMAT: c_int = -11;
    const DONE: c_int = -12;
    const SIGNED_16: c_int = 0xd0;
    type Open = unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int;
    type Delete = unsafe extern "C" fn(*mut c_void);
    type GetFormat = unsafe extern "C" fn(*mut c_void, *mut c_long, *mut c_int, *mut c_int) -> c_int;
    type Read = unsafe extern "C" fn(*mut c_void, *mut u8, usize, *mut usize) -> c_int;

    #[link(name = "dl")]
    unsafe extern "C" {
        fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
        fn dlclose(lib: *mut c_void) -> c_int;
    }

    struct Library(NonNull<c_void>);

    impl Library {
        fn sym(&self, name: &CStr) -> Result<NonNull<c_void>> {
            NonNull::new(unsafe { dlsym(self.0.as_ptr(), name.as_ptr()) })
                .ok_or_else(|| "Decodificador MP3 incompatível.".into())
        }
    }

    impl Drop for Library {
        fn drop(&mut self) { unsafe { dlclose(self.0.as_ptr()); } }
    }

    pub(super) struct Decoder {
        _library: Library,
        handle: NonNull<c_void>,
        delete: Delete,
        get_format: GetFormat,
        decode: Read,
        format: (i32, u8),
        done: bool,
    }

    impl Decoder {
        pub(super) fn open(path: &Path) -> Result<(Self, i32, u8)> {
            let path = CString::new(path.as_os_str().as_bytes())
                .map_err(|_| "Caminho MP3 inválido.")?;
            let lib = Library(NonNull::new(unsafe { dlopen(c"libmpg123.so.0".as_ptr(), 2) })
                .ok_or("Decodificador MP3 indisponível (libmpg123.so.0).")?);
            macro_rules! symbol {
                ($name:literal, $ty:ty) => {{
                    // POSIX defines dlsym() results for function-pointer use.
                    let symbol = lib.sym($name)?;
                    unsafe { std::mem::transmute::<*mut c_void, $ty>(symbol.as_ptr()) }
                }};
            }
            let init = symbol!(c"mpg123_init", unsafe extern "C" fn() -> c_int);
            let new = symbol!(c"mpg123_new", unsafe extern "C" fn(*const c_char, *mut c_int) -> *mut c_void);
            let open = symbol!(c"mpg123_open", Open);
            let delete = symbol!(c"mpg123_delete", Delete);
            let get_format = symbol!(c"mpg123_getformat", GetFormat);
            let decode = symbol!(c"mpg123_read", Read);
            if unsafe { init() } != OK { return Err("Não foi possível iniciar o decodificador MP3.".into()); }
            let handle = NonNull::new(unsafe { new(ptr::null(), ptr::null_mut()) })
                .ok_or("Não foi possível criar o decodificador MP3.")?;
            let mut out = Self { _library: lib, handle, delete, get_format, decode, format: (0, 0), done: false };
            if unsafe { open(handle.as_ptr(), path.as_ptr()) } != OK {
                return Err("Não foi possível abrir o MP3.".into());
            }
            out.format = out.format()?;
            let (rate, channels) = out.format;
            Ok((out, rate, channels))
        }

        fn format(&self) -> Result<(i32, u8)> {
            let (mut rate, mut channels, mut encoding) = (0, 0, 0);
            if unsafe { (self.get_format)(self.handle.as_ptr(), &mut rate, &mut channels, &mut encoding) } != OK
                || !(8000..=96000).contains(&rate) || !(1..=2).contains(&channels) || encoding != SIGNED_16
            { return Err("Formato de áudio MP3 inválido ou não suportado.".into()); }
            Ok((rate as i32, channels as u8))
        }

        pub(super) fn read(&mut self, buf: &mut [i16]) -> Result<usize> {
            if self.done { return Ok(0); }
            let bytes = std::mem::size_of_val(buf);
            for _ in 0..4 {
                let mut actual = 0;
                // mpg123 outputs native-endian signed i16 into aligned storage.
                let code = unsafe { (self.decode)(self.handle.as_ptr(), buf.as_mut_ptr().cast(), bytes, &mut actual) };
                if actual > bytes || actual % (usize::from(self.format.1) * 2) != 0 {
                    return Err("Quadro MP3 inválido.".into());
                }
                match code {
                    DONE => self.done = true,
                    OK => {}
                    NEW_FORMAT if self.format()? == self.format => {}
                    NEW_FORMAT => return Err("O MP3 mudou de formato durante a reprodução.".into()),
                    _ => return Err("Não foi possível continuar a leitura do MP3.".into()),
                }
                if actual != 0 || self.done { return Ok(actual / 2); }
            }
            Err("A leitura do MP3 não avançou.".into())
        }
    }

    impl Drop for Decoder {
        fn drop(&mut self) { unsafe { (self.delete)(self.handle.as_ptr()); } }
    }
}

#[derive(Debug)]
struct Wav {
    rate: i32,
    channels: u8,
    offset: u64,
    size: u32,
}

fn wav(file: &mut (impl Read + Seek), len: u64) -> io::Result<Wav> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Use um WAV PCM de 16 bits, mono ou estéreo.");
    let mut header = [0; 12];
    file.read_exact(&mut header)?;
    if &header[..4] != b"RIFF" || &header[8..] != b"WAVE" { return Err(invalid()); }
    let u32le = |s: &[u8]| u32::from_le_bytes(s.try_into().unwrap());
    let u16le = |s: &[u8]| u16::from_le_bytes(s.try_into().unwrap());
    let end = len.min(8 + u64::from(u32le(&header[4..8])));
    let mut pos = 12;
    let mut format = None;
    let mut data = None;
    while pos + 8 <= end && (format.is_none() || data.is_none()) {
        file.seek(SeekFrom::Start(pos))?;
        let mut chunk = [0; 8];
        file.read_exact(&mut chunk)?;
        let size = u32le(&chunk[4..]);
        let offset = pos + 8;
        if offset + u64::from(size) > end { return Err(invalid()); }
        match &chunk[..4] {
            b"fmt " if size >= 16 => {
                let mut fmt = [0; 16];
                file.read_exact(&mut fmt)?;
                let channels = u16le(&fmt[2..4]);
                let rate = u32le(&fmt[4..8]);
                if u16le(&fmt[..2]) != 1 || !(1..=2).contains(&channels)
                    || !(8000..=96000).contains(&rate) || u16le(&fmt[14..]) != 16
                    || u16le(&fmt[12..14]) != channels * 2
                { return Err(invalid()); }
                format = Some((channels as u8, rate as i32));
            }
            b"data" => data = Some((offset, size)),
            _ => {}
        }
        pos = offset + u64::from(size) + u64::from(size % 2);
    }
    let (channels, rate) = format.ok_or_else(invalid)?;
    let (offset, size) = data.ok_or_else(invalid)?;
    if size == 0 || size % (u32::from(channels) * 2) != 0 { return Err(invalid()); }
    Ok(Wav { rate, channels, offset, size })
}

impl MediaMusic {
    pub fn play(&mut self, audio: &AudioSubsystem, path: &Path) -> Result<()> {
        let (source, rate, channels) = Source::open(path)?;
        self.stop();
        let length_bytes=match &source {Source::Wav{left,..}=>Some(u64::from(*left)),_=>None};
        let device = audio.open_queue::<i16, _>(None, &AudioSpecDesired {
            freq: Some(rate), channels: Some(channels), samples: Some(1024),
        })?;
        self.0 = Some(Playing { audio: device, source, exhausted: false, path: path.to_owned(), paused: false,
            rate:rate as u32,channels:u32::from(channels),written_bytes:0,length_bytes });
        self.update()?;
        if let Some(play) = &self.0 { play.audio.resume(); }
        Ok(())
    }

    // Refill in the event loop without forcing the UI to redraw.
    pub fn update(&mut self) -> Result<()> {
        let result = if let Some(play) = &mut self.0 {
            play.refill()
        } else {
            return Ok(());
        };
        match result {
            Ok(false) => self.stop(),
            Err(_) => self.stop(),
            Ok(true) => {}
        }
        result.map(|_| ())
    }

    pub fn toggle_pause(&mut self) {
        let Some(play) = &mut self.0 else { return };
        if play.paused { play.audio.resume(); } else { play.audio.pause(); }
        play.paused = !play.paused;
    }
    pub fn stop(&mut self) { self.0 = None; }
    pub fn is_playing(&self) -> bool {
        self.0.as_ref().is_some_and(|p| p.audio.status() == AudioStatus::Playing)
    }
    pub fn is_paused(&self) -> bool { self.0.as_ref().is_some_and(|p| p.paused) }
    pub fn path(&self) -> Option<&Path> { self.0.as_ref().map(|p| p.path.as_path()) }
    pub(super) fn progress_ms(&self)->(u64,Option<u64>){
        let Some(p)=&self.0 else{return (0,None);};
        let per_sec=u64::from(p.rate*p.channels*2);
        let played=p.written_bytes.saturating_sub(u64::from(p.audio.size()));
        (played*1000/per_sec,p.length_bytes.map(|bytes|bytes*1000/per_sec))
    }

}

impl Playing {
    fn refill(&mut self) -> Result<bool> {
        if self.paused { return Ok(true); }
        let mut samples = [0; CHUNK / 2];
        while !self.exhausted && self.audio.size() <= MAX_QUEUE - CHUNK as u32 {
            let n = self.source.read(&mut samples)?;
            if n == 0 {
                self.exhausted = true;
            } else {
                self.audio.queue_audio(&samples[..n])?;
                self.written_bytes+=n as u64*2;
            }
        }
        Ok(!self.exhausted || self.audio.size() != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Cursor, sync::Mutex};
    static AUDIO_TEST: Mutex<()> = Mutex::new(());

    fn sample() -> Vec<u8> {
        let count = 8000u32;
        let mut bytes = b"RIFF".to_vec();
        bytes.extend((46 + count * 2).to_le_bytes());
        bytes.extend(b"WAVEJUNK\x01\0\0\0Z\0fmt \x10\0\0\0\x01\0\x01\0");
        bytes.extend(8000u32.to_le_bytes());
        bytes.extend(16000u32.to_le_bytes());
        bytes.extend(b"\x02\0\x10\0data");
        bytes.extend((count * 2).to_le_bytes());
        for i in 0..count { bytes.extend(((i % 40) as i16 * 50).to_le_bytes()); }
        bytes
    }

    #[test]
    fn parses_padded_wav_and_rejects_truncation() {
        let bytes = sample();
        let len = bytes.len() as u64;
        let mut file = Cursor::new(bytes);
        let spec = wav(&mut file, len).unwrap();
        assert_eq!((spec.rate, spec.channels, spec.size), (8000, 1, 16000));
        file.set_position(0);
        assert!(wav(&mut file, len - 1).is_err());
    }

    #[test]
    fn real_mp3_decodes_samples_and_plays_with_dummy_audio() {
        let Some(path) = std::env::var_os("FELIVIUM_TEST_MP3").map(PathBuf::from) else { return };
        assert_eq!(std::env::var("SDL_AUDIODRIVER").as_deref(), Ok("dummy"));
        let (mut source, rate, channels) = Source::open(&path).unwrap();
        let (mut buffer, mut audible) = ([0; CHUNK / 2], false);
        let mut count = 0;
        loop {
            let n = source.read(&mut buffer).unwrap();
            if n == 0 { break; }
            count += n;
            audible |= buffer[..n].iter().any(|x| x.unsigned_abs() > 50);
        }
        assert!(audible && count >= rate as usize * channels as usize / 2);
        let _audio_lock = AUDIO_TEST.lock().unwrap();
        let sdl = sdl2::init().unwrap();
        let audio = sdl.audio().unwrap();
        let mut player = MediaMusic::default();
        player.play(&audio, &path).unwrap();
        assert!(player.is_playing());
        assert_eq!(player.path(), Some(path.as_path()));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
        while player.path().is_some() && std::time::Instant::now() < deadline {
            player.update().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(player.path().is_none());
    }

    // Run only with SDL_AUDIODRIVER=dummy; never touches real audio.
    #[test]
    fn dummy_queue_play_pause_and_finish() {
        if std::env::var("SDL_AUDIODRIVER").as_deref() != Ok("dummy") { return; }
        let path = std::env::temp_dir().join(format!("felivium-music-{}.wav", std::process::id()));
        std::fs::write(&path, sample()).unwrap();
        let _audio_lock = AUDIO_TEST.lock().unwrap();
        let sdl = sdl2::init().unwrap();
        let audio = sdl.audio().unwrap();
        let mut player = MediaMusic::default();
        player.play(&audio, &path).unwrap();
        assert_eq!(player.path(), Some(path.as_path()));
        assert!(player.is_playing());
        player.toggle_pause();
        assert!(player.is_paused());
        player.update().unwrap();
        player.toggle_pause();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while player.path().is_some() && std::time::Instant::now() < deadline {
            player.update().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        std::fs::remove_file(&path).unwrap();
        assert!(player.path().is_none());
    }
}
