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
project = Path(__file__).resolve().parents[1]
for resource in ("SKILL.md", "agents/openai.yaml", "references/authoring.md"):
    assert (skill / resource).is_file()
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
    assert catalog["default"] == "macos"
    assert choices == dict(night="Byte", expanse="Vega", winamp="Riff", macos="Mica", studio="Quill")
    status = run("status")
    assert not status["running"] and status["theme"] == status["saved_theme"] == "macos"
    preview = run("set", "Quill", "--dry-run")
    assert preview["theme"] == "studio" and preview["saved_theme"] == "macos"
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
    assert run("status")["saved_theme"] == "macos"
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

    # The shipped examples must work unmodified as copyable templates.
    library = settings.parent / "Themes"
    saved = settings.read_bytes()
    assert catalog["theme_schema"] == 1 and not catalog["issues"]
    for key, guide in choices.items():
        sample = project / "themes" / key
        original = run("validate", str(sample))
        assert not original["warnings"] and original["guide"] == guide
        assert original["revision"] == run("validate", key)["revision"]
        draft = home / f"From {key}"
        copy = run("new", f"from-{key}", "--base", key, "--out", str(draft))
        assert not copy["installed"] and copy["base"] == key
        assert copy["guide"] == guide and not copy["warnings"]
        assert run("validate", str(draft / "theme.json"))["revision"] == copy["revision"]
        for asset in sample.glob("*.png"):
            assert (draft / asset.name).read_bytes() == asset.read_bytes()
            if skill.parent.parent.name == "Resources":
                assert (skill.parent.parent / "themes" / key / asset.name).read_bytes() == asset.read_bytes()
    assert not library.exists() and settings.read_bytes() == saved
    run("new", "studio", code=1)
    run("new", "help", code=1)
    draft = run("new", "draft", "--out", "help")
    assert draft["key"] == "draft" and draft["base"] == "macos"
    assert (home / "help/theme.json").is_file()
    run("new", "unsafe/id", code=1)
    run("install", str(project / "themes/studio"), code=2)
    draft = home / "From studio"
    (draft / "extra.txt").write_text("not part of a theme")
    (draft / "extra.png").write_text("also not part of the theme")
    assert run("install", str(draft), "--dry-run")["dry_run"]
    assert not library.exists()
    installed = run("install", str(draft))
    folder = library / installed["key"]
    assert sorted(p.name for p in folder.iterdir()) == ["quill.png", "theme.json"]
    assert run("validate", "from-studio")["revision"] == installed["revision"]
    run("install", str(draft), code=2)
    run("new", "from-studio", code=2)
    assert settings.read_bytes() == saved

    # A single manifest needs no PNG. Apply only after an explicit switch.
    portable = home / "My palette.json"
    content = dict(schema_version=1, id="harbor", name="Harbor", base="studio",
                   graphs="levels", guide=dict(name="Pip", voice="mica"))
    portable.write_text(json.dumps(content))
    theme = run("install", str(portable))
    assert theme["custom"] and theme["guide"] == "Pip" and not theme["warnings"]
    assert run("set", "harbor", "--dry-run")["theme"] == "harbor"
    assert settings.read_bytes() == saved
    assert run("set", "Pip")["revision"] == theme["revision"]
    assert "theme=local:harbor" in settings.read_text().splitlines()
    assert not run("set", "harbor")["changed"]
    assert {layout, "byte=false", "recording=off"}.issubset(settings.read_text().splitlines())
    saved = settings.read_bytes()
    manifest = library / "harbor/theme.json"
    content["colors"] = {"accent": "#ffffff"}
    manifest.write_text(json.dumps(content))
    edit = run("validate", "harbor")
    assert edit["revision"] != theme["revision"] and edit["warnings"]
    assert run("status")["revision"] == edit["revision"]
    manifest.write_text("{" + " " * 65536)
    run("validate", "harbor", code=1)
    run("set", "harbor", "--dry-run", code=1)
    assert any(issue["key"] == "harbor" for issue in run("list")["issues"])
    unavailable = run("status")
    assert unavailable["fallback"] and unavailable["theme"] == "macos"
    assert unavailable["saved_theme"] == "harbor" and settings.read_bytes() == saved
    manifest.unlink()
    manifest.symlink_to(portable)
    run("validate", "harbor", code=1)
    manifest.unlink()
    manifest.write_bytes(portable.read_bytes())
    assert run("status")["theme"] == "harbor"
    assert settings.read_bytes() == saved
    run("set", "night")
    asset = folder / "quill.png"
    asset.unlink()
    asset.symlink_to(draft / "quill.png")
    run("validate", installed["key"], code=1)
    asset.unlink()
    asset.write_bytes(b"not an image")
    run("validate", installed["key"], code=1)
    assert run("new", "my-studio", "--base", "studio")["installed"]
    assert run("validate", "my-studio")["guide"] == "Quill"
    assert run("status")["theme"] == "night"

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

print("Verified theme discovery, editable packs, imports, previews, fallback and live control errors.")
