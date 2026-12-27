//! All counters live on the sampler thread. The lightweight path remains
//! useful when IOReport/SMC is unavailable or the user disables sensors.
use super::{
    Sample,
    gpu::{GpuAdapter, GraphicsSampler},
    host::{HostSample, MemorySample},
    io::Devices,
    nettop::NetTop,
    power::{PowerSample, watts},
    processes::Processes,
};
use std::time::{Duration, Instant};

unsafe extern "C" {
    fn mr_ticks(out: *mut u32, capacity: u32) -> u32;
    fn mr_uptime() -> u64;
    fn mr_system_space(out: *mut u64) -> bool;
    fn mr_begin_sampling() -> *mut libc::c_void;
    fn mr_end_sampling(activity: *mut libc::c_void);
}

/// A token owned solely by the sampler thread. Unlike an idle-sleep assertion,
/// it only prevents App Nap from suspending the requested recording.
struct SamplingActivity(*mut libc::c_void);

impl SamplingActivity {
    fn start() -> Self {
        // SAFETY: transfers one retained activity token to this owner.
        Self(unsafe { mr_begin_sampling() })
    }
}

impl Drop for SamplingActivity {
    fn drop(&mut self) {
        // SAFETY: consumes this owner's token once. The bridge accepts null.
        unsafe { mr_end_sampling(self.0) }
    }
}

fn cpu_ticks() -> Vec<u32> {
    let mut buf = vec![0; 1024];
    // SAFETY: mr_ticks takes capacity in u32 units.
    let n = unsafe { mr_ticks(buf.as_mut_ptr(), buf.len() as u32) };
    buf.truncate(n as usize);
    buf
}
fn cpu_load(old: &[u32], new: &[u32]) -> Vec<f32> {
    if old.len() != new.len() {
        return vec![];
    }
    old.as_chunks::<4>()
        .0
        .iter()
        .zip(new.as_chunks::<4>().0)
        .map(|(a, b)| {
            let delta = |i: usize| u64::from(b[i].wrapping_sub(a[i]));
            let busy = delta(0) + delta(1) + delta(3);
            let total = busy + delta(2);
            busy as f32 * 100. / total.max(1) as f32
        })
        .collect()
}

