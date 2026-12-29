#!/usr/bin/env python3
"""Exercise the installable theme skill in a fresh profile, without a GUI."""
import json
from pathlib import Path
import socket
import subprocess
import sys
import tempfile

binary = Path(sys.argv[1]).resolve(strict=True)
skill = Path(sys.argv[2]).resolve(strict=True)
assert (skill / "SKILL.md").is_file() and (skill / "agents/openai.yaml").is_file()
helper = skill / "scripts/theme.sh"
# The full UNIX socket path must fit macOS's sockaddr_un.
with tempfile.TemporaryDirectory(prefix="MacRes themes ", dir="/tmp") as tmp:
    home = Path(tmp)
    settings = home / "Library/Application Support/MacRes/preferences.ini"
    bundle = home / "Applications/MacRes.app/Contents/MacOS/MacRes"
    bundle.parent.mkdir(parents=True)
    bundle.symlink_to(binary)
    # A stale CLI should never receive a theme subcommand or launch its GUI.
    old = home / "macres"
    old.write_text('#!/bin/sh\nif [ "$1" = --version ]; then echo "MacRes 0.6.1"; else touch "$HOME/started"; exit 1; fi\n')
    old.chmod(0o755)
    env = {"HOME": tmp, "PATH": tmp + ":/usr/bin:/bin", "TMPDIR": tmp}

    def run(*args, code=0):
        result = subprocess.run(
            ["/bin/sh", helper, *args], env=env, cwd=home, text=True,
            capture_output=True, timeout=12, check=False,
        )
        assert result.returncode == code, (args, result.stderr, result.stdout)
        return json.loads(result.stdout)

    catalog = run("list")
    choices = {t["key"]: t["guide"] for t in catalog["themes"]}
    assert catalog["default"] == "night"
    assert choices == dict(night="Byte", expanse="Vega", winamp="Riff", macos="Mica", studio="Quill")
    status = run("status")
    assert not status["running"] and status["theme"] == status["saved_theme"] == "night"
    preview = run("set", "Quill", "--dry-run")
    assert preview["theme"] == "studio" and preview["saved_theme"] == "night"
    assert preview["dry_run"] and preview["would_change"] and not preview["changed"]
    for unavailable in ("missing", "terminal", "Dash"):
        assert run("set", unavailable, code=1)["exit_code"] == 1
    assert not settings.parent.exists()
    assert not (home / "started").exists()

    env["MACRES_BIN"] = str(old)
    rejected = subprocess.run(
        ["/bin/sh", helper, "set", "night"], env=env, cwd=home, text=True,
        capture_output=True, timeout=12, check=False,
    )
    assert rejected.returncode == 3 and "0.6.2" in rejected.stderr
    assert not (home / "started").exists() and not settings.parent.exists()

    env["MACRES_BIN"] = str(bundle)
    settings.parent.mkdir(parents=True)
    layout = "tiles=network:L,-cpu:M,gpu:S,memory:M,disk:L,-power:S"
    settings.write_text(f"theme=terminal\n{layout}\ninterval_ms=5000\nrecording=off\nbyte=false\n")
    legacy = settings.read_bytes()
    assert run("status")["saved_theme"] == "night"
    assert run("set", "Quill", "--dry-run")["theme"] == "studio"
    assert settings.read_bytes() == legacy
    for key, guide in choices.items():
        before = settings.read_bytes()
        run("set", key, "--dry-run")
        assert settings.read_bytes() == before
        reply = run("set", key)
        assert not reply["running"] and not reply["dry_run"]
        assert reply["saved_theme"] == key and reply["guide"] == guide
        status = run("status")
        assert status["theme"] == status["saved_theme"] == key
        content = settings.read_text().splitlines()
        assert {layout, "interval_ms=5000", "recording=off", "byte=false"}.issubset(content)
        previous = settings.stat().st_ino
        assert not run("set", key)["changed"]
        assert settings.stat().st_ino == previous
    assert run("set", "Winamp Classic")["guide"] == "Riff"
    assert not (settings.parent / "IPC").exists()
    assert not (settings.parent / "History").exists()

    # Probe an older app, then a current one that loses its connection
    # after receiving the edit. Neither case permits an offline write.
    before = settings.read_bytes()
    ipc = settings.parent / "IPC"
    ipc.mkdir(mode=0o700)
    status = dict(view="this-mac", interval_ms=5000, monitor="swarm", recording="off",
                  byte=False, local_containers=False, paused=False, dry_run=False,
                  changed=False, would_change=False)
    with socket.socket(socket.AF_UNIX) as server:
        server.bind(str(ipc / "viewer"))
        server.listen()
        server.settimeout(6)

        def exchange(expected, answer):
            conn, _ = server.accept()
            with conn, conn.makefile("rb") as stream:
                conn.settimeout(6)
                size = int.from_bytes(stream.read(2), "big")
                command = json.loads(stream.read(size))
                assert command["settings"] == expected
                assert command.get("theme") == ("studio" if expected == "configure" else None)
                if answer is not None:
                    body = json.dumps({"Ok": answer}).encode()
                    conn.sendall(len(body).to_bytes(2, "big") + body)

        for code, reply in ((2, status), (3, dict(status, theme="winamp"))):
            with subprocess.Popen(
                ["/bin/sh", helper, "set", "studio"], env=env, cwd=home,
                stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
            ) as proc:
                exchange("status", reply)
                if code == 3:
                    exchange("configure", None)
                out, err = proc.communicate(timeout=10)
                assert proc.returncode == code and json.loads(out)["exit_code"] == code, (out, err)
                assert settings.read_bytes() == before

print("Verified theme discovery, previews, saved choices and interrupted or legacy connections.")
