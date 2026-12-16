// Phase 2: read-only OS integration. No subprocesses, sudo, or hardware writes.
use std::{fs, path::{Path, PathBuf}, time::{Duration, Instant}};

const PERIOD: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cpu { total: u64, idle: u64 }

fn cpu_totals(text: &str) -> Option<Cpu> {
    let mut fields = text.lines().next()?.split_whitespace();
    if fields.next()? != "cpu" { return None; }
    let mut values = [0u64; 8];
    for (i, entry) in fields.take(8).enumerate() {
        values[i] = entry.parse().ok()?;
    }
    let total = values.into_iter().try_fold(0u64, u64::checked_add)?;
    Some(Cpu { total, idle: values[3].checked_add(values[4])? })
}

fn cpu_usage(previous: Cpu, now: Cpu) -> Option<u8> {
    let delta = now.total.checked_sub(previous.total)?;
    let idle = now.idle.checked_sub(previous.idle)?;
    if delta == 0 || idle > delta { return None; }
    Some((((delta - idle) as u128 * 100 + delta as u128 / 2) / delta as u128) as u8)
}

fn used_ram_mib(text: &str) -> Option<u64> {
    let get = |key: &str| {
        let mut words = text.lines().find_map(|line| line.strip_prefix(key))?.split_whitespace();
        let kb: u64 = words.next()?.parse().ok()?;
        (words.next()? == "kB").then_some(kb)
    };
    Some(get("MemTotal:")?.checked_sub(get("MemAvailable:")?)? / 1024)
}

fn find_sensor() -> Option<PathBuf> {
    find_type(Path::new("/sys/class/thermal"), "type", "temp", |label| {
        matches!(label, "cpu-thermal" | "cpu_thermal" | "x86_pkg_temp")
    }).or_else(|| find_type(Path::new("/sys/class/hwmon"), "name", "temp1_input", |label| {
        matches!(label, "k10temp" | "coretemp")
    }))
}

fn find_type(root: &Path, classfile: &str, valuefile: &str, matches: impl Fn(&str) -> bool) -> Option<PathBuf> {
    let mut paths: Vec<_> = fs::read_dir(root).ok()?.filter_map(Result::ok).map(|e|e.path()).collect();
    paths.sort();
    paths.into_iter().find_map(|path| {
        let name = fs::read_to_string(path.join(classfile)).ok()?;
        let value = path.join(valuefile);
        (matches(name.trim()) && value.is_file()).then_some(value)
    })
}

fn degrees(text: &str) -> Option<i32> {
    let raw: i32 = text.trim().parse().ok()?;
    if !(-20_000..=150_000).contains(&raw) { return None; }
    Some((f64::from(raw) / 1000.0).round() as i32)
}

#[derive(Debug, Default)]
pub(super) struct Telemetry {
    pub cpu: Option<u8>,
    pub ram_mib: Option<u64>,
    pub cpu_c: Option<i32>,
    previous: Option<Cpu>,
    sensor: Option<PathBuf>,
    next: Option<Instant>,
}

impl Telemetry {
    pub fn start(&mut self, now: Instant) {
        *self=Self { sensor: find_sensor(), ..Self::default() };
        self.refresh(now);
    }
    pub fn refresh(&mut self, now: Instant) -> bool {
        if self.next.is_some_and(|next| now < next) { return false; }
        let current = fs::read_to_string("/proc/stat").ok().and_then(|s|cpu_totals(&s));
        self.cpu = self.previous.zip(current).and_then(|(before, after)|cpu_usage(before, after));
        self.previous = current;
        self.ram_mib = fs::read_to_string("/proc/meminfo").ok().and_then(|s|used_ram_mib(&s));
        self.cpu_c = self.sensor.as_ref().and_then(|p| fs::read_to_string(p).ok()).and_then(|s|degrees(&s));
        self.next = Some(now + PERIOD);
        true
    }
    pub fn wait_ms(&self, now: Instant) -> u32 {
        self.next.map_or(1, |next| next.saturating_duration_since(now).as_millis().clamp(1, 1000) as u32)
    }
    pub fn labels(&self) -> [String;3] {
        [self.cpu.map(|v|format!("{v}%")), self.ram_mib.map(|v|format!("{v} MiB")), self.cpu_c.map(|v|format!("{v}°C"))]
            .map(|value|value.unwrap_or_else(||"—".into()))
    }
}

pub(super) fn test() {
    let old = cpu_totals("cpu 100 0 50 500 10 0 0 0 5 8").unwrap();
    let new = cpu_totals("cpu 115 0 55 580 10 0 0 0 50 8").unwrap();
    assert_eq!(cpu_usage(old,new),Some(20));
    assert_eq!(cpu_usage(new,old),None);
    assert_eq!(cpu_usage(new,new),None);
    assert_eq!(used_ram_mib("MemTotal: 524288 kB\nMemAvailable: 262144 kB\n"),Some(256));
    assert_eq!(used_ram_mib("MemTotal: 524288 kB\n"),None);
    assert_eq!(degrees("45670\n"),Some(46));
    assert_eq!(degrees("999999"),None);
    let mut reading=Telemetry::default();
    let now=Instant::now();
    reading.start(now);
    assert!(!reading.refresh(now+Duration::from_millis(999)));
    assert!(reading.refresh(now+PERIOD));
}
