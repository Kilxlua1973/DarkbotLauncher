//! Starting a program that was unpacked just before.

use std::io;
use std::time::Duration;

/// Linux does not start a file that is still open for writing anywhere ("Text file busy"). Right after
/// unpacking that can be without anyone writing: a process that another thread starts at this moment
/// holds a copy of the open file until its own program runs. That is over quickly, so try again.
pub fn start<T>(mut spawn: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for _ in 0..50 {
        match spawn() {
            Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy => std::thread::sleep(Duration::from_millis(10)),
            done => return done,
        }
    }
    spawn()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    #[test]
    fn a_program_still_open_for_writing_starts_a_moment_later() {
        let p = std::env::temp_dir().join(format!("dbl-program-{}", std::process::id()));
        std::fs::write(&p, "#!/bin/sh\nexit 3\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        let open = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
        assert_eq!(Command::new(&p).status().unwrap_err().kind(), io::ErrorKind::ExecutableFileBusy);
        let closing = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            drop(open);
        });
        assert_eq!(start(|| Command::new(&p).status()).unwrap().code(), Some(3));
        closing.join().unwrap();
        std::fs::remove_file(&p).unwrap();
        // Everything else is reported at once.
        assert_eq!(start(|| Command::new(&p).status()).unwrap_err().kind(), io::ErrorKind::NotFound);
    }
}
