//! Waiting for a socket to have something to read.
//!
//! Never with the socket's own read timeout: on Windows, a read or peek
//! whose timeout runs out just as something arrives fails now and then with
//! error 997 (`ERROR_IO_PENDING`), and a read then loses what arrived. That
//! ended games (`docs/plans/net-os-error-997.md`). Asking first and reading
//! after has no such moment.

use rustix::event::{poll, PollFd, PollFlags, Timespec};
use rustix::fd::AsFd;
use std::io::{self, Read};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// Whether `socket` has something to read, waiting up to `wait` for it. A
/// closed or broken connection counts, for the read to report it.
pub(crate) fn readable(socket: &impl AsFd, wait: Duration) -> io::Result<bool> {
    ready(socket, PollFlags::IN, wait)
}

/// Whether a short message can be written to `socket` without waiting for the
/// other side, waiting up to `wait` until it can.
pub(crate) fn writable(socket: &impl AsFd, wait: Duration) -> io::Result<bool> {
    ready(socket, PollFlags::OUT, wait)
}

fn ready(socket: &impl AsFd, flags: PollFlags, wait: Duration) -> io::Result<bool> {
    let start = Instant::now();
    loop {
        let left = wait.saturating_sub(start.elapsed());
        let left = Timespec::try_from(left).map_err(|_| io::ErrorKind::InvalidInput)?;
        let mut asked = [PollFd::new(socket, flags)];
        match poll(&mut asked, Some(&left)) {
            Ok(n) => return Ok(n > 0),
            // A signal came first.
            Err(rustix::io::Errno::INTR) => {}
            Err(e) => return Err(e.into()),
        }
    }
}

/// Reads from a connection, each read waiting at most `wait` (`None` waits
/// for ever) and then failing as timed out.
pub(crate) struct Timed<'a> {
    pub stream: &'a TcpStream,
    pub wait: Option<Duration>,
}

impl Read for Timed<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some(wait) = self.wait {
            if !readable(self.stream, wait)? {
                return Err(io::ErrorKind::TimedOut.into());
            }
        }
        self.stream.read(buf)
    }
}
