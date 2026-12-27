use super::*;

fn parse(args: &str) -> Result<Request, &'static str> {
    cli::parse(
        &args
            .split_whitespace()
            .map(String::from)
            .collect::<Vec<_>>(),
    )
}

#[test]
fn controls_are_explicit_and_reject_invalid_settings() {
    let req = parse("enable --https-host Host.Example.org --port 9100 --json").unwrap();
    assert_eq!(req.action, Action::Enable);
    assert_eq!(req.port, Some(9100));
    assert_eq!(req.https_host.as_deref(), Some("host.example.org"));
    assert_eq!(parse("--json").unwrap().action, Action::Status);
    assert_eq!(
        parse("configure --local-only")
            .unwrap()
            .https_host
            .as_deref(),
        Some("")
    );
    for s in [
        "configure",
        "enable --port 0",
        "enable --port 1023",
        "enable --port 65536",
        "configure --https-host https://host.test",
        "enable --port 8123 --port 8124",
        "enable --https-host *.example.org",
        "enable --local-only --https-host host.test",
        "enable --bind 0.0.0.0",
        "disable --port 8181",
        "status --local-only",
        "copy-link extra",
        "link",
    ] {
        assert!(parse(s).is_err(), "{s}");
    }
}

struct Temp(PathBuf);
impl Temp {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("mr-ipc-{tag}-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn one_owner_private_socket_restarts_cleanly_and_refuses_other_files() {
    let dir = Temp::new("a");
    let ctx = Context::default();
    let path = dir.0.join("viewer");
    fs::write(&path, b"preserve").unwrap();
    assert!(Control::bind(&ctx, &dir.0).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"preserve");
    fs::remove_file(&path).unwrap();
    let stale = UnixListener::bind(&path).unwrap();
    drop(stale);
    let handler = Control::bind(&ctx, &dir.0).unwrap();
    assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
    assert!(Control::bind(&ctx, &dir.0).is_err());
    drop(handler);
    assert!(!path.exists());
    let next = Control::bind(&ctx, &dir.0).unwrap();
    fs::remove_file(&path).unwrap();
    fs::write(&path, b"other file").unwrap();
    drop(next);
    assert_eq!(fs::read(&path).unwrap(), b"other file");
    fs::remove_file(&path).unwrap();
    fs::set_permissions(&dir.0, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(Control::bind(&ctx, &dir.0).is_err());
    assert!(!path.exists());
}

#[test]
fn local_round_trip_checks_action_again_on_the_app_side() {
    let dir = Temp::new("b");
    let server = Control::bind(&Context::default(), &dir.0).unwrap();
    let path = dir.0.clone();
    let peer = thread::spawn(move || {
        let req = parse("status").unwrap();
        let Reply::Viewer(status) = exchange(&path, &Command::Viewer(req)).unwrap().unwrap() else {
            panic!()
        };
        assert!(status.enabled);
        assert_eq!(status.port, 8787);
        let mut invalid = parse("enable").unwrap();
        invalid.https_host = Some("invalid address".into());
        assert!(exchange(&path, &Command::Viewer(invalid)).unwrap().is_err());
    });
    let mut seen = vec![];
    let end = Instant::now() + BUDGET;
    while !peer.is_finished() && Instant::now() < end {
        if let Some(pending) = server.take() {
            pending.handle(|req| {
                let Command::Viewer(req) = req else { panic!() };
                seen.push(req.action);
                Ok(Reply::Viewer(Status {
                    enabled: true,
                    watching: false,
                    private_view: false,
                    port: 8787,
                    https_host: None,
                    changed: false,
                }))
            });
        }
        thread::sleep(Duration::from_millis(2));
    }
    peer.join().unwrap();
    assert_eq!(seen, [Action::Status]);
}

#[test]
fn rejects_truncated_or_oversized_messages() {
    for bytes in [&[0, 2, 123][..], &[0, 0], &[8, 1]] {
        let (mut tx, mut rx) = UnixStream::pair().unwrap();
        tx.write_all(bytes).unwrap();
        drop(tx);
        assert!(receive::<Request>(&mut rx, Duration::from_millis(200)).is_err());
    }
}
