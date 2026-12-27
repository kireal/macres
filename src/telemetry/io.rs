//! The same IFMIB and physical driver counters macmon uses, retained by
//! device so plugging in an SSD or changing links cannot spike a chart.
use super::host::{DiskSample, DriveSample, InterfaceSample, NetworkSample};
use std::{
    collections::HashMap,
    ffi::{CStr, c_char, c_void},
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Devices {
    interfaces: HashMap<String, [u64; 2]>,
    drives: HashMap<u64, [u64; 2]>,
    volumes: HashMap<u64, (u64, u64)>,
    refreshed: Option<Instant>,
    last: Option<Instant>,
}

fn delta(previous: Option<&[u64; 2]>, cur: [u64; 2], sec: f64) -> Option<[u64; 2]> {
    if sec <= 0. {
        return None;
    }
    let p = previous?;
    Some([
        (cur[0].checked_sub(p[0])? as f64 / sec) as u64,
        (cur[1].checked_sub(p[1])? as f64 / sec) as u64,
    ])
}

// SAFETY: the caller must match the MIB with its native output type.
unsafe fn mib<T>(mut path: impl AsMut<[i32]>) -> Option<T> {
    let path = path.as_mut();
    let mut out = std::mem::MaybeUninit::uninit();
    let mut length = size_of::<T>();
    let rc = unsafe {
        libc::sysctl(
            path.as_mut_ptr(),
            path.len() as u32,
            out.as_mut_ptr() as _,
            &mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc != 0 || length != size_of::<T>() {
        return None;
    }
    Some(unsafe { out.assume_init() })
}

fn links() -> Vec<InterfaceSample> {
    let [net, link, generic] = [libc::CTL_NET, libc::PF_LINK, libc::NETLINK_GENERIC];
    // SAFETY: net/if_mib.h declares IFCOUNT as int, GENERAL as ifmibdata.
    let count =
        unsafe { mib::<i32>([net, link, generic, libc::IFMIB_SYSTEM, libc::IFMIB_IFCOUNT]) }
            .unwrap_or_default();
    (1..=count)
        .filter_map(|index| {
            let x = unsafe {
                mib::<libc::ifmibdata>([
                    net,
                    link,
                    generic,
                    libc::IFMIB_IFDATA,
                    index,
                    libc::IFDATA_GENERAL,
                ])
            }?;
            let bytes = x.ifmd_name.map(|b| b as u8);
            let name = CStr::from_bytes_until_nul(&bytes)
                .ok()?
                .to_string_lossy()
                .into_owned();
            if x.ifmd_data.ifi_type != 6
                || name.starts_with("vmenet")
                || x.ifmd_flags & libc::IFF_UP as u32 == 0
            {
                return None;
            }
            let received = x.ifmd_data.ifi_ibytes;
            let sent = x.ifmd_data.ifi_obytes;
            if received == 0 && sent == 0 {
                return None;
            }
            let speed = x.ifmd_data.ifi_baudrate;
            let description = if (1_000_000..1_000_000_000_000).contains(&speed) {
                format!("{} Mb/s link", speed / 1_000_000)
            } else {
                "Physical interface".into()
            };
            Some(InterfaceSample {
                name,
                description,
                received,
                sent,
                ..Default::default()
            })
        })
        .collect()
}

type DriveList = Vec<(u64, DriveSample, [u64; 2])>;
type Volumes = HashMap<u64, (u64, u64)>;

unsafe extern "C" {
    fn mr_drives(
        ctx: *mut c_void,
        callback: extern "C" fn(*mut c_void, u64, *const c_char, *const c_char, u64, u64, u64),
    );
    fn mr_volumes(ctx: *mut c_void, callback: extern "C" fn(*mut c_void, u64, u64, u64));
}

extern "C" fn drive(
    ctx: *mut c_void,
    id: u64,
    bsd: *const c_char,
    model: *const c_char,
    size: u64,
    read: u64,
    write: u64,
) {
    // SAFETY: mr_drives supplies two valid strings for this callback.
    let string = |s| unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned();
    let list = unsafe { &mut *ctx.cast::<DriveList>() };
    list.push((
        id,
        DriveSample {
            name: string(bsd),
            model: string(model),
            size,
            ..Default::default()
        },
        [read, write],
    ));
}

extern "C" fn volume(ctx: *mut c_void, id: u64, capacity: u64, free: u64) {
    // SAFETY: ctx is the borrowed volumes map for this synchronous call.
    let volumes = unsafe { &mut *ctx.cast::<Volumes>() };
    // Multiple APFS volumes share a container. Never sum them.
    let entry = volumes.entry(id).or_default();
    if capacity > entry.0 {
        *entry = (capacity, capacity.saturating_sub(free))
    }
}

impl Devices {
    pub fn sample(&mut self) -> (NetworkSample, DiskSample) {
        let now = Instant::now();
        let sec = self
            .last
            .replace(now)
            .map_or(0., |t| (now - t).as_secs_f64());
        let mut interfaces = links();
        let mut net = NetworkSample {
            valid: !interfaces.is_empty(),
            ..Default::default()
        };
        let mut latest = HashMap::new();
        for n in &mut interfaces {
            let bytes = [n.received, n.sent];
            if let Some([down, up]) = delta(self.interfaces.get(&n.name), bytes, sec) {
                n.valid = true;
                n.down_bps = down;
                n.up_bps = up;
                net.down_bps += down;
                net.up_bps += up;
            } else {
                net.valid = false
            }
            latest.insert(n.name.clone(), bytes);
            net.received += n.received;
            net.sent += n.sent;
        }
        self.interfaces = latest;
        net.interfaces = interfaces;
        let mut list = DriveList::new();
        // SAFETY: neither callback nor pointer escapes its call.
        unsafe { mr_drives((&raw mut list).cast(), drive) };
        if self
            .refreshed
            .is_none_or(|at| now.duration_since(at) >= Duration::from_secs(30))
            || list.len() != self.drives.len()
            || list.iter().any(|d| !self.drives.contains_key(&d.0))
        {
            self.refreshed = Some(now);
            self.volumes.clear();
            unsafe { mr_volumes((&raw mut self.volumes).cast(), volume) };
        }
        let mut disk = DiskSample {
            valid: !list.is_empty(),
            ..Default::default()
        };
        let mut next = HashMap::new();
        for (id, mut d, bytes) in list {
            if let Some([read, write]) = delta(self.drives.get(&id), bytes, sec) {
                d.valid = true;
                d.read_bps = read;
                d.write_bps = write;
                disk.read_bps += read;
                disk.write_bps += write;
            } else {
                disk.valid = false
            }
            if let Some(&(total, used)) = self.volumes.get(&id) {
                d.total = total;
                d.used = used;
                disk.total += total;
                disk.used += used
            }
            next.insert(id, bytes);
            disk.drives.push(d);
        }
        self.drives = next;
        disk.drives.sort_by(|a, b| a.name.cmp(&b.name));
        (net, disk)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changed_device_or_counter_reset_never_spikes() {
        assert_eq!(delta(None, [1200000, 5000], 1.), None);
        assert_eq!(delta(Some(&[100, 200]), [99, 250], 1.), None);
        assert_eq!(delta(Some(&[100, 200]), [120, 250], 0.5), Some([40, 100]));
    }
}
