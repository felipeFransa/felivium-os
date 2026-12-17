use std::{
    fs::{self, File},
    io::Write,
    os::unix::io::FromRawFd,
    sync::{Once, atomic::{AtomicBool, Ordering}},
};

pub(super) fn supervised()->bool{
    super::portable_runtime() && std::env::var("FELIVIUM_SUPERVISOR").as_deref()==Ok("1")
}
static RECOVERY_REQUEST:AtomicBool=AtomicBool::new(false);
pub(super) fn request_exit(){ if supervised() { RECOVERY_REQUEST.store(true,Ordering::Relaxed); } }
pub(super) fn should_exit_into_recovery()->bool { RECOVERY_REQUEST.load(Ordering::Relaxed) }

fn ready_fd(fd:i32)->bool {
    (3..=1024).contains(&fd) && fs::read_link(format!("/proc/self/fd/{fd}")).is_ok_and(|link|
        link.to_string_lossy().starts_with("pipe:["))
}
pub(super) fn first_frame() {
    if !supervised(){return;}
    static SEND:Once=Once::new();
    SEND.call_once(||{
        if let Ok(fd)=std::env::var("FELIVIUM_READY_FD").unwrap_or_default().parse::<i32>()
            && ready_fd(fd)
        {
            // The supervisor passes one owned writable pipe FD with the new process.
            let mut pipe=unsafe{File::from_raw_fd(fd)};
            let _=pipe.write_all(b"1");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_requires_the_portable_supervisor() {
        if !supervised() {
            request_exit();
            assert!(!should_exit_into_recovery());
        }
        assert!(!ready_fd(-1));
        assert!(!ready_fd(2));
        assert!(!ready_fd(1025));
    }
}
