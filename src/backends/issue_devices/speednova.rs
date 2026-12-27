//! Harpe II Ace on its 8K receiver. PID 1AD0 is shared with the Extreme.
use super::*;
use crate::device::{DpiStage, DpiWriteEffect, PollingRate, StageContext};
use std::hash::{Hash, Hasher};

const ID: BackendId = BackendId::RogSpeedNova;
const RATES: [u16; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
const CHANGED: &str = "设备配置已变化，请刷新后重试";
const UNCONFIRMED: &str = "无法确认设备已保存设置，请刷新后检查";
type Page = [u8; 64];

pub(super) fn ace(i: &HidInterface) -> bool {
    control(i, ID)
        && i.product
            .trim()
            .eq_ignore_ascii_case("ROG SPEEDNOVA 8K RECEIVER")
}

fn exchange(dev: &mut HidDevice, q: &[u8]) -> Option<Page> {
    // FF AA can precede a delayed reply. Keep listening without repeating SET.
    let n = if q.starts_with(&[3, 0x12, 4]) { 4 } else { 3 };
    dev.transact(q, 350, |r| r.len() == 64 && r.starts_with(&q[..n]))?
        .try_into()
        .ok()
}

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
struct Settings {
    active: u8,
    axes: Vec<(u16, u16)>,
    colors: Option<Vec<[u8; 3]>>,
    rate: Option<u16>,
}
fn decode(pair: &[u8]) -> Option<u16> {
    let v = u16::from_le_bytes([pair[0], pair[1]])
        .checked_add(1)?
        .checked_mul(50)?;
    (100..=42000).contains(&v).then_some(v)
}

impl Settings {
    fn read(io: &mut impl FnMut(&[u8]) -> Option<Page>) -> Option<Self> {
        let p = io(&[3, 0x12, 0])?;
        let count = match p[19] {
            0 => 4,
            2..=4 => p[19],
            _ => return None,
        };
        let active = p[12].checked_sub(1).filter(|v| *v < count)?;
        let a = io(&[3, 0x12, 4, 2])?;
        let mut axes = Vec::new();
        for pair in a[5..].as_chunks::<4>().0.iter().take(count as usize) {
            axes.push((decode(pair)?, decode(&pair[2..])?));
        }
        let colors = io(&[3, 0x12, 4, 3])
            .filter(|r| r[5..5 + count as usize * 3].iter().any(|v| *v != 0))
            .map(|page| page[5..].as_chunks::<3>().0[..count as usize].to_vec());
        let rate = io(&[3, 0x12, 4, 0])
            .filter(|r| r[5..].iter().any(|v| *v != 0))
            .and_then(|r| RATES.get((r[13] & 7) as usize).copied());
        Some(Self {
            active,
            axes,
            colors,
            rate,
        })
    }
    fn token(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut h);
        h.finish()
    }
    fn dpi(&self) -> Dpi {
        let (x, y) = self.axes[self.active as usize];
        let mut d = Dpi {
            current: Some(x),
            current_y: Some(y),
            active_stage: Some(self.active),
            configuration_token: Some(self.token()),
            stage_writable: true,
            ..Default::default()
        };
        for (index, &(x, y)) in self.axes.iter().enumerate() {
            d.stages.push(DpiStage {
                index: index as u8,
                value: x,
            });
            d.stage_y.insert(index as u8, y);
        }
        // The SET slot carries one DPI plus RGB. Never collapse different X and Y.
        if x == y && self.colors.is_some() {
            d.writable = true;
            d.write_effect = Some(DpiWriteEffect::Stored);
            d.values = (100..=42000).step_by(50).collect();
        }
        d
    }
    fn prepare(&mut self, change: Change) -> Result<Vec<u8>, String> {
        let mut packet = vec![3, 0x51, 0x31];
        match change {
            Change::Stage(s, ctx) => {
                if ctx != StageContext::Configuration(self.token())
                    || self.axes.get(s.index as usize).map(|v| v.0) != Some(s.value)
                {
                    return Err(CHANGED.into());
                }
                packet.extend([9, 0, s.index + 1]);
                self.active = s.index;
            }
            Change::Rate(hz) => {
                let code = RATES
                    .iter()
                    .position(|v| *v == hz)
                    .filter(|_| self.rate.is_some())
                    .ok_or(CHANGED)?;
                packet.extend([4, 0, code as u8]);
                self.rate = Some(hz);
            }
            Change::Dpi(value) => {
                let index = self.active as usize;
                let (x, y) = self.axes[index];
                let rgb = self.colors.as_ref().ok_or(CHANGED)?[index];
                if x != y || !(100..=42000).contains(&value) || !value.is_multiple_of(50) {
                    return Err(CHANGED.into());
                }
                packet.extend([self.active, 0]);
                packet.extend((value / 50 - 1).to_le_bytes());
                packet.extend(rgb);
                self.axes[index] = (value, value);
            }
        }
        Ok(packet)
    }
}

