//! macmon normalizes IOReport energy deltas and SMC system readings.
#[derive(Clone, Debug, Default)]
pub struct PowerSample {
    pub cpu_watts: Option<f32>,
    pub total_watts: Option<f32>,
    pub temp_source: Option<&'static str>,
    pub cpu_temp_c: Option<f32>,
    pub cpu_source: Option<&'static str>,
    pub total_source: Option<&'static str>,
    pub core_watts: Vec<(String, f32)>,
    pub ane: Option<f32>,
    pub dram: Option<f32>,
    pub display: Option<f32>,
    pub fans: Vec<u32>,
    pub battery: Option<u8>,
    pub battery_state: &'static str,
    pub cycles: Option<u32>,
    pub sensors: bool,
}

pub fn watts(value: Option<f32>) -> Option<f32> {
    value.filter(|x| x.is_finite() && *x >= 0.)
}

impl From<&macmon::Metrics> for PowerSample {
    fn from(m: &macmon::Metrics) -> Self {
        let cpu = watts(m.component_watts[0]);
        let system = watts(m.system_meter).filter(|&w| w > 0.);
        Self {
            cpu_watts: cpu,
            total_watts: system,
            cpu_temp_c: m.temp.cpu_temp_avg,
            temp_source: m.temp.cpu_source,
            cpu_source: cpu.map(|_| "macmon CPU"),
            total_source: system.map(|_| match m.system_key {
                Some("PSTR") => "SMC PSTR",
                Some("PDTR") => "SMC PDTR",
                Some("PD0R") => "SMC PD0R",
                _ => "SMC system",
            }),
            ane: watts(m.component_watts[2]),
            dram: watts(m.component_watts[3]),
            display: m.display_power,
            fans: m.fans.iter().map(|f| f.rpm).collect(),
            battery: m.battery_percent,
            battery_state: match (m.battery_charging, m.battery_plugged) {
                (Some(true), _) => "Charging",
                (_, Some(true)) => "AC power",
                (_, Some(false)) => "On battery",
                _ => "Battery",
            },
            cycles: m.battery_cycles,
            sensors: true,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_and_absent_rails_stay_distinct_and_system_meter_stays_raw() {
        let sample = macmon::Metrics {
            component_watts: [Some(9.), None, Some(0.), None],
            system_meter: Some(8.),
            sys_power: 12.,
            ..Default::default()
        };
        let power = PowerSample::from(&sample);
        assert_eq!(power.cpu_watts, Some(9.));
        assert_eq!(power.total_watts, Some(8.));
        assert_eq!(power.ane, Some(0.));
        assert_eq!(power.dram, None);
        assert_eq!(watts(Some(f32::NAN)), None);
        assert_eq!(watts(Some(-1.)), None);
    }
}
