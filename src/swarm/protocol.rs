//! Parse only the aggregate line emitted by collect.zsh. Local and remote
//! timestamps have different origins. Divide by the remote interval and
//! assess freshness on the receiving Mac.
use super::Reading;

#[derive(Default)]
pub(super) struct Decoder {
    last: Option<(u64, f64)>,
}

fn bytes(token: &str) -> Result<Option<u64>, ()> {
    if token == "-" {
        return Ok(None);
    }
    let (&unit, rest) = token.as_bytes().split_last().ok_or(())?;
    let power = b"BKMGTPE".iter().position(|c| *c == unit).ok_or(())?;
    let number = std::str::from_utf8(rest)
        .map_err(|_| ())?
        .parse::<f64>()
        .map_err(|_| ())?;
    let n = number * (1_u64 << (10 * power)) as f64;
    if !n.is_finite() || n < 0. || n >= u64::MAX as f64 {
        return Err(());
    }
    Ok(Some(n.round() as u64))
}

fn rates(a: &str, b: &str, dt: f64) -> Result<Option<[u64; 2]>, ()> {
    Ok(bytes(a)?
        .zip(bytes(b)?)
        .map(|(x, y)| [x, y].map(|n| (n as f64 / dt).round() as u64)))
}

impl Decoder {
    /// None is the first interval baseline or a sampling gap.
    pub fn parse(&mut self, line: &str) -> Result<Option<Reading>, ()> {
        let mut fields = line.split_ascii_whitespace();
        let [
            Some("MR1"),
            Some(seq),
            Some(stamp),
            Some(idle),
            Some(used),
            Some(total),
            Some(down),
            Some(up),
            Some(read),
            Some(write),
            None,
        ] = std::array::from_fn(|_| fields.next())
        else {
            return Err(());
        };
        let seq = seq.parse::<u64>().map_err(|_| ())?;
        let stamp = stamp.parse::<f64>().map_err(|_| ())?;
        if !stamp.is_finite() || stamp <= 0. {
            return Err(());
        }
        let cpu = if idle == "-" {
            None
        } else {
            let idle = idle.parse::<f32>().map_err(|_| ())?;
            if !(0.0..=100.0).contains(&idle) {
                return Err(());
            }
            Some(100. - idle)
        };
        let total = total.parse::<u64>().map_err(|_| ())?;
        if total == 0 || total > (1_u64 << 55) {
            return Err(());
        }
        let memory = if used == "-" {
            None
        } else {
            let n = used.parse::<u64>().map_err(|_| ())?;
            if n > total {
                return Err(());
            }
            Some([n, total])
        };
        let dt = match self.last {
            None if seq == 0 => 0.,
            Some((prev, t)) if prev.checked_add(1) == Some(seq) => stamp - t,
            // The sender skips a tick if the last acknowledgement is late.
            // These bytes cover one interval, not the whole transmission gap.
            Some((prev, _)) if seq > prev => 0.,
            _ => return Err(()),
        };
        let valid = (1.0..=3.5).contains(&dt);
        let seconds = if valid { dt } else { 1. };
        let network = rates(down, up, seconds)?;
        let disk = rates(read, write, seconds)?;
        let sample = Reading {
            cpu,
            memory,
            disk,
            network,
        };
        if sample == Reading::default() {
            return Err(());
        }
        self.last = Some((seq, stamp));
        Ok(valid.then_some(sample))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remote_clock_offset_has_no_effect_and_zero_is_measured() {
        let mut decoder = Decoder::default();
        assert_eq!(
            decoder.parse("MR1 0 5000.75 5 256 1024 0B 0B 0B 0B"),
            Ok(None)
        );
        let row = decoder
            .parse("MR1 1 5003.25 73.5 768 1024 250B 10K 5M 0B")
            .unwrap()
            .unwrap();
        assert_eq!(row.cpu, Some(26.5));
        assert_eq!(row.memory, Some([768, 1024]));
        assert_eq!(row.disk, Some([2 << 20, 0]));
        assert_eq!(row.network, Some([100, 4096]));
    }

    #[test]
    fn skipped_frames_require_a_fresh_pair_even_when_the_clocks_jump() {
        let mut d = Decoder::default();
        let frame = |seq, ts| format!("MR1 {seq} {ts} 88 16 32 4K 8K 10K 2K");
        assert_eq!(d.parse(&frame(0, 50)), Ok(None));
        assert_eq!(d.parse(&frame(2, 53)), Ok(None));
        assert_eq!(d.parse(&frame(2, 55)), Err(()));
        assert_eq!(d.parse(&frame(1, 56)), Err(()));
        assert_eq!(
            d.parse(&frame(3, 55)).unwrap().unwrap().disk,
            Some([5120, 1024])
        );
        assert_eq!(d.parse(&frame(4, 59)), Ok(None));
    }

    #[test]
    fn backsteps_gaps_and_missing_counters_never_spike_or_look_idle() {
        let mut d = Decoder::default();
        for (seq, t) in [(0, 200), (1, 180), (2, 300)] {
            assert_eq!(
                d.parse(&format!("MR1 {seq} {t} 0 - 1024 10K 1B 12T 0B")),
                Ok(None)
            );
        }
        let row = d
            .parse("MR1 3 302 0 - 1024 - 1B 1.5G 50B")
            .unwrap()
            .unwrap();
        assert_eq!(row.memory, None);
        assert_eq!(row.network, None);
        assert_eq!(row.cpu, Some(100.));
        assert_eq!(row.disk, Some([768 << 20, 25]));
    }

    #[test]
    fn unrecognized_or_invalid_samples_do_not_advance_the_baseline() {
        let mut d = Decoder::default();
        for text in [
            "",
            "banner",
            "MR2 0 1 0 1 2 0B 0B 0B 0B",
            "MR1 1 1 0 1 2 0B 0B 0B 0B",
            "MR1 0 inf 80 1 2 0B 0B 0B 0B",
            "MR1 0 1 NaN 1 2 0B 0B 0B 0B",
            "MR1 0 1 101 1 2 0B 0B 0B 0B",
            "MR1 0 1 60 3 2 0B 0B 0B 0B",
            "MR1 0 1 60 1 2 0B 0B 0B NaNK",
            "MR1 0 1 60 1 2 0B -2K 0B 0B",
            "MR1 0 1 60 1 2 0B 0B 0B 0B extra",
            "MR1 0 1 - - 1 - - - -",
        ] {
            assert_eq!(d.parse(text), Err(()), "{text}");
        }
        assert!(d.last.is_none());
    }
}