pub(super) fn populate(dev: &mut HidDevice, s: &mut Snapshot) {
    if let Some(settings) = Settings::read(&mut |q| exchange(dev, q)) {
        s.dpi = settings.dpi();
        if let Some(hz) = settings.rate {
            s.polling_rate = PollingRate {
                current: Some(hz),
                values: RATES.to_vec(),
                writable: true,
                ..Default::default()
            };
        }
    }
}

enum Change {
    Stage(DpiStage, StageContext),
    Rate(u16),
    Dpi(u16),
}

fn apply(change: Change, mut io: impl FnMut(&[u8]) -> Option<Page>) -> Result<(), String> {
    let b = io(&[3, 0x12, 7]).ok_or(UNAVAILABLE)?;
    battery(&b, ID, 3).ok_or(UNAVAILABLE)?;
    let mut expected = Settings::read(&mut io).ok_or(UNAVAILABLE)?;
    let before = expected.clone();
    let packet = expected.prepare(change)?;
    if before == expected {
        return Ok(());
    }
    io(&packet).ok_or(UNCONFIRMED)?;
    // Save may be rejected immediately after waking up. Require actual readback.
    let _ = io(&[3, 0x50, 3]);
    if Settings::read(&mut io).as_ref() != Some(&expected) {
        return Err(UNCONFIRMED.into());
    }
    Ok(())
}

fn write(api: &HidApi, t: &Target, change: Change) -> Result<(), String> {
    let old = t.hid()?;
    if t.backend != ID
        || t.address != 0
        || !t.verified_identity
        || !ace(old)
        || target(old, ID).key != t.key
    {
        return Err(CHANGED.into());
    }
    let lock = channel::lock(&channel::collection_group(old));
    let _guard = lock.lock().unwrap_or_else(|p| p.into_inner());
    let scan = enumeration::scan(api)?;
    let current = candidates(&scan.interfaces, ID)
        .into_iter()
        .find(|i| {
            i.path.eq_ignore_ascii_case(&old.path)
                && i.serial == old.serial
                && i.product == old.product
                && ace(i)
                && input_report(api, i, ID) == Some(3)
                && target(i, ID).key == t.key
        })
        .ok_or(CHANGED)?;
    let mut dev = HidDevice::open(current)?;
    apply(change, |q| exchange(&mut dev, q))
}

