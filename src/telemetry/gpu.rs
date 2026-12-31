use std::collections::HashMap;

/// The integrated Apple GPU.
#[derive(Clone, Debug, Default)]
pub struct Gpu {
    pub name: String,
    pub renderer: Option<f32>,
    pub tiler: Option<f32>,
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
    pub temp_c: Option<f32>,
    pub clock_mhz: Option<u32>,
    /// Load per PID. A missing entry is a missing counter, never a zero.
    pub processes: HashMap<u32, f32>,
    /// True when per-process GPU counters were sampled for this tick.
    pub gpu_valid: bool,
}

impl Gpu {
    #[allow(dead_code)]
    pub fn process_load(&self, pid: u32, rates_valid: bool) -> Option<f32> {
        if let Some(&load) = self.processes.get(&pid) {
            Some(load)
        } else if self.gpu_valid && rates_valid {
            Some(0.0)
        } else {
            None
        }
    }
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
    scratch: Clients,
    rates: HashMap<u32, f32>,
    last: Option<Instant>,
}

fn fill_client_rates(old: &Clients, new: &Clients, seconds: f64, loads: &mut HashMap<u32, f32>) {
    loads.clear();
    if seconds <= 0. {
        return;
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
}

#[cfg(test)]
fn client_rates(old: &Clients, new: &Clients, seconds: f64) -> HashMap<u32, f32> {
    let mut loads = HashMap::new();
    fill_client_rates(old, new, seconds, &mut loads);
    loads
}

impl GraphicsSampler {
    pub fn sample(&mut self, mut gpu: Gpu, procs: &[ProcessSample]) -> Gpu {
        let mut stats = Graphics {
            util: -1,
            renderer: -1,
            tiler: -1,
            ..Default::default()
        };
        self.scratch.clear();
        // SAFETY: native code only borrows the two mutable outputs during this call.
        let success = unsafe { mr_graphics(&mut stats, (&raw mut self.scratch).cast(), client) };
        let now = Instant::now();
        let sec = self
            .last
            .replace(now)
            .map_or(0., |t| (now - t).as_secs_f64());
        if success && !self.clients.is_empty() && sec > 0. {
            fill_client_rates(&self.clients, &self.scratch, sec, &mut self.rates);
            gpu.gpu_valid = true;
            gpu.processes = procs
                .iter()
                .filter(|p| p.rates_valid)
                .map(|p| (p.pid, self.rates.get(&p.pid).copied().unwrap_or_default()))
                .collect();
        }
        std::mem::swap(&mut self.clients, &mut self.scratch);
        self.scratch.clear();
        let pct = |p: i32| (0..=100).contains(&p).then_some(p as f32);
        gpu.device_pct = pct(stats.util);
        gpu.usage_pct = gpu.device_pct.or(gpu.residency_pct);
        gpu.tiler = pct(stats.tiler);
        gpu.renderer = pct(stats.renderer);
        if stats.memory {
            gpu.vram_used = Some(stats.in_use);
            gpu.allocated = Some(stats.allocated);
        }
        gpu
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
