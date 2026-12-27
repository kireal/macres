//! Sleep without a timer until the listener is ready or its owner drops the other end of the pipe.
use std::{io, os::fd::AsRawFd};
pub(crate) fn ready(listener: &impl AsRawFd, stop: &impl AsRawFd) -> bool {
    let watch = |fd| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let mut fds = [watch(listener.as_raw_fd()), watch(stop.as_raw_fd())];
    loop {
        // SAFETY: both descriptors are borrowed for this call. poll receives
        // exactly two writable pollfd entries.
        if unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) } >= 0 {
            return fds[1].revents == 0 && fds[0].revents & libc::POLLIN != 0;
        }
        if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return false;
        }
    }
}
