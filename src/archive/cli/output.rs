use super::{GIB, Value};

fn number(v: &Value, scale: f64, suffix: &str) -> String {
    v.as_f64()
        .map_or_else(|| "—".to_owned(), |n| format!("{:.1}{suffix}", n / scale))
}

fn date(v: &Value) -> String {
    let Some(ms) = v.as_i64() else {
        return "—".into();
    };
    let t: libc::time_t = ms / 1000;
    // SAFETY: gmtime_r synchronously initializes the provided struct.
    let mut parts = std::mem::MaybeUninit::<libc::tm>::uninit();
    if unsafe { libc::gmtime_r(&t, parts.as_mut_ptr()) }.is_null() {
        return "—".into();
    }
    let time = unsafe { parts.assume_init() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}Z",
        time.tm_year + 1900,
        time.tm_mon + 1,
        time.tm_mday,
        time.tm_hour,
        time.tm_min,
        time.tm_sec
    )
}

pub(super) fn human(data: &Value) -> String {
    use std::fmt::Write;
    let mut text = String::new();
    let query = data["command"].as_str().unwrap_or_default();
    let _ = writeln!(text, "Swarm · {query} · {}", date(&data["as_of_ms"]));
    if let Some(window) = data.get("window") {
        let _ = writeln!(
            text,
            "Window   {} → {}",
            date(&window["start_ms"]),
            date(&window["end_ms"])
        );
    }
    if let Some(runs) = data["runs"].as_array() {
        for r in runs {
            let _ = writeln!(
                text,
                "#{}   {}   {} → {}   v{}   {} dropped",
                r["run"],
                r["state"].as_str().unwrap_or_default(),
                date(&r["started_ms"]),
                if r["ended_ms"].is_null() {
                    format!("last seen {}", date(&r["heartbeat_ms"]))
                } else {
                    date(&r["ended_ms"])
                },
                r["version"].as_str().unwrap_or(""),
                r["dropped"]
            );
        }
        return text;
    }
    let s = &data["swarm_latest"];
    if !s.is_null() {
        let _ = writeln!(
            text,
            "{} fresh   CPU {}   {} spare cores   {} RAM available   {} disk free",
            s["fresh_hosts"],
            number(&s["cpu_pct"], 1., "%"),
            number(&s["spare_cores"], 1., ""),
            number(&s["available_ram_bytes"], GIB, " GiB"),
            number(&s["free_disk_bytes"], GIB, " GiB")
        );
    }
    let s = &data["swarm"];
    if !s.is_null() {
        let _ = writeln!(
            text,
            "Measured across {} hosts   CPU {}   {} busy / {} observed core hours   RAM {} used",
            s["hosts_contributing"],
            number(&s["avg_cpu_pct"], 1., "%"),
            number(&s["busy_core_hours"], 1., ""),
            number(&s["observed_core_hours"], 1., ""),
            number(&s["avg_ram_used_pct"], 1., "%")
        );
        let _ = writeln!(
            text,
            "  Disk read {} / wrote {}   Network received {} / sent {}",
            number(&s["read_bytes"], GIB, " GiB"),
            number(&s["write_bytes"], GIB, " GiB"),
            number(&s["down_bytes"], GIB, " GiB"),
            number(&s["up_bytes"], GIB, " GiB")
        );
    }
    for h in data["hosts"].as_array().into_iter().flatten() {
        let _ = writeln!(
            text,
            "\n{}  #{}  {}  {}",
            h["name"].as_str().unwrap_or(""),
            h["id"],
            h["platform"].as_str().unwrap_or(""),
            h["processor"].as_str().unwrap_or("")
        );
        if h["nested"] == true {
            let _ = writeln!(text, "  Guest · excluded from Swarm totals");
        }
        if let Some(list) = h["sessions"].as_array() {
            for s in list {
                let _ = writeln!(
                    text,
                    "  Session #{}  run #{}   {} → {}   {}",
                    s["session"],
                    s["run"],
                    date(&s["started_ms"]),
                    date(&s["last_seen_ms"]),
                    s["reason"].as_str().unwrap_or_default()
                );
            }
        }
        if let Some(top) = h["processes"].as_array() {
            for p in top {
                let _ = writeln!(
                    text,
                    "  {:<25} {:>6} peak CPU   {:>10} peak RAM   last {}",
                    p["name"].as_str().unwrap_or(""),
                    number(&p["peak_cpu_pct"], 1., "%"),
                    number(&p["peak_memory_bytes"], GIB, " GiB"),
                    date(&p["last_ms"])
                );
            }
        }
        if !h["latest"].is_null() {
            let l = &h["latest"];
            let _ = writeln!(
                text,
                "  {} · {} ago   CPU {}   {} spare cores   {} RAM available   {} disk free",
                l["state"].as_str().unwrap_or(""),
                number(&l["age_seconds"], 1., "s"),
                number(&l["cpu_pct"], 1., "%"),
                number(&l["spare_cores"], 1., ""),
                number(&l["available_ram_bytes"], GIB, " GiB"),
                number(&l["free_disk_bytes"], GIB, " GiB")
            );
            let _ = writeln!(
                text,
                "  Disk ↓{} ↑{}   Network ↓{} ↑{}",
                number(&l["read_bps"], 1_048_576., " MiB/s"),
                number(&l["write_bps"], 1_048_576., " MiB/s"),
                number(&l["down_bps"], 1_048_576., " MiB/s"),
                number(&l["up_bps"], 1_048_576., " MiB/s")
            );
        }
        let mut load = |r: &Value| {
            let _ = writeln!(
                text,
                "  {}   CPU {} avg / {} peak   {} spare cores avg   {} RAM minimum available   {} disk minimum free   {} covered",
                date(&r["start_ms"]),
                number(&r["avg_cpu_pct"], 1., "%"),
                number(&r["peak_cpu_pct"], 1., "%"),
                number(&r["avg_spare_cores"], 1., ""),
                number(&r["min_available_ram_bytes"], GIB, " GiB"),
                number(&r["min_free_disk_bytes"], GIB, " GiB"),
                number(&r["coverage_pct"], 1., "%")
            );
        };
        if !h["load"].is_null() {
            load(&h["load"]);
        }
        for r in h["buckets"].as_array().into_iter().flatten() {
            load(r);
        }
    }
    text
}
