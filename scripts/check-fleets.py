"""Check local fleet sync, conflict handling and isolation in a disposable profile."""
from concurrent.futures import ThreadPoolExecutor
import fcntl
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


def check(binary, home):
    folder = home / "Library/Application Support/MacRes"
    saved = folder / "Fleets/reports.json"

    def call(*args, body=None, codes=(0,)):
        result = subprocess.run([binary, "swarm", *args, "--json"],
                                env={"HOME": str(home), "PATH": "/usr/bin:/bin"},
                                input=json.dumps(body) if body is not None else "",
                                capture_output=True, text=True, timeout=15)
        assert result.returncode in codes, (args, result.stdout, result.stderr)
        reply = json.loads(result.stdout)
        assert reply["schema_version"] == 1
        assert reply.get("exit_code", 0) == result.returncode
        return reply

    now = time.time_ns() // 1_000_000
    tasks = [
        dict(pid=9, ppid=0, start_ticks=200, name="claude",
             launcher=dict(agent="Private agent", session="Private run"), task="Private task", ssh_link="load_2.gpu"),
        dict(pid=17, ppid=9, start_ticks=300, name="python3", command_hint="load_data.py"),
    ]
    body = dict(schema_version=1, label="Private fleet", observed_ms=now, workers=[
        dict(id="i-first", state="running", label="Private worker", cpus=8, cpu_pct=75, processes=tasks),
        dict(id="i-old", state="running", observed_ms=now - 600_000, cpus=32, cpu_pct=10),
        dict(id="i-wait", state="pending")])
    assert not call("list")["fleets"]
    assert not call("forget", "spot")["changed"]
    preview = call("sync", "spot", "--dry-run", body=body)
    assert preview["would_change"] and not preview["changed"]
    for invalid in [dict(body, address="unused"), dict(body, workers=body["workers"] * 2)]:
        error = call("sync", "spot", body=invalid, codes=(1,))
        assert "Private" not in str(error)
    for token in ("build", "/private/input", "train.py --test"):
        worker = dict(body["workers"][0], processes=[tasks[0], dict(tasks[1], command_hint=token)])
        call("sync", "spot", body=dict(body, workers=[worker]), codes=(1,))
    for invalid in (dict(tasks[1], ssh_link="unowned"), dict(tasks[0], ssh_link="two commands"),
                    dict(tasks[1], task="unowned"), dict(tasks[0], task="control\nchars")):
        worker = dict(body["workers"][0], processes=[invalid])
        call("sync", "spot", body=dict(body, workers=[worker]), codes=(1,))
    call("sync", "personal", body=body, codes=(1,))
    assert not folder.exists()

    call("add", "example.invalid", "--label", "Personal")
    # Publishing cannot hold the lock used for personal host/settings edits.
    fd = os.open(folder, os.O_RDONLY)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX)
        assert call("sync", "spot", body=body)["added"] == 3
    finally:
        os.close(fd)
    assert saved.parent.stat().st_mode & 0o777 == 0o700
    fd = os.open(saved.parent, os.O_RDONLY)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX)
        call("add", "second.invalid", "--label", "Other")
        assert call("sync", "spot", body=body, codes=(3,))["reason"] == "busy"
    finally:
        os.close(fd)
    hosts = (folder / "swarm.json").read_bytes()
    initial = saved.read_bytes()
    assert saved.stat().st_mode & 0o777 == 0o600
    assert not call("sync", "spot", body=dict(body, workers=body["workers"][::-1]))["changed"]
    body["workers"][0]["processes"] = tasks[::-1]
    assert not call("sync", "spot", body=body)["changed"]
    assert call("show", "spot")["fleet"]["workers"][0]["processes"] == tasks
    assert saved.read_bytes() == initial
    summary = call("list")["fleets"][0]
    assert summary["states"] == {"running": 2, "pending": 1}
    assert summary["fresh_running"] == summary["stale_workers"] == 1
    assert summary["cpu_pct"] == 75 and summary["used_ram_bytes"] is None
    redacted = call("show", "spot", "--private")["fleet"]
    for item in [redacted, *redacted["workers"]]:
        assert not {"id", "name", "label"}.intersection(item)
    assert all(s not in str(redacted) for s in ("i-first", "spot", "Private", "claude", "load_data.py", "load_2.gpu"))
    assert redacted["workers"][0]["process_count"] == 2
    assert all("processes" not in w for w in redacted["workers"])

    # A simultaneous, conflicting edit must never silently win by file order.
    def replace(worker):
        change = dict(body, observed_ms=now + 1, workers=[dict(id=worker, state="running")])
        return call("sync", "spot", body=change, codes=(0, 3))

    with ThreadPoolExecutor(max_workers=7) as pool:
        edits = list(pool.map(replace, ["i-a", "i-b"]))
        assert sorted(r.get("exit_code", 0) for r in edits) == [0, 3]
        # Concurrent updates to different names must all survive.
        def create(i):
            return call("sync", f"job-{i}", body=body)["changed"]

        assert all(pool.map(create, range(7)))
    assert len(call("list")["fleets"]) == 8
    assert call("sync", "extra", body=body, codes=(1,))["reason"] == "limit"
    assert call("sync", "spot", body=body, codes=(3,))["reason"] == "conflict"
    assert call("show", "spot")["fleet"]["workers"][0]["id"] in ("i-a", "i-b")
    assert call("sync", "spot", body=dict(body, observed_ms=now + 2, workers=[]))["removed"] == 1
    assert call("show", "spot")["fleet"]["workers"] == []
    assert call("forget", "spot", "--dry-run")["would_change"]
    assert call("forget", "spot")["changed"]
    call("show", "spot", codes=(2,))
    assert len(call("list")["fleets"]) == 7
    assert (folder / "swarm.json").read_bytes() == hosts
    assert {p.name for p in folder.iterdir()} == {"swarm.json", "Fleets"}
    assert list(saved.parent.iterdir()) == [saved]
    assert call("board")["jobs"] == []
    call("now", codes=(3,))
    assert not (folder / "History").exists()
    print("Verified fleet sync, privacy, concurrent writers and personal host isolation.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        check(Path(sys.argv[1]).resolve(), Path(tmp))
