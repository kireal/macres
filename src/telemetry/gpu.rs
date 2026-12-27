use std::collections::HashMap;

/// Adapter LUID, physical index and engine ordinal.
pub type EngineId = (u64, u32, u32);
pub type EngineReadings = HashMap<u32, Vec<(EngineId, f32)>>;

#[derive(Clone, Debug, Default)]
pub struct GpuSample {
    /// The integrated Apple GPU.
    pub adapters: Vec<GpuAdapter>,
    /// Per-PID busiest engine and sum of memory allocations across adapters.
    pub processes: HashMap<u32, ProcessGpu>,
    /// Only positive observations are stored. Use ProcessGpu.usage_pct to
    /// distinguish a reported zero from a missing counter.
    pub engines: EngineReadings,
}

#[derive(Clone, Debug, Default)]
pub struct GpuAdapter {
    pub name: String,
    pub luid: u64,
    pub physical_index: u32,
    pub renderer: Option<f32>,
    pub tiler: Option<f32>,
    pub separate_meter: bool,
    /// Overall AGX utilization (or active residency if AGX isn't published).
    pub usage_pct: Option<f32>,
    /// Fraction of the interval spent in an active power state.
    pub residency_pct: Option<f32>,
    pub device_pct: Option<f32>,
    /// Unified memory in use by graphics, and total unified memory.
    pub vram_used: Option<u64>,
    pub vram_total: u64,
    pub allocated: Option<u64>,
    pub power_w: Option<f32>,
    pub power_source: Option<&'static str>,
    pub temp_c: Option<f32>,
    pub clock_mhz: Option<u32>,

    pub processes: HashMap<u32, ProcessGpu>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ProcessGpu {
    pub usage_pct: Option<f32>,
    /// Usually unavailable for individual Apple GPU clients.
    pub vram_used: Option<u64>,
}

use super::host::ProcessSample;
use std::{ffi::c_void, time::Instant};

type Clients = HashMap<u64, (u32, u64)>;
#[repr(C)]
#[derive(Default)]
pub struct Graphics {
    util: i32,
    renderer: i32,
    tiler: i32,
    in_use: u64,
    allocated: u64,
    memory: bool,
}
unsafe extern "C" {
    fn mr_graphics(
        stats: *mut Graphics,
        ctx: *mut c_void,
        client: extern "C" fn(*mut c_void, u64, i32, u64),
    ) -> bool;
}
extern "C" fn client(ctx: *mut c_void, id: u64, pid: i32, ns: u64) {
    // SAFETY: the receiver lives for the complete synchronous IOKit walk.
    unsafe { &mut *ctx.cast::<Clients>() }.insert(id, (pid as u32, ns));
}

#[derive(Default)]
pub struct GraphicsSampler {
    clients: Clients,
    last: Option<Instant>,
}

fn client_rates(old: &Clients, new: &Clients, seconds: f64) -> HashMap<u32, f32> {
    let mut loads = HashMap::<u32, f32>::new();
    if seconds <= 0. {
        return loads;
    }
    // IORegistry's entry ID tracks a single client even when apps open
    // several queues. Rebase each new client independently as macmon does.
    for (id, &(pid, ns)) in new {
        if let Some(&(owner, prev)) = old.get(id)
            && owner == pid
            && let Some(delta) = ns.checked_sub(prev)
        {
            let rate = loads.entry(pid).or_default();
            *rate = (*rate + (delta as f64 * 1e-7 / seconds) as f32).min(100.);
        }
    }
    loads
}

impl GraphicsSampler {
    pub fn sample(&mut self, mut gpu: GpuAdapter, procs: &[ProcessSample]) -> GpuSample {
        let mut stats = Graphics {
            util: -1,
            renderer: -1,
            tiler: -1,
            ..Default::default()
        };
        let mut clients = Clients::new();
        // SAFETY: native code only borrows the two mutable outputs during this call.
        let success = unsafe { mr_graphics(&mut stats, (&raw mut clients).cast(), client) };
        let now = Instant::now();
        let sec = self
            .last
            .replace(now)
            .map_or(0., |t| (now - t).as_secs_f64());
        let mut sample = GpuSample::default();
        if success && !self.clients.is_empty() && sec > 0. {
            let rates = client_rates(&self.clients, &clients, sec);
            for p in procs {
                if !p.rates_valid {
                    continue;
                }
                let pct = rates.get(&p.pid).copied().unwrap_or_default();
                let entry = ProcessGpu {
                    usage_pct: Some(pct),
                    ..Default::default()
                };
                sample.processes.insert(p.pid, entry);
                if pct > 0. {
                    sample.engines.insert(p.pid, vec![((1, 0, 0), pct)]);
                }
            }
            gpu.processes = sample.processes.clone();
        }
        self.clients = clients;
        let pct = |p: i32| (0..=100).contains(&p).then_some(p as f32);
        gpu.device_pct = pct(stats.util);
        gpu.usage_pct = gpu.device_pct.or(gpu.residency_pct);
        gpu.tiler = pct(stats.tiler);
        gpu.renderer = pct(stats.renderer);
        if stats.memory {
            gpu.vram_used = Some(stats.in_use);
            gpu.allocated = Some(stats.allocated);
        }
        sample.adapters.push(gpu);
        sample
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn joins_existing_queues_excludes_new_queues_and_reused_owners() {
        let old = Clients::from([(1, (7, 100)), (2, (7, 20)), (3, (8, 9)), (4, (7, 100))]);
        let new = Clients::from([
            (1, (7, 100_000_100)),
            (2, (7, 20_000_020)),
            (3, (7, 1_000_000_000)),
            (5, (7, 1_000_000_000)),
        ]);
        assert_eq!(client_rates(&old, &new, 0.5)[&7], 24.);
    }
}
