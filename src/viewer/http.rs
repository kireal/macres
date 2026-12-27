//! One HTTP/1.x GET per connection, no request body or file-system paths.
//! Only /frame is dynamic. Only an authenticated request can wake the GPU.
use super::{
    feed::{Feed, Reply},
    *,
};
use std::{io::Write, net::TcpStream};

const CLIENTS: usize = 8;
const TIMEOUT: Duration = Duration::from_secs(2);
const HEADERS: &str = "Connection: close\r\nCache-Control: private, no-store\r\n\
X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\n\
Referrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\n\
Cross-Origin-Opener-Policy: same-origin\r\n\
Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; \
img-src blob:; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'\r\n";

pub(super) struct Http {
    pub ctx: Context,
    pub feed: Arc<Feed>,
    pub host: Option<String>,
    pub key: String,
}

impl Http {
    // Poll the listener and a shutdown pipe. The latter closes when Server
    // drops. No idle timer, blocking UI join, or self-connect on shutdown.
    pub fn serve(self: Arc<Self>, listener: TcpListener, stop: UnixStream) {
        let mut jobs = Vec::<JoinHandle<()>>::new();
        let mut window = Instant::now();
        let mut accepted = 0;
        while !self.feed.stopped.load(Ordering::Acquire) && crate::socket::ready(&listener, &stop) {
            let (stream, peer) = match listener.accept() {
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
                Err(_) => return,
            };
            if window.elapsed() >= Duration::from_secs(1) {
                window = Instant::now();
                accepted = 0;
            }
            jobs.retain(|j| !j.is_finished());
            if !peer.ip().is_loopback() || jobs.len() >= CLIENTS || accepted >= 32 {
                continue;
            }
            accepted += 1;
            let http = self.clone();
            if let Ok(job) = thread::Builder::new()
                .name("MacRes viewer request".into())
                .spawn(move || {
                    let _ = http.respond(stream);
                })
            {
                jobs.push(job);
            }
        }
    }

    fn respond(&self, mut stream: TcpStream) -> io::Result<()> {
        stream.set_nonblocking(false)?;
        stream.set_nodelay(true)?;
        let end = Instant::now() + TIMEOUT;
        let mut buf = [0_u8; 8192];
        let mut len = 0;
        loop {
            stream.set_read_timeout(Some(left(end)?))?;
            let n = stream.read(&mut buf[len..])?;
            if n == 0 {
                return Ok(());
            }
            let from = len.saturating_sub(3);
            len += n;
            if buf[from..len].windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
            if len == buf.len() {
                return Ok(());
            }
        }
        if self.feed.stopped.load(Ordering::Acquire) {
            return Ok(());
        }
        let raw = std::str::from_utf8(&buf[..len]).unwrap_or_default();
        let mut extra = String::new();
        let mut payload = None;
        let empty = |status| (status, "text/plain", &[][..]);
        let (status, media, body): (_, _, &[u8]) = match self.route(raw) {
            Some("/") => (
                "200 OK",
                "text/html; charset=utf-8",
                include_bytes!("index.html"),
            ),
            Some("/viewer.css") => ("200 OK", "text/css", include_bytes!("viewer.css")),
            Some("/viewer.js") => ("200 OK", "text/javascript", include_bytes!("viewer.js")),
            Some("/frame") => match self.feed.request(&self.ctx) {
                Reply::Png(permission, data, after) => {
                    // Round up so a fast loopback request doesn't land just
                    // before the deadline and download a duplicate frame.
                    let ms = after.as_micros().div_ceil(1000).max(100);
                    extra = format!("X-MacRes-After-Ms: {ms}\r\n");
                    payload = Some((permission, data));
                    (
                        "200 OK",
                        "image/png",
                        payload.as_ref().unwrap().1.as_slice(),
                    )
                }
                Reply::Private => empty("204 No Content"),
                Reply::Waiting => empty("503 Service Unavailable"),
            },
            Some(_) => empty("404 Not Found"),
            None => empty("403 Forbidden"),
        };
        let end = Instant::now() + TIMEOUT;
        let header = if status == "204 No Content" {
            format!("HTTP/1.1 {status}\r\n{HEADERS}\r\n")
        } else {
            format!(
                "HTTP/1.1 {status}\r\n{HEADERS}{extra}Content-Type: {media}\r\nContent-Length: {}\r\n\r\n",
                body.len()
            )
        };
        for part in [header.as_bytes(), body] {
            let mut rest = part;
            while !rest.is_empty() {
                if self.feed.stopped.load(Ordering::Acquire)
                    || payload
                        .as_ref()
                        .is_some_and(|(permission, _)| !self.feed.allowed(*permission))
                {
                    return Ok(());
                }
                stream.set_write_timeout(Some(left(end)?))?;
                let n = stream.write(rest)?;
                if n == 0 {
                    return Ok(());
                }
                rest = &rest[n..];
            }
        }
        Ok(())
    }

    fn route<'a>(&self, raw: &'a str) -> Option<&'a str> {
        let mut lines = raw.strip_suffix("\r\n\r\n")?.split("\r\n");
        let (path, version) = lines.next()?.strip_prefix("GET ")?.split_once(' ')?;
        if !matches!(version, "HTTP/1.0" | "HTTP/1.1") || !path.starts_with('/') {
            return None;
        }
        let (mut host, mut origin, mut key) = (None, None, None);
        for line in lines {
            let (name, value) = line.split_once(':')?;
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                || value.bytes().any(|b| b.is_ascii_control() && b != b'\t')
            {
                return None;
            }
            let value = value.trim_matches([' ', '\t']);
            match name.to_ascii_lowercase().as_str() {
                "host" => {
                    host = Some(unique(host, value)?);
                }
                "origin" => {
                    origin = Some(unique(origin, value)?);
                }
                "x-macres-key" => {
                    key = Some(unique(key, value)?);
                }
                "transfer-encoding" | "upgrade" => return None,
                "content-length" if value != "0" => return None,
                "sec-fetch-site" if !matches!(value, "same-origin" | "none") && path != "/" => {
                    return None;
                }
                _ => (),
            }
        }
        let host = host?;
        let local = host.split_once(':').is_some_and(|(ip, port)| {
            matches!(ip, "127.0.0.1" | "localhost")
                && port.bytes().all(|b| b.is_ascii_digit())
                && port.parse::<u16>().is_ok_and(|p| p != 0)
        }) || matches!(host, "127.0.0.1" | "localhost");
        let public = self.host.as_deref();
        if !local && public != Some(host.strip_suffix(":443").unwrap_or(host)) {
            return None;
        }
        if let Some(origin) = origin
            && !(local && origin.strip_prefix("http://") == Some(host))
            && !(public.is_some() && origin.strip_prefix("https://") == public)
        {
            return None;
        }
        if path == "/frame" && !self.authenticated(key?) {
            return None;
        }
        Some(path)
    }

    fn authenticated(&self, candidate: &str) -> bool {
        candidate.len() == self.key.len()
            && candidate
                .bytes()
                .zip(self.key.bytes())
                .fold(0u8, |d, (a, b)| d | (a ^ b))
                == 0
    }
}

fn unique<'a>(prior: Option<&str>, value: &'a str) -> Option<&'a str> {
    prior.is_none().then_some(value)
}

fn left(end: Instant) -> io::Result<Duration> {
    end.checked_duration_since(Instant::now())
        .ok_or(io::ErrorKind::TimedOut.into())
}
