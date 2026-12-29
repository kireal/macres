//! Sizes are bytes and *_bps rates are bytes/s.
#[derive(Debug, Clone, Default)]
pub struct HostSample {
    pub cpu_name: String,
    /// False until two complete processor snapshots bracket an interval.
    pub cpu_valid: bool,
    pub cpu_pct: f32,
    /// One entry per core, in tier order when macmon is available.
    pub cores: Vec<f32>,
    pub core_labels: Vec<String>,
    pub core_clocks: Vec<u32>,
    pub topology: String,
    pub physical_cores: u32,
    /// Estimated active frequency. Zero when performance data is unavailable.
    pub freq_mhz: u32,
    pub uptime_secs: u64,
    pub memory: MemorySample,
    pub network: NetworkSample,
    pub disk: DiskSample,
    /// Available and total bytes on the startup data volume.
    pub system_space: Option<[u64; 2]>,
    /// The process list has a complete interval for calculating rates.
    /// Names, PIDs, memory and thread counts are available even at baseline.
    pub processes_valid: bool,
    pub processes: Vec<ProcessSample>,
}

impl HostSample {
    pub fn tier(&self, i: usize) -> Option<u8> {
        self.core_labels
            .get(i)?
            .as_bytes()
            .first()
            .copied()
            .filter(u8::is_ascii_alphabetic)
    }

    /// Keep a core tier together. Split larger groups across adjacent
    /// columns and fall back to a balanced grid with Mach-only samples.
    pub fn core_columns(&self) -> Vec<usize> {
        let n = self.cores.len();
        let mut tiers = vec![0];
        for i in 1..n {
            if self.tier(i) != self.tier(i - 1) {
                tiers.push(i);
            }
        }
        if !(2..=4).contains(&tiers.len()) || self.core_labels.len() != n {
            let rows = n.div_ceil(if n > 12 { 4 } else { 2 }).max(1);
            return (0..n).step_by(rows).map(|i| (n - i).min(rows)).collect();
        }
        tiers.push(n);
        let mut max_rows = n.div_ceil(4).max(6);
        while tiers
            .windows(2)
            .map(|v| (v[1] - v[0]).div_ceil(max_rows))
            .sum::<usize>()
            > 4
        {
            max_rows += 1;
        }
        let mut counts = Vec::with_capacity(4);
        for v in tiers.windows(2) {
            let count = v[1] - v[0];
            let columns = count.div_ceil(max_rows);
            counts.extend((0..columns).map(|i| count / columns + usize::from(i < count % columns)));
        }
        counts
    }

    pub fn core_label(&self, i: usize) -> String {
        self.core_labels
            .get(i)
            .map_or_else(|| format!("Core {i:02}"), |label| format!("Core {label}"))
    }
}

#[derive(Debug, Clone, Default)]
pub struct MemorySample {
    pub used: u64,
    pub total: u64,
    pub wired: Option<u64>,
    pub compressed: Option<u64>,
    pub swap_used: u64,
    pub swap_total: u64,
    pub pressure: Option<u8>,
    pub pressure_pct: Option<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct NetworkSample {
    /// Both directions have valid deltas from all selected interfaces.
    pub valid: bool,
    pub down_bps: u64,
    pub up_bps: u64,
    pub received: u64,
    pub sent: u64,
    pub interfaces: Vec<InterfaceSample>,
}

#[derive(Debug, Clone, Default)]
pub struct InterfaceSample {
    pub name: String,
    pub description: String,
    /// This adapter has an uninterrupted pair of byte counter readings.
    pub valid: bool,
    pub down_bps: u64,
    pub up_bps: u64,
    pub received: u64,
    pub sent: u64,
}

#[derive(Debug, Clone, Default)]
pub struct DiskSample {
    /// Both rate counters are available. Capacity is independent of this flag.
    pub valid: bool,
    /// Sum of physical device rates, excluding disk images.
    pub read_bps: u64,
    pub write_bps: u64,
    /// Capacity of the largest user filesystem on each drive.
    pub total: u64,
    pub used: u64,
    pub drives: Vec<DriveSample>,
}

#[derive(Debug, Clone, Default)]
pub struct DriveSample {
    pub model: String,
    pub size: u64,
    pub name: String,
    /// Valid read and write rates for this volume on this tick.
    pub valid: bool,
    pub read_bps: u64,
    pub write_bps: u64,
    pub total: u64,
    pub used: u64,
}

#[derive(Debug, Clone, Default)]
pub struct ProcessSample {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    /// Owning app, when known. The executable name stays available separately.
    pub application: Option<std::sync::Arc<str>>,
    pub system_service: bool,
    /// CPU and I/O deltas belong to the same process instance. New or
    /// recycled PIDs have instantaneous memory information but no rate yet.
    pub rates_valid: bool,
    /// Share of the whole machine, even with simultaneous multithreading.
    pub cpu_pct: f32,
    pub cpu_seconds: Option<u64>,
    /// Physical footprint where permitted, otherwise resident bytes.
    pub memory: u64,
    pub read_bps: u64,
    pub write_bps: u64,
    /// True only when both disk counters cover the current interval.
    pub disk_specific: bool,
    pub network_bps: Option<u64>,
    /// Zero when thread information is protected.
    pub threads: u32,
    /// Unix microseconds, paired with PID to identify a process instance.
    pub started: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu_columns_follow_available_tiers_and_fit_four_across() {
        for (groups, columns) in [
            (vec![6, 4], vec![6, 4]),
            (vec![4, 8], vec![4, 4, 4]),
            (vec![4, 6, 6], vec![4, 6, 6]),
            (vec![8, 24], vec![8, 8, 8, 8]),
        ] {
            let mut host = HostSample::default();
            for (name, n) in ["E", "P", "S"].into_iter().zip(groups) {
                for i in 0..n {
                    host.core_labels.push(format!("{name}{i}"));
                    host.cores.push(0.);
                }
            }
            assert_eq!(host.core_columns(), columns);
            host.core_labels.clear();
            assert_eq!(host.core_columns().iter().sum::<usize>(), host.cores.len());
        }
    }
}
