"""Measure macOS CLI peak memory on one synthetic week, without a live profile."""
from datetime import datetime, timezone
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile


def seed(home, end):
    history = home / "Library/Application Support/MacRes/History"
    history.mkdir(mode=0o700, parents=True)
    path = history / "swarm.sqlite3"
    path.touch(mode=0o600)
    db = sqlite3.connect(path)
    db.executescript((Path(__file__).resolve().parents[1] / "src/archive/schema.sql").read_text())
    start = end - 7 * 86_400_000
    db.execute("INSERT INTO runs VALUES(1,?,?,?,'fixture',0)", (start, end, end))
    for host in range(1, 5):
        db.execute("INSERT INTO hosts VALUES(?,?,?,'macOS','Sample',?)",
                   (host, bytes([host]) * 32, f'Workstation "{host}"', start))
        db.execute("INSERT INTO sessions VALUES(?,?,1,0,?,?,?,'done')",
                   (host, host, start, end, end))
        db.execute("""INSERT INTO latest VALUES(?,1,?,'live',?,5000,8,25,
                   1024,4096,512,2048,100,200,400,500)""", (host, host, end))
        db.execute("""WITH RECURSIVE minutes(n,ms) AS
                   (VALUES(0,?2) UNION ALL SELECT n+1,ms+60000 FROM minutes WHERE n<10079)
                   INSERT INTO load SELECT ?1,ms,?1,60000,ms,ms+60000,60000,60000,
                   4800*((n+?1)%80),480000,(n+?1)%80,0,60000,
                   8589934592*60000,8589934592,17179869184*60000,42949672960,85899345920,
                   60000,60000,n*5000,40000000,60000,9000000,450000,12 FROM minutes""",
                   (host, start))
    db.commit()
    db.close()


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("Usage: python3 scripts/measure-reports.py MACRES [MACRES ...]")
    midnight = datetime.now(timezone.utc).replace(hour=0, minute=0, second=0, microsecond=0)
    with tempfile.TemporaryDirectory() as temp:
        home = Path(temp).resolve()
        seed(home, int(midnight.timestamp()) * 1000)
        for binary in sys.argv[1:]:
            for flags in ([], ["--json"]):
                cmd = [str(Path(binary).resolve()), "swarm", "report", "--since", "7d",
                       "--until", str(midnight.date()), "--by", "minute", *flags]
                print(" ".join(cmd), flush=True)
                subprocess.run(["/usr/bin/time", "-l", *cmd], check=True,
                               env={"HOME": str(home), "PATH": "/usr/bin:/bin"},
                               stdout=subprocess.DEVNULL)
