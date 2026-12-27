//! Same-account CLI control for app settings and the optional viewer. This socket has no
//! TCP address. Neither its commands nor its responses contain viewer keys.
mod cli;
pub(crate) mod settings;
#[cfg(test)]
mod tests;
pub use cli::command;

use eframe::egui::Context;
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
        io::AsRawFd,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::{Duration, Instant},
};

const BUDGET: Duration = Duration::from_secs(3);
const MAX: usize = 2048;

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    Status,
    Configure,
    Enable,
    Disable,
    CopyLink,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub action: Action,
    pub port: Option<u16>,
    pub https_host: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Status {
    pub enabled: bool,
    pub watching: bool,
    pub private_view: bool,
    pub port: u16,
    pub https_host: Option<String>,
    pub changed: bool,
}

impl Request {
    pub fn validate(&self) -> Result<(), &'static str> {
        let edit = self.port.is_some() || self.https_host.is_some();
        if edit && !matches!(self.action, Action::Enable | Action::Configure) {
            return Err("Use configure or enable to set viewer options.");
        }
        if self.action == Action::Configure && !edit {
            return Err("Choose --port, --https-host or --local-only.");
        }
        if self.port.is_some_and(|port| port < 1024) {
            return Err("Choose a port from 1024 to 65535.");
        }
        if self
            .https_host
            .as_ref()
            .is_some_and(|host| !host.is_empty() && !crate::viewer::valid_host(host))
        {
            return Err("Enter one DNS hostname without a scheme, port, path or wildcard.");
        }
        Ok(())
    }
}

// Preserve the existing viewer wire format. Each request requires its own
// discriminator, and rejects unknown fields, so commands cannot overlap.
#[derive(Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Command {
    Viewer(Request),
    Settings(settings::Request),
}
impl Command {
    fn validate(&self) -> Result<(), &'static str> {
        match self {
            Self::Viewer(r) => r.validate(),
            Self::Settings(r) => r.validate(),
        }
    }
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Reply {
    Viewer(Status),
    Settings(settings::Status),
}
type Answer = Result<Reply, String>;

pub struct Pending {
    request: Command,
    expires: Instant,
    reply: SyncSender<Answer>,
}

pub struct Control {
    _stop: UnixStream,
    requests: Receiver<Pending>,
    _endpoint: Endpoint,
}

struct Endpoint {
    path: PathBuf,
    guard: File,
    identity: (u64, u64),
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        if let Ok(meta) = fs::symlink_metadata(&self.path)
            && meta.file_type().is_socket()
            && self.identity == (meta.dev(), meta.ino())
        {
            let _ = fs::remove_file(&self.path);
        }
        let _ = self.guard.unlock();
    }
}

fn directory() -> io::Result<PathBuf> {
    let home = PathBuf::from(env::var_os("HOME").ok_or(io::ErrorKind::NotFound)?);
    if !home.is_absolute() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(home.join("Library/Application Support/MacRes/IPC"))
}