fn chip() -> String {
    let mut buf = [0u8; 128];
    let mut len = buf.len();
    // SAFETY: bounded character buffer for the sysctl's string result.
    let rc = unsafe {
        libc::sysctlbyname(
            c"machdep.cpu.brand_string".as_ptr(),
            buf.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc == 0
        && let Ok(name) = std::ffi::CStr::from_bytes_until_nul(&buf)
    {
        return name.to_string_lossy().into_owned();
    }
    "Apple silicon".into()
}

impl From<&macmon::MemMetrics> for MemorySample {
    fn from(mem: &macmon::MemMetrics) -> Self {
        Self {
            used: mem.ram_usage,
            total: mem.ram_total,
            wired: mem.ram_wired,
            compressed: mem.ram_compressed,
            swap_used: mem.swap_usage,
            swap_total: mem.swap_total,
            pressure: mem.pressure_level,
            pressure_pct: mem.pressure_percent,
        }
    }
}

/// Accept the first source immediately. Require a second observation to
/// switch sources, for example from SMC to HID. A
/// missed reading always leaves a gap, never a replay of the last value.
#[derive(Default)]
struct MeterChoice {
    current: Option<&'static str>,
    candidate: Option<&'static str>,
}

impl MeterChoice {
    fn confirm(&mut self, source: &mut Option<&'static str>, value: &mut Option<f32>) {
        if source.is_none() || value.is_none() {
            self.candidate = None;
            return;
        }
        if self.current.is_none() || self.current == *source || self.candidate == *source {
            self.current = *source;
            self.candidate = None;
        } else {
            self.candidate = source.take();
            *value = None;
        }
    }
}

pub struct Sampler {
    temperature_meter: MeterChoice,
    system_meter: MeterChoice,
    activity: Option<SamplingActivity>,
    hardware: Option<macmon::Sampler>,
    retry: Option<Instant>,
    chip: String,
    ticks: Vec<u32>,
    devices: Devices,
    procs: Processes,
    gpu: GraphicsSampler,
    net: Option<NetTop>,
    retry_net: Option<Instant>,
}

impl Sampler {
    pub fn new() -> Self {
        Self {
            temperature_meter: MeterChoice::default(),
            system_meter: MeterChoice::default(),
            activity: None,
            hardware: None,
            retry: None,
            chip: chip(),
            ticks: vec![],
            devices: Devices::default(),
            procs: Processes::default(),
            gpu: GraphicsSampler::default(),
            net: None,
            retry_net: None,
        }
    }

    pub fn pause(&mut self) {
        // End nettop and reset every interval baseline during a pause.
        *self = Self::new();
    }

    fn metrics(&mut self, enabled: bool) -> Option<macmon::Metrics> {
        if !enabled {
            self.hardware = None;
            self.retry = None;
            return None;
        }
        if self.retry.is_some_and(|at| Instant::now() < at) {
            return None;
        }
        if self.hardware.is_none() {
            self.hardware = macmon::Sampler::new().ok();
            if self.hardware.is_none() {
                self.retry = Some(Instant::now() + Duration::from_secs(60));
                return None;
            }
            // Establish a clean baseline. Do not display a near-zero interval.
            let _ = self.hardware.as_mut()?.get_hardware_now();
            return None;
        }
        match self.hardware.as_mut()?.get_hardware_now() {
            Ok(m) => Some(m),
            Err(_) => {
                self.hardware = None;
                self.retry = Some(Instant::now() + Duration::from_secs(15));
                None
            }
        }
    }

    pub fn sample(&mut self, sensors: bool) -> Sample {
        let start = Instant::now();
        self.activity.get_or_insert_with(SamplingActivity::start);
        if self.net.as_mut().is_some_and(NetTop::exited) {
            self.net = None;
        }
        if self.net.is_none() && self.retry_net.is_none_or(|at| start >= at) {
            self.net = NetTop::start();
            self.retry_net = Some(start + Duration::from_secs(30));
        }
        let ticks = cpu_ticks();
        let fallback = cpu_load(&self.ticks, &ticks);
        self.ticks = ticks;
        let cores = (self.ticks.len() / 4) as u32;
        let mut host = HostSample {
            cpu_name: self.chip.clone(),
            physical_cores: cores,
            // SAFETY: independent, scalar system call.
            uptime_secs: unsafe { mr_uptime() },
            ..Default::default()
        };
        let mut gpu = GpuAdapter {
            luid: 1,
            name: format!("{} GPU", self.chip),
            separate_meter: true,
            ..Default::default()
        };
        let mut power = PowerSample::default();
        if let Some(m) = self.metrics(sensors) {
            let soc = self.hardware.as_ref().unwrap().get_soc_info();
            if soc.gpu_cores > 0 {
                gpu.name = format!("{}  ·  {} cores", self.chip, soc.gpu_cores)
            }
            let reported = m.cpu_tiers.iter().map(|t| t.cores.len()).sum::<usize>();
            if reported > 0
                && (cores == 0 || cores as usize == reported)
                && m.cpu_tiers
                    .iter()
                    .flat_map(|t| &t.cores)
                    .all(|c| c.active_ratio.is_finite())
            {
                host.physical_cores = reported as u32;
                let mut tiers = Vec::new();
                for tier in &m.cpu_tiers {
                    if tier.cores.is_empty() {
                        continue;
                    }
                    let label = if tier.label == "_" { "" } else { &tier.label };
                    tiers.push(format!("{}{label}", tier.cores.len()));
                    for (i, core) in tier.cores.iter().enumerate() {
                        host.cores.push(core.active_ratio.clamp(0., 1.) * 100.);
                        host.core_labels.push(format!("{label}{i}"));
                        host.core_clocks.push(core.freq_mhz);
                    }
                }
                host.topology = tiers.join("  +  ");
                // Show the fastest active tier, detail tooltips give per-core clocks.
                host.freq_mhz = m
                    .cpu_tiers
                    .iter()
                    .map(|tier| tier.freq_mhz)
                    .max()
                    .unwrap_or(0);
            }
            host.memory = MemorySample::from(&m.memory);
            if m.gpu_freq_mhz > 0 {
                gpu.clock_mhz = Some(m.gpu_freq_mhz);
                gpu.residency_pct = m
                    .gpu_active_ratio
                    .is_finite()
                    .then_some(m.gpu_active_ratio.clamp(0., 1.) * 100.);
            }
            gpu.power_w = watts(m.component_watts[1]);
            gpu.power_source = gpu.power_w.map(|_| "macmon GPU");
            gpu.temp_c = m.temp.gpu_temp_avg;
            power = PowerSample::from(&m);
        } else if let Ok(memory) = macmon::Sampler::memory_now() {
            host.memory = MemorySample::from(&memory);
        } else {
            (host.memory.used, host.memory.total) = macmon::sources::libc_ram().unwrap_or_default();
            (host.memory.swap_used, host.memory.swap_total) =
                macmon::sources::libc_swap().unwrap_or_default();
        }
        self.temperature_meter
            .confirm(&mut power.temp_source, &mut power.cpu_temp_c);
        self.system_meter
            .confirm(&mut power.total_source, &mut power.total_watts);
        if host.cores.is_empty() {
            host.cores = fallback;
        }
        if !host.cores.is_empty() {
            host.cpu_valid = true;
            host.cpu_pct = host.cores.iter().sum::<f32>() / host.cores.len() as f32;
        }
        gpu.vram_total = host.memory.total;
        (host.network, host.disk) = self.devices.sample();
        let mut space = [0u64; 2];
        // SAFETY: the function synchronously writes two u64 values on success.
        host.system_space = unsafe { mr_system_space(space.as_mut_ptr()) }.then_some(space);
        (host.processes, host.processes_valid) = self.procs.sample(host.physical_cores);
        if let Some(net) = &self.net {
            net.fill(&mut host.processes)
        }
        let gpu = self.gpu.sample(gpu, &host.processes);
        Sample {
            host,
            gpu,
            power,
            collection_ms: start.elapsed().as_secs_f32() * 1000.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn single_provider_miss_cannot_replace_the_active_meter() {
        let mut choice = MeterChoice::default();
        let mut read = |mut source: Option<&'static str>, mut value| {
            choice.confirm(&mut source, &mut value);
            (source, value)
        };
        assert_eq!(read(Some("die"), Some(52.)), (Some("die"), Some(52.)));
        assert_eq!(read(Some("zone"), Some(37.)), (None, None));
        assert_eq!(read(Some("die"), Some(54.)), (Some("die"), Some(54.)));
        assert_eq!(read(Some("zone"), Some(37.)), (None, None));
        assert_eq!(read(None, None), (None, None));
        assert_eq!(read(Some("zone"), Some(39.)), (None, None));
        assert_eq!(read(Some("zone"), Some(40.)), (Some("zone"), Some(40.)));
    }

    #[test]
    fn mach_ticks_wrap_and_ignore_idle() {
        assert_eq!(cpu_load(&[u32::MAX, 0, 0, 0], &[0, 1, 6, 0]), vec![25.]);
        assert!(cpu_load(&[], &[0; 4]).is_empty());
    }
}

#[cfg(test)]
mod live {
    use super::*;

    #[test]
    #[ignore = "On-device test for M-series Macs, including native process and disk counters"]
    fn mac_counters_survive_pause_and_sensor_opt_out() {
        let mut sampler = Sampler::new();
        for sensors in [true, false, true] {
            let first = sampler.sample(sensors);
            assert!(sampler.activity.as_ref().is_some_and(|a| !a.0.is_null()));
            assert!(!first.host.processes_valid && !first.host.cpu_valid);
            assert!(!first.host.disk.valid && !first.host.network.valid);
            std::thread::sleep(Duration::from_millis(1100));
            let data = sampler.sample(sensors);
            let host = &data.host;
            assert!(host.cpu_valid && (0.0..=100.).contains(&host.cpu_pct));
            assert_eq!(host.cores.len(), host.physical_cores as usize);
            assert!(
                host.physical_cores > 0
                    && host.memory.total > 0
                    && host.memory.used <= host.memory.total
            );
            assert!(host.memory.wired.is_some() && host.memory.compressed.is_some());
            assert!(host.processes_valid);
            let this = host
                .processes
                .iter()
                .find(|p| p.pid == std::process::id())
                .unwrap();
            assert!(this.rates_valid && this.memory > 0 && this.threads > 0 && this.disk_specific);
            assert!(this.started > 0 && this.parent_pid > 0);
            assert!(host.disk.valid && !host.disk.drives.is_empty());
            if !sensors {
                assert!(data.power.cpu_watts.is_none() && data.power.total_watts.is_none());
                assert!(host.core_labels.is_empty());
            }
            let gpu = data.gpu.adapters.first().unwrap();
            assert_eq!(gpu.vram_total, host.memory.total);
            eprintln!(
                "sensors={sensors} {} {} • {} cores • CPU {:.1}% • GPU {:?}% • RAM {} MiB • system {:?} W • CPU {:?} W • GPU {:?} W • {} drives • {} links • {} tasks",
                host.cpu_name,
                host.topology,
                host.cores.len(),
                host.cpu_pct,
                gpu.usage_pct,
                host.memory.used >> 20,
                data.power.total_watts,
                data.power.cpu_watts,
                gpu.power_w,
                host.disk.drives.len(),
                host.network.interfaces.len(),
                host.processes.len()
            );
            sampler.pause();
            assert!(sampler.activity.is_none());
            assert!(sampler.net.is_none() && sampler.hardware.is_none());
        }
    }

    #[test]
    #[ignore = "Run in isolation to count the sampler's mach_host_self send rights"]
    fn host_port_references_stay_bounded() {
        unsafe extern "C" {
            fn mach_port_get_refs(task: u32, name: u32, right: u32, refs: *mut u32) -> i32;
            fn mach_port_deallocate(task: u32, name: u32) -> i32;
        }
        #[allow(deprecated)]
        let refs = || unsafe {
            let port = libc::mach_host_self();
            let task = libc::mach_task_self();
            let mut count = 0;
            assert_eq!(mach_port_get_refs(task, port, 0, &mut count), 0);
            assert_eq!(mach_port_deallocate(task, port), 0);
            count
        };
        let mut sampler = macmon::Sampler::new().unwrap();
        let _ = sampler.get_hardware_now().unwrap();
        let start = refs();
        for _ in 0..100 {
            let _ = sampler.get_hardware_now().unwrap();
            let _ = macmon::sources::libc_ram().unwrap();
            let _ = cpu_ticks();
        }
        let end = refs();
        eprintln!("host references after 100 fast + 100 fallback reads: {start} -> {end}");
        assert!(end <= start + 1);
    }
}
