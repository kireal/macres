"""Isolated cross-process Swarm contract test. No app, network or live profile."""
import concurrent.futures
import fcntl
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import time

SCHEMA = Path(__file__).resolve().parents[1] / "src/archive/schema.sql"
MINUTE = 60_000


def seed(home):
    root = home / "Library/Application Support/MacRes"
    folder = root / "History"
    folder.mkdir(mode=0o700, parents=True)
    path = folder / "swarm.sqlite3"
    db = sqlite3.connect(path)
    path.chmod(0o600)
    db.executescript(SCHEMA.read_text())
    now = time.time_ns() // 1_000_000
    start = now // MINUTE * MINUTE - 4 * 1200 * MINUTE
    db.execute("INSERT INTO runs VALUES(1,?,?,NULL,'test',0)", (start, now))
    # The saved label is intentionally different from the address.
    targets = [("build-alias", "Bench"), ("gone-alias", "Removed"), ("dev@orb", "Guest")]
    for i, (address, label) in enumerate(targets, 1):
        key = hashlib.sha256(("ssh:" + address).encode()).digest()
        db.execute("INSERT INTO hosts VALUES(?,?,?,'linux',NULL,?)", (i, key, label, start))
        db.execute("INSERT INTO sessions VALUES(?,?,1,?,?,?,NULL,NULL)",
                   (i, i, int(i == 3), start, now))
        db.execute("""INSERT INTO latest VALUES(?,1,?,'live',?,5000,4,25,
                   12884901888,17179869184,53687091200,107374182400,0,0,0,0)""", (i, i, now))
        db.execute("""WITH RECURSIVE times(t) AS
                   (VALUES(?1) UNION ALL SELECT t+60000 FROM times WHERE t<?2)
                   INSERT INTO load SELECT ?3,t,?3,60000,t,t+60000,
                   60000,60000,60000,240000,25,0,60000,773094113280000,
                   12884901888,1030792151040000,53687091200,107374182400,60000,
                   60000,0,0,60000,0,0,0 FROM times""", (start, now, i))
    db.commit()
    db.close()
    (root / "swarm.json").write_text(json.dumps({
        "version": 1, "hosts": [{"address": a, "label": l} for a, l in targets if l != "Removed"]
    }))
    return folder


def cli(binary, home, *args, expect=(0,), body=None):
    proc = subprocess.run([binary, "swarm", *args, "--json"], check=False,
                          env={"HOME": str(home), "PATH": "/usr/bin:/bin"},
                          input=json.dumps(body) if body is not None else "",
                          text=True, capture_output=True, timeout=15)
    assert proc.returncode in expect, (args, proc.returncode, proc.stdout, proc.stderr)
    result = json.loads(proc.stdout)
    if proc.returncode:
        assert result.get("exit_code", proc.returncode) == proc.returncode
    return proc.returncode, result


DETAILS = ["--agent", "Agent-Z", "--session", "Session-R", "--task", "Task-Q",
           "--why", "Verify parallel capacity claims"]
NEED = ["--cores", "2", "--ram-gib", "10", "--duration", "20h"]