fn check_dir(dir: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(dir)?;
    // SAFETY: geteuid uses no arguments or pointers.
    if !meta.is_dir()
        || meta.uid() != unsafe { libc::geteuid() }
        || meta.mode() & 0o077 != 0
        || dir.parent().is_some_and(Path::is_symlink)
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

fn same_user(stream: &UnixStream) -> io::Result<()> {
    let (mut uid, mut gid) = (0, 0);
    // SAFETY: the socket is open and both outputs are writable for this call.
    if unsafe {
        libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) != 0 || uid != libc::geteuid()
    } {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

fn send(stream: &mut UnixStream, value: &impl Serialize) -> io::Result<()> {
    stream.set_write_timeout(Some(Duration::from_millis(500)))?;
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // A length prefix keeps both directions open until the answer arrives.
    // Half-closing an AF_UNIX stream can invalidate the peer on Darwin.
    stream.write_all(&(bytes.len() as u16).to_be_bytes())?;
    stream.write_all(&bytes)
}

fn receive<T: serde::de::DeserializeOwned>(
    stream: &mut UnixStream,
    limit: Duration,
) -> io::Result<T> {
    let end = Instant::now() + limit;
    let mut buf = [0; MAX + 2];
    let mut len = 0;
    let mut need = 2;
    while len < need {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        // On macOS setsockopt can fail after the peer has written its
        // answer and closed, even with unread data. Poll the descriptor
        // against the original deadline before consuming buffered bytes.
        let mut fd = libc::pollfd {
            fd: stream.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one writable pollfd with a borrowed stream descriptor.
        match unsafe {
            libc::poll(
                &mut fd,
                1,
                left.as_millis().clamp(1, i32::MAX as u128) as i32,
            )
        } {
            0 => return Err(io::ErrorKind::TimedOut.into()),
            -1 => {
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(err);
            }
            _ => (),
        }
        let n = stream.read(&mut buf[len..need])?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        len += n;
        if len == 2 {
            need = 2 + u16::from_be_bytes([buf[0], buf[1]]) as usize;
            if need > buf.len() || need == 2 {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
    }
    Ok(serde_json::from_slice(&buf[2..len])?)
}

fn exchange(dir: &Path, request: &Command) -> io::Result<Answer> {
    check_dir(dir)?;
    let mut stream = UnixStream::connect(dir.join("viewer"))?;
    same_user(&stream)?;
    send(&mut stream, request)?;
    receive(&mut stream, BUDGET + Duration::from_secs(1))
}

impl Control {
    pub fn start(ctx: &Context) -> io::Result<Self> {
        Self::bind(ctx, &directory()?)
    }

    fn bind(ctx: &Context, dir: &Path) -> io::Result<Self> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        check_dir(dir)?;
        let guard = File::options()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(dir)?;
        guard.try_lock().map_err(|_| io::ErrorKind::AddrInUse)?;
        let path = dir.join("viewer");
        if let Ok(info) = fs::symlink_metadata(&path) {
            if !info.file_type().is_socket() {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            fs::remove_file(&path)?;
        }
        let listener = UnixListener::bind(&path)?;
        let meta = fs::symlink_metadata(&path)?;
        let endpoint = Endpoint {
            identity: (meta.dev(), meta.ino()),
            path,
            guard,
        };
        fs::set_permissions(&endpoint.path, fs::Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;
        let (tx, requests) = mpsc::sync_channel(1);
        let (stop, signal) = UnixStream::pair()?;
        let ctx = ctx.clone();
        thread::Builder::new()
            .name("MacRes local CLI".into())
            .spawn(move || {
                while crate::socket::ready(&listener, &signal) {
                    let (mut stream, _) = match listener.accept() {
                        Ok(pair) => pair,
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::WouldBlock
                                    | io::ErrorKind::Interrupted
                                    | io::ErrorKind::ConnectionAborted
                            ) =>
                        {
                            continue;
                        }
                        // A ready listener may keep failing, e.g. when all
                        // descriptors are in use. Back off without blocking UI.
                        Err(_) => {
                            thread::sleep(Duration::from_millis(500));
                            continue;
                        }
                    };
                    if stream.set_nonblocking(false).is_err() || same_user(&stream).is_err() {
                        continue;
                    }
                    let Ok(request) = receive::<Command>(&mut stream, Duration::from_millis(500))
                    else {
                        continue;
                    };
                    let (reply, rx) = mpsc::sync_channel(1);
                    let expires = Instant::now() + BUDGET;
                    if tx
                        .try_send(Pending {
                            request,
                            expires,
                            reply,
                        })
                        .is_err()
                    {
                        continue;
                    }
                    ctx.request_repaint();
                    if let Ok(result) = rx.recv_timeout(BUDGET) {
                        let _ = send(&mut stream, &result);
                    }
                }
            })?;
        Ok(Self {
            _stop: stop,
            requests,
            _endpoint: endpoint,
        })
    }

    pub fn take(&self) -> Option<Pending> {
        self.requests.try_recv().ok()
    }
}
impl Pending {
    pub fn handle(self, run: impl FnOnce(Command) -> Result<Reply, &'static str>) {
        if Instant::now() < self.expires {
            let result = self.request.validate().and_then(|()| run(self.request));
            let _ = self.reply.try_send(result.map_err(str::to_owned));
        }
    }
}
