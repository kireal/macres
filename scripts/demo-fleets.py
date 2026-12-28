"""Open a disposable MacRes profile with three synthetic, local fleet reports."""
import argparse
import json
import math
from pathlib import Path
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
GIB = 1 << 30


def training(start, now, tick):
    workers = []
    for i in range(1, 21):
        state = {3: "pending", 5: "interrupted", 7: "done", 11: "pending", 17: "done"}.get(i, "running")
        if i == 5 and tick % 12 >= 3:
            state = "running"
        # A replacement receives its own ID even when the shard keeps its label.
        generation = (tick + 9) // 12 if i == 5 else 0
        worker = dict(id=f"i-demo-{generation:02}-{i:02}", label=f"Shard {i:02}", state=state,
                      cpus=4 if i % 3 else 8, total_ram_bytes=(16 if i % 3 else 32) * GIB)
        if state == "running":
            seen = 0 if i == 6 else tick
            worker.update(progress_pct=(i * 31 + seen * 3) % 100,
                          cpu_pct=round(68 + 26 * math.sin(i * 2.7 + seen * .43), 1),
                          used_ram_bytes=int((3 + i * 2.8 % 10) * GIB))
            if i == 6:
                worker["observed_ms"] = start - 420_000
        elif state == "done":
            worker["progress_pct"] = 100
        workers.append(worker)
    return dict(schema_version=1, label="AWS Spot · Training demo", observed_ms=now, workers=workers)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", nargs="?", type=Path, default=ROOT / "target/debug/macres")
    parser.add_argument("--snapshot", type=Path, help="Save a PNG and exit.")
    parser.add_argument("--size", default="1260x790")
    parser.add_argument("--private", action="store_true", help="Redact names in the PNG.")
    args = parser.parse_args()
    if args.private and not args.snapshot:
        parser.error("--private requires --snapshot")
    binary = args.binary.resolve()
    if not binary.is_file():
        parser.error("Build the debug app with cargo build --locked or pass the path to MacRes.")

    with tempfile.TemporaryDirectory(prefix="mr-fleets-") as home:
        env = {"HOME": home, "TMPDIR": home, "PATH": "/usr/bin:/bin:/usr/sbin:/sbin"}

        def sync(name, data, *flags):
            result = subprocess.run([binary, "swarm", "sync", name, "--json", *flags],
                                    input=json.dumps(data), text=True, env=env, check=True,
                                    capture_output=True, timeout=8)
            return json.loads(result.stdout)

        now = time.time_ns() // 1_000_000
        status = [dict(id=f"worker-{i}", state="running" if i < 4 else "pending")
                  for i in range(1, 6)]
        sync("batch-eval", dict(schema_version=1, label="Evaluation · Status only",
                                observed_ms=now - 45_000, workers=status))
        sync("overnight", dict(schema_version=1, label="Overnight · Last known states",
                               observed_ms=now - 1_200_000, workers=status[:3]))
        first = training(now, now, 0)
        preview = sync("spot-training", first, "--dry-run")
        print(f"Preview · {preview['added']} workers, changed={preview['changed']}", flush=True)
        saved = sync("spot-training", first)
        print(f"Applied · {saved['fleet']['fresh_running']} fresh running workers. No cloud calls.", flush=True)
        cmd = [binary, "--view", "fleets", "--size", args.size, "--counters-only"]
        if args.snapshot:
            cmd += ["--snapshot", args.snapshot.resolve(), "--after", "1", "--still"]
            if args.private:
                cmd += ["--private"]
            subprocess.run(cmd, env=env, check=True, timeout=30)
            return

        with subprocess.Popen(cmd, env=env) as app:
            tick = 0
            try:
                while app.poll() is None:
                    try:
                        app.wait(timeout=4)
                    except subprocess.TimeoutExpired:
                        tick += 1
                        sync("spot-training", training(now, time.time_ns() // 1_000_000, tick))
            finally:
                if app.poll() is None:
                    app.terminate()
            if app.returncode:
                raise SystemExit(app.returncode)


if __name__ == "__main__":
    main()
