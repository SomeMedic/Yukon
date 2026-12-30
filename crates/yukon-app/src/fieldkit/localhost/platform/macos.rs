use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const MAX_BYTES: usize = 128 * 1024;
const TIMEOUT: Duration = Duration::from_secs(2);

fn read(mut output: UnixStream, deadline: Instant) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .ok_or(io::ErrorKind::TimedOut)?;
        output.set_read_timeout(Some(remaining))?;
        let n = output.read(&mut chunk)?;
        if n == 0 {
            return Ok(bytes);
        }
        if bytes.len() + n > MAX_BYTES {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        bytes.extend_from_slice(&chunk[..n]);
    }
}

pub(crate) fn collect(commands: &[&str]) -> Option<(u32, Vec<u8>)> {
    let uid = unsafe { libc::geteuid() };
    if uid == 0 || commands.is_empty() {
        return None;
    }
    let (reader, writer) = UnixStream::pair().ok()?;
    let mut command = Command::new("/usr/sbin/lsof");
    command
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::from(OwnedFd::from(writer)))
        .stderr(Stdio::null())
        .args([
            "-nPl",
            "+c",
            "0",
            "-c",
            &format!("/^({})$/x", commands.join("|")),
            "-a",
            "-u",
            &uid.to_string(),
            "-iTCP",
            "-sTCP:LISTEN",
            "-F0pcuftPnT",
        ]);
    let mut child = command.spawn().ok()?;
    drop(command);
    let deadline = Instant::now() + TIMEOUT;
    let bytes = read(reader, deadline);
    while bytes.is_ok() && Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(status)) => {
                return matches!(status.code(), Some(0 | 1)).then_some((uid, bytes.ok()?));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}
