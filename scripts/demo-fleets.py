"""Open a disposable MacRes profile with three synthetic, local fleet reports."""
import argparse
import json
import math
from pathlib import Path
import shlex
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
GIB = 1 << 30


def processes(worker, index):
    # Synthetic executable names only. PIDs intentionally repeat across hosts.
    if index == 1:
        rows = [
            (1402, 0, "claude", 3, 8),
            (1513, 1402, "agent", 2, 5),
            (1540, 1513, "zsh", 0, 1),
            (1548, 1540, "ssh", 2, 1),
            (1590, 1513, "rg", 1, 2),
        ]
    elif index == 2:
        rows = [
            (1402, 0, "sshd-session", 1, 1),
            (1513, 1402, "bash", 0, 1),
            (1540, 1513, "python3", 54, 39),
            (1548, 1540, "data-loader", 22, 19),
            (1561, 1540, "data-loader", 18, 17),
        ]
    elif index % 2 or index == 4:
        rows = [
            (1402, 0, "claude", 3, 8),
            (1513, 1402, "agent", 2, 5),
            (1540, 1513, "zsh", 0, 1),
            (1548, 1540, "python3", 51, 39),
            (1587, 1548, "data-loader", 17, 13),
            (1590, 1548, "data-loader", 16, 11),
            (1629, 1513, "rg", 4, 2),
            (1778, 1402, "git", 1, 1),
        ]
    else:
        rows = [
            (1402, 0, "codex", 2, 5),
            (1513, 1402, "bash", 0, 1),
            (1540, 1513, "cargo", 2, 3),
            (1548, 1540, "rustc", 49, 32),
            (1561, 1540, "rustc", 41, 25),
        ]
    tasks = [dict(pid=pid, ppid=parent, name=name, start_ticks=pid * 100,
                 cpu_pct=round(worker["cpu_pct"] * cpu / 100, 1),
                 memory_bytes=worker["used_ram_bytes"] * ram // 100)
            for pid, parent, name, cpu, ram in rows]
    if index == 2:
        tasks[2]["command_hint"] = "load_data.py"
    elif index == 4:
        tasks[3]["command_hint"] = "train.py"
    elif index > 2 and index % 2:
        tasks[3]["command_hint"] = "load_data.py"
    if index in (1, 2):
        tasks[0].update(launcher=dict(agent="Claude", session="build-47"), task="Load training data")
    elif index == 4:
        tasks[0].update(launcher=dict(agent="Claude", session="eval-08"), task="Train baseline")
    elif index % 2:
        tasks[0].update(launcher=dict(agent="Claude", session="prep-31"), task="Prepare image shards")
    else:
        tasks[0].update(launcher=dict(agent="Codex", session="build-09"), task="Compile workers")
    if index == 1:
        tasks[3]["launcher"] = tasks[0]["launcher"]
        tasks[3]["ssh_link"] = "dispatch-gpu"
    if index == 2:
        tasks[0]["ssh_link"] = "dispatch-gpu"
    return tasks


def training(start, now, tick, trees=False):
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
            if trees:
                if i == 1:
                    worker["label"] = "Coordinator"
                if i == 2:
                    worker["label"] = "GPU worker"
                    worker.update(cpus=48, cpu_pct=82 + 5 * math.sin(tick * .31),
                                  used_ram_bytes=42 * GIB, total_ram_bytes=96 * GIB)
                worker["processes"] = processes(worker, i)
        elif state == "done":
            worker["progress_pct"] = 100
        workers.append(worker)
    return dict(schema_version=1, label="AWS Spot · Training demo", observed_ms=now, workers=workers)


def example(binary, home, now):
    # Keep both the sample file and every command scoped to this demo.
    report = Path(home) / "canary.json"
    report.write_text(json.dumps(dict(
        schema_version=1, label="Spot canary · Agent example", observed_ms=now,
        ttl_seconds=3600, workers=[
            dict(id="i-canary-01", state="running", cpus=4, cpu_pct=60, progress_pct=25),
            dict(id="i-canary-02", state="pending"),
        ]), indent=2) + "\n")
    cli = shlex.join(["env", f"HOME={home}", str(binary), "swarm"])
    source = shlex.quote(str(report))
    print("\nAdd a fourth fleet from another terminal while this window is open.")
    print(f"{cli} sync spot-canary --dry-run < {source}")
    print(f"{cli} sync spot-canary < {source}")
    print(f"{cli} show spot-canary")
    print(f"{cli} forget spot-canary", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", nargs="?", type=Path, default=ROOT / "target/debug/macres")
    parser.add_argument("--snapshot", type=Path, help="Save a PNG and exit.")
    parser.add_argument("--size", default="1260x790")
    parser.add_argument("--private", action="store_true", help="Redact names in the PNG.")
    parser.add_argument("--trees", action="store_true", help="Show synthetic agent and worker process trees.")
    parser.add_argument("--tasks", action="store_true", help="Summarize synthetic tasks across workers.")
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

        def evaluation(at):
            sync("batch-eval", dict(schema_version=1, label="Evaluation · Status only",
                                    observed_ms=at - 45_000, workers=status))

        evaluation(now)
        sync("overnight", dict(schema_version=1, label="Overnight · Last known states",
                               observed_ms=now - 1_200_000, workers=status[:3]))
        first = training(now, now, 0, args.trees or args.tasks)
        preview = sync("spot-training", first, "--dry-run")
        print(f"Preview · {preview['added']} workers, changed={preview['changed']}", flush=True)
        saved = sync("spot-training", first)
        print(f"Applied · {saved['fleet']['fresh_running']} fresh running workers. No cloud calls.", flush=True)
        view = "fleet-tasks" if args.tasks else "fleet-launchers" if args.trees else "fleets"
        cmd = [binary, "--view", view, "--size", args.size, "--counters-only"]
        if args.snapshot:
            cmd += ["--snapshot", args.snapshot.resolve(), "--after", "1", "--still"]
            if args.private:
                cmd += ["--private"]
            subprocess.run(cmd, env=env, check=True, timeout=30)
            return

        example(binary, home, now)
        with subprocess.Popen(cmd, env=env) as app:
            tick = 0
            try:
                while app.poll() is None:
                    try:
                        app.wait(timeout=4)
                    except subprocess.TimeoutExpired:
                        tick += 1
                        at = time.time_ns() // 1_000_000
                        if tick % 15 == 0:
                            evaluation(at)
                        sync("spot-training", training(now, at, tick, args.trees or args.tasks))
            finally:
                if app.poll() is None:
                    app.terminate()
            if app.returncode:
                raise SystemExit(app.returncode)


if __name__ == "__main__":
    main()
