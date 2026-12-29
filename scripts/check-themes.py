#!/usr/bin/env python3
"""Exercise the installable theme skill in a fresh profile, without a GUI."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

binary = Path(sys.argv[1]).resolve(strict=True)
skill = Path(sys.argv[2]).resolve(strict=True)
assert (skill / "SKILL.md").is_file() and (skill / "agents/openai.yaml").is_file()
helper = skill / "scripts/theme.sh"
with tempfile.TemporaryDirectory(prefix="MacRes themes ") as tmp:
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
    assert choices == dict(night="Byte", expanse="Vega", winamp="Riff", macos="Mica", terminal="Dash")
    status = run("status")
    assert not status["running"] and status["theme"] == status["saved_theme"] == "night"
    preview = run("set", "Dash", "--dry-run")
    assert preview["theme"] == "terminal" and preview["saved_theme"] == "night"
    assert preview["dry_run"] and preview["would_change"] and not preview["changed"]
    assert run("set", "missing", code=1)["exit_code"] == 1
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
    settings.write_text(f"{layout}\ninterval_ms=5000\nrecording=off\nbyte=false\n")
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

print("Verified installed theme discovery, dry runs, saved selection and repeat requests.")
