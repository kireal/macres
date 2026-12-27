//! Sleep without a timer until the listener is ready or its owner drops the other end of the pipe.
use std::{io, os::fd::AsRawFd, time::Instant};
pub(crate) fn ready(listener: &impl AsRawFd, stop: &impl AsRawFd) -> bool {
    ready_until(listener, stop, None)
}
pub(crate) fn ready_until(
    listener: &impl AsRawFd,
    stop: &impl AsRawFd,
    deadline: Option<Instant>,
) -> bool {
    let watch = |fd| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let mut fds = [watch(listener.as_raw_fd()), watch(stop.as_raw_fd())];
    loop {
        let timeout = if let Some(end) = deadline {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            left.as_millis().clamp(1, i32::MAX as u128) as i32
        } else {
            -1
        };
        // SAFETY: both descriptors are borrowed for this call. poll receives
        // exactly two writable pollfd entries.
        if unsafe { libc::poll(fds.as_mut_ptr(), 2, timeout) } >= 0 {
            return fds[1].revents == 0 && fds[0].revents & libc::POLLIN != 0;
        }
        if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return false;
        }
    }
}