impl DeviceBackend for RogSpeedNova {
    fn discover(&self, api: &HidApi, interfaces: &[HidInterface]) -> Result<Vec<Target>, String> {
        Ok(discover(api, interfaces, ID))
    }
    fn read(&self, api: &HidApi, target: &Target, detail: bool) -> Result<Snapshot, String> {
        read(api, target, ID, detail)
    }
    fn set_dpi_stage(
        &self,
        api: &HidApi,
        t: &Target,
        stage: DpiStage,
        context: StageContext,
    ) -> Result<(), String> {
        write(api, t, Change::Stage(stage, context))
    }
    fn set_dpi(&self, api: &HidApi, t: &Target, dpi: u16) -> Result<(), String> {
        write(api, t, Change::Dpi(dpi))
    }
    fn set_polling_rate(&self, api: &HidApi, t: &Target, hz: u16) -> Result<(), String> {
        write(api, t, Change::Rate(hz))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reply(q: &[u8], active: u8) -> Option<Page> {
        let mut r = [0; 64];
        r[..q.len()].copy_from_slice(q);
        match q {
            [3, 0x12, 7] => r[5] = 64,
            [3, 0x12, 0] => {
                r[12] = active;
                r[19] = 4;
            }
            [3, 0x12, 4, 2] => {
                for (k, v) in [7, 15, 23, 63].into_iter().enumerate() {
                    r[5 + k * 4] = v;
                    r[7 + k * 4] = v;
                }
            }
            [3, 0x12, 4, 3] => r[11..14].copy_from_slice(&[1, 2, 3]),
            [3, 0x12, 4, 0] => r[13] = 0x63,
            [3, 0x50, 3] => return None,
            _ => {}
        }
        Some(r)
    }
    #[test]
    fn shared_pid_alone_cannot_grant_writes() {
        let mut i = HidInterface {
            path: r"hid#vid_0b05&pid_1ad0&mi_02&col03#receiver".into(),
            vendor_id: 0x0b05,
            product_id: 0x1ad0,
            usage_page: 0xff01,
            usage: 1,
            input_len: 64,
            output_len: 64,
            feature_len: 0,
            serial: String::new(),
            product: "ROG SPEEDNOVA 8K RECEIVER".into(),
        };
        assert!(ace(&i));
        i.product = "ROG Harpe II Extreme Receiver".into();
        assert!(!ace(&i));
        assert!(control(&i, ID));
    }

    #[test]
    fn stage_switch_uses_live_context_and_checks_readback_even_if_save_times_out() {
        let config = Settings::read(&mut |q| reply(q, 3)).unwrap();
        assert_eq!(config.rate, Some(1000));
        let d = config.dpi();
        assert_eq!(d.current, Some(1200));
        let switch = || Change::Stage(d.stages[1], d.stage_context().unwrap());
        let mut writes = vec![];
        let mut stage = 3;
        apply(switch(), |q| {
            if q[1] != 0x12 {
                writes.push(q.to_vec());
            }
            if q[1] == 0x51 {
                stage = q[5];
            }
            reply(q, stage)
        })
        .unwrap();
        assert_eq!(writes, vec![vec![3, 0x51, 0x31, 9, 0, 2], vec![3, 0x50, 3]]);
        assert!(apply(switch(), |q| reply(q, 3)).is_err());
        assert!(apply(switch(), |q| {
            assert_eq!(q[1], 0x12);
            reply(q, 2)
        })
        .is_err());
    }
    #[test]
    fn changes_preserve_rgb_and_reject_partial_or_invalid_profiles() {
        let mut s = Settings::read(&mut |q| reply(q, 3)).unwrap();
        assert_eq!(
            s.prepare(Change::Dpi(1600)).unwrap(),
            [3, 0x51, 0x31, 2, 0, 31, 0, 1, 2, 3]
        );
        assert_eq!(
            s.prepare(Change::Rate(8000)).unwrap(),
            [3, 0x51, 0x31, 4, 0, 6]
        );
        assert!(s.prepare(Change::Rate(3000)).is_err());
        assert!(s.prepare(Change::Dpi(1625)).is_err());
        s.axes[2].1 = 800;
        assert!(!s.dpi().writable);
        assert!(s.prepare(Change::Dpi(800)).is_err());
        s.colors = None;
        assert!(s.prepare(Change::Dpi(800)).is_err());
        for n in [0, 5] {
            assert!(Settings::read(&mut |q| reply(q, n)).is_none());
        }
        assert!(decode(&[255, 255]).is_none());
        assert!(apply(Change::Rate(500), |q| {
            assert_eq!(q, [3, 0x12, 7]);
            None
        })
        .is_err());
    }
}
