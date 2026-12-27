//! Sizes are bytes and *_bps rates are bytes/s.
#[derive(Debug, Clone, Default)]
pub struct HostSample {
    pub cpu_name: String,
    /// False until two complete processor snapshots bracket an interval.
    pub cpu_valid: bool,
    pub cpu_pct: f32,
    /// One entry per logical processor in processor group / CPU order.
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
    /// The process list has a complete interval for calculating rates.
    /// Names, PIDs, memory and thread counts are available even at baseline.
    pub processes_valid: bool,
    pub processes: Vec<ProcessSample>,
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
