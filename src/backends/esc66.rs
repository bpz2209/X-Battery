//! ESC66 / HFD801KJC wired configuration-capable keyboard presence backend.
//! Battery is not exposed by the wired HFD801KJC interface; settings live in `esc66` CLI/panel.

use super::*;

pub struct Esc66;

const VID: u16 = 0x05AC;
const PID: u16 = 0x024F;

fn config_interface(i: &HidInterface) -> bool {
    i.vendor_id == VID && i.product_id == PID && i.usage_page == 0x0001 && i.usage == 0x0006
        && i.feature_len == 65 && i.product.eq_ignore_ascii_case("USB DEVICE")
}

fn target(i: &HidInterface) -> Target {
    let mut t = Target::new(BackendId::Esc66, i, 0);
    t.name = "ESC66 66键键盘".into();
    t.family = DeviceFamily::Keyboard;
    t.verified_identity = true;
    t
}

impl DeviceBackend for Esc66 {
    fn discover(&self, _api: &HidApi, interfaces: &[HidInterface]) -> Result<Vec<Target>, String> {
        Ok(interfaces.iter().filter(|i| config_interface(i)).map(target).collect())
    }

    fn read(&self, _api: &HidApi, t: &Target, _detail: bool) -> Result<Snapshot, String> {
        if t.backend != BackendId::Esc66 || !config_interface(t.hid()?) { return Err("ESC66 配置接口无效".into()); }
        Ok(Snapshot {
            target: t.clone(), battery: None, battery_at: None, battery_unavailable: true, connected: true,
            dpi: Dpi::default(), polling_rate: Default::default(), sensor_mode: Default::default(),
        })
    }
}