def check(binary, home):
    folder = seed(home)

    def refresh():
        # Keep the simulated recorder current even on a slow build machine.
        now = time.time_ns() // 1_000_000
        with sqlite3.connect(folder / "swarm.sqlite3") as db:
            db.execute("UPDATE latest SET at_ms=?", (now,))
            db.execute("UPDATE runs SET heartbeat_ms=?", (now,))

    def job(*args, **kwargs):
        if args[0] in ("place", "resolve", "reserve"):
            refresh()
        return cli(binary, home, *args, **kwargs)[1]

    # A reported worker with the same label and ample capacity cannot
    # change the saved destination, candidate list or available headroom.
    job("sync", "spot", body=dict(schema_version=1, observed_ms=time.time_ns() // 1_000_000,
                                  workers=[dict(id="i-demo", label="Bench", state="running",
                                                cpus=128, cpu_pct=0, used_ram_bytes=0,
                                                total_ram_bytes=512 << 30)]))
    assert job("show", "spot")["fleet"]["fresh_running"] == 1

    # A historical snapshot without the recorder lock is never eligible.
    assert job("resolve", *NEED, expect=(2,))["selected"] is None
    with (folder / "writer.lock").open("w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        resolved = job("resolve", *NEED)
        assert len(resolved["candidates"]) == 1, resolved
        assert len(job("place", "--cores", "2")["hosts"]) == 1
        selected = resolved["selected"]
        assert selected["target"] == "build-alias" and selected["name"] == "Bench"
        assert selected["source"] == "ssh"
        assert selected["available_ram_gib"] == 12 and selected["free_disk_gib"] == 50
        assert selected["history"]["matched"] == 4
        assert selected["history"]["matched_pct"] == 100
        assert job("resolve", *NEED, "--host", "#01")["selected"]["id"] == 1
        assert job("resolve", *NEED, "--host", "Unknown", expect=(2,))["selected"] is None
        for verb, extra in [("resolve", []), ("reserve", DETAILS)]:
            result = job(verb, *NEED, *extra, "--host", "#3", expect=(2,))
            assert result["selected"] is None and "nested guest" in result["reason"]
        # The recorder may still have the old labels between two batches.
        config = folder.parent / "swarm.json"
        original = config.read_text()
        config.write_text(json.dumps({"version": 1, "hosts": [
            {"address": "build-alias", "label": "Lab"},
            {"address": "gone-alias", "label": "Bench"}]}))
        assert job("resolve", *NEED, "--host", "Bench")["selected"]["id"] == 2
        assert job("place", "--host", "Bench")["hosts"][0]["id"] == 2
        config.write_text(original)
        public = job("resolve", *NEED, "--private")
        assert "target" not in public["selected"] and "build-alias" not in json.dumps(public)
        assert job("board")["jobs"] == []
        assert not (folder / "leases.json").exists()

        denied = job("reserve", "--cores", "1000", "--host", "#1", *DETAILS, expect=(2,))
        assert denied["selected"] is None and "Retry" not in denied["reason"]

        def claim(_):
            return cli(binary, home, "reserve", *NEED, *DETAILS, expect=(0, 2, 3))

        refresh()
        with concurrent.futures.ThreadPoolExecutor(max_workers=12) as workers:
            claims = list(workers.map(claim, range(20)))
        winners = [response for code, response in claims if not code]
        assert len(winners) == 1, claims
        assert all(code != 3 or "lock" in str(response) for code, response in claims)
        winner = winners[0]
        assert (folder / "leases.json").stat().st_mode & 0o777 == 0o600
        uid = winner["job_id"]
        assert winner["entry"]["state"] == "reserved"
        assert job("resolve", *NEED, expect=(2,))["selected"] is None
        after = job("place", "--host", "#1", "--cores", "1")["hosts"][0]
        assert after["spare_cores"] == 1 and after["reserved"]["ram_gib"] == 10
        assert after["available_ram_gib"] == 2 and after["free_disk_gib"] == 50
        with sqlite3.connect(folder / "swarm.sqlite3") as db:
            db.execute("UPDATE latest SET cpu_pct=98 WHERE host=1")
        ram_only = job("place", "--host", "#1", "--ram-gib", "1")["hosts"][0]
        assert ram_only["spare_cores"] == 0
        with sqlite3.connect(folder / "swarm.sqlite3") as db:
            db.execute("UPDATE latest SET cpu_pct=25 WHERE host=1")
        job("start", uid, "--process", "cargo", "--command-hint", "test", expect=(1,))
        job("start", uid, "--process", "cargo", "--ssh-link", "build-1", expect=(1,))
        for label in ("two words", "x/y", "x" * 49):
            job("start", uid, "--process", "cargo", "--pid", "12345", "--ssh-link", label, expect=(1,))
        for token in ("load_data.py", "test --example", "/tmp/test"):
            job("start", uid, "--process", "cargo", "--pid", "12345", "--command-hint", token, expect=(1,))
        job("start", uid, "--process", "cargo", "--pid", "12345", "--command-hint", "test",
            "--ssh-link", "build-1")
        job("start", uid, "--process", "duplicate", expect=(2,))
        # A normal heartbeat should tolerate an overlapping board write.
        with concurrent.futures.ThreadPoolExecutor(max_workers=1) as worker:
            descriptor = os.open(folder, os.O_RDONLY)
            try:
                fcntl.flock(descriptor, fcntl.LOCK_EX)
                beat = worker.submit(job, "renew", uid)
                time.sleep(0.15)
            finally:
                os.close(descriptor)
            assert beat.result()["entry"]["state"] == "started"
        row, = job("board")["jobs"]
        assert row["job"]["why"] == DETAILS[-1] and row["pid"] == 12345
        assert row["job"]["duration_minutes"] == 1200
        assert row["host"] == "Bench" and row["process"] == "cargo"
        assert row["activity"] == "Test" and row["command_hint"] == "test"
        assert row["ssh_link"] == "build-1"
        masked, = job("board", "--private")["jobs"]
        assert not {"id", "job", "process", "pid", "host", "activity", "command_hint", "ssh_link"}.intersection(masked)
        assert "Session-R" not in str(masked)
        job("finish", uid)
        job("renew", uid, expect=(2,))
        assert job("board")["jobs"][0]["state"] == "finished"
        direct = job("start", "--host", "#1", "--process", "python3", "--pid", "23456",
                     "--command-hint", "load_data.py", "--ssh-link", "load-2", *DETAILS)
        assert direct["entry"]["activity"] == "Data load"
        assert direct["entry"]["ssh_link"] == "load-2"
        assert "load-2" not in str(job("board", "--private"))
        assert "load_data.py" not in str(job("board", "--private"))
        assert direct["entry"]["cores"] == 0 and direct["entry"]["state"] == "started"
        assert job("resolve", *NEED)["selected"]["id"] == 1
        fresh, = job("board", "--clear-inactive")["jobs"]
        assert fresh["id"] == direct["job_id"]
        job("finish", direct["job_id"])
        # A briefly high live reading must not raise the first hold's budget
        # above the observed minimum, even if the dip later leaves the window.
        with sqlite3.connect(folder / "swarm.sqlite3") as db:
            db.execute("UPDATE latest SET available_ram=16106127360,free_disk=96636764160 WHERE host=1")
        first = job("reserve", "--ram-gib", "10", "--disk-gib", "44", *DETAILS)
        with sqlite3.connect(folder / "swarm.sqlite3") as db:
            db.execute("UPDATE load SET min_available_ram=16106127360,min_free_disk=96636764160 WHERE host=1")
        effective = job("place", "--host", "#1")["hosts"][0]
        assert effective["available_ram_gib"] == 2 and effective["free_disk_gib"] == 6
        job("finish", first["job_id"])
        # A corrupt board must never silently free held capacity.
        (folder / "leases.json").write_text("broken")
        for command in [("place", "--cores", "1"), ("resolve", *NEED),
                        ("reserve", *NEED, *DETAILS), ("board",)]:
            assert "agent board" in job(*command, expect=(3,))["error"]
        assert (folder / "leases.json").read_text() == "broken"


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        check(str(Path(sys.argv[1]).resolve()), Path(temp).resolve())
    print("Swarm job and resolver checks passed")
