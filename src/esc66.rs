//! ESC66 / HFD801KJC 66-key keyboard control plane.
//!
//! Reverse engineered from the ESC66 Driver V1.0 installer and verified against
//! the wired `USB DEVICE` (`hfd.cn`, 05AC:024F, MI_00, 65-byte feature report).
//! The protocol sends 64-byte feature payloads (report ID 0 is added by HID).
//!
//! Lighting uses the vendor's short effect frame captured from the wired tool.
//! Per-key RGB and keymap tables use the HFD801KJC `04 18 ... 04 02 04 f0`
//! transaction documented by the open-source GMK67/F108 work and corroborated
//! here by the ESC66 vendor reads (`04 f5` LED table).

use crate::esc66_layout::{key_by_id, key_by_index, KeyPos, KEYS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::thread;
use std::time::Duration;
use winapi::shared::hidclass::{IOCTL_HID_GET_FEATURE, IOCTL_HID_SET_FEATURE};
use crate::win32::{FILE_SHARE_READ, FILE_SHARE_WRITE, GENERIC_WRITE, INVALID_HANDLE_VALUE, OPEN_EXISTING};

const VID: u16 = 0x05AC;
const PID: u16 = 0x024F;
const REPORT_LEN: usize = 65;
const TABLE_LEN: usize = 576;

pub const MODE_NAMES: [&str; 20] = [
    "关闭背光", "静态恒亮", "单点亮", "单熄灭", "繁星点点", "漫天飞雪", "百花争艳", "动态呼吸", "光谱循环", "彩泉涌动",
    "多彩纵横", "随波逐流", "峰回路转", "一触即发", "一石二鸟", "涟漪扩散", "川流不息", "重峦叠嶂", "斜风细雨", "来回穿梭",
];
const MODE_ALIASES: [&str; 20] = [
    "off", "static", "single_on", "single_off", "starry", "falling_snow", "bloom", "breathing", "spectrum", "spring",
    "multi_axis", "wave", "rotating", "trigger", "two_birds", "ripple", "flowing", "cascade", "drizzle", "shuttle",
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Lighting {
    /// 0 = backlight off, 1..=19 = the vendor lighting effects in UI order.
    pub mode: u8,
    /// UI slider 0..=15; wire value is value + 1.
    pub brightness: u8,
    /// UI slider 0..=10; wire value is value + 1.
    pub speed: u8,
    pub direction: u8,
    pub color: [u8; 3],
    /// Vendor "随机颜色" switch. Effect support depends on the selected mode.
    pub colorful: bool,
}
impl Default for Lighting {
    fn default() -> Self {
        Self { mode: 1, brightness: 15, speed: 10, direction: 0, color: [255, 0, 0], colorful: false }
    }
}
impl Lighting {
    fn validate(&self) -> Result<(), String> {
        if self.mode > 19 { return Err("mode 超出范围：0 关闭，1..19 灯效".into()); }
        if self.brightness > 15 { return Err("brightness 超出范围：0..15".into()); }
        if self.speed > 10 { return Err("speed 超出范围：0..10".into()); }
        if self.direction > 1 { return Err("direction 只能是 0 或 1".into()); }
        Ok(())
    }
    /// The exact 64-byte payload shape captured from the vendor's wired tool.
    pub fn wire_packet(&self) -> Result<[u8; 64], String> {
        self.validate()?;
        let mut p = [0u8; 64];
        p[0] = self.mode;
        if self.mode != 0 {
            p[1..4].copy_from_slice(&self.color);
            p[8] = u8::from(self.colorful);
            p[9] = self.brightness.saturating_add(1);
            p[10] = self.speed.saturating_add(1);
            p[11] = self.direction;
        } else {
            // Vendor turns the LEDs off and leaves a neutral 1/1 brightness/speed floor.
            p[9] = 1;
            p[10] = 1;
        }
        p[14] = 0xAA;
        p[15] = 0x55;
        Ok(p)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Esc66Profile {
    #[serde(default)]
    pub lighting: Lighting,
    /// key_index -> [action, p1, p2, p3], base layer (command 04 11).
    #[serde(default)]
    pub remap_top: BTreeMap<u8, [u8; 4]>,
    /// key_index -> [action, p1, p2, p3], Fn layer (command 04 27).
    #[serde(default)]
    pub remap_fn: BTreeMap<u8, [u8; 4]>,
    /// light_index -> RGB; populated by `colors` so presets can be re-applied.
    #[serde(default)]
    pub colors: BTreeMap<u8, [u8; 3]>,
}
impl Default for Esc66Profile {
    fn default() -> Self {
        Self { lighting: Lighting::default(), remap_top: BTreeMap::new(), remap_fn: BTreeMap::new(), colors: BTreeMap::new() }
    }
}

struct Esc66Device {
    handle: *mut c_void,
}
impl Drop for Esc66Device {
    fn drop(&mut self) {
        if !self.handle.is_null() { unsafe { crate::win32::CloseHandle(self.handle); } }
    }
}

impl Esc66Device {
    fn open() -> Result<Self, String> {
        let api = crate::win32::HidApi::load()?;
        let enumerated = crate::hid::enumerate_all_report(&api)?;
        let chosen = enumerated.interfaces.into_iter().find(|i| {
            i.vendor_id == VID && i.product_id == PID && i.usage_page == 0x0001 && i.usage == 0x0006
                && i.feature_len == REPORT_LEN as u16 && i.product.eq_ignore_ascii_case("USB DEVICE")
        });
        let Some(iface) = chosen else {
            return Err("未找到 ESC66 有线配置接口（05AC:024F, USB DEVICE, MI_00, feature 65）。请用 USB 数据线直连并退出/关闭占用它的厂商驱动。".into());
        };
        let wide = crate::win32::to_wide(&iface.path);
        let handle = unsafe {
            crate::win32::CreateFileW(
                wide.as_ptr(), GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE,
                null_mut(), OPEN_EXISTING, 0, null_mut(),
            )
        };
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return Err(format!("无法打开 ESC66 配置接口（Win32 错误 {}）。请确认键盘已解锁，且没有被其他程序独占。", crate::win32::last_error()));
        }
        Ok(Self { handle })
    }

    fn set_payload(&self, payload: &[u8; 64]) -> Result<(), String> {
        let mut buf = [0u8; REPORT_LEN];
        buf[1..].copy_from_slice(payload);
        let mut returned = 0u32;
        let ok = unsafe {
            crate::win32::DeviceIoControl(
                self.handle, IOCTL_HID_SET_FEATURE, buf.as_mut_ptr().cast(), buf.len() as u32,
                null_mut(), 0, &mut returned, null_mut(),
            )
        };
        if ok == 0 { return Err(format!("SET_FEATURE 失败（Win32 错误 {}）", crate::win32::last_error())); }
        Ok(())
    }

    fn get_payload(&self) -> Result<[u8; 64], String> {
        let mut buf = [0u8; REPORT_LEN];
        let mut returned = 0u32;
        let ok = unsafe {
            crate::win32::DeviceIoControl(
                self.handle, IOCTL_HID_GET_FEATURE, buf.as_mut_ptr().cast(), buf.len() as u32,
                buf.as_mut_ptr().cast(), buf.len() as u32, &mut returned, null_mut(),
            )
        };
        if ok == 0 || returned == 0 { return Err(format!("GET_FEATURE 失败（Win32 错误 {}）", crate::win32::last_error())); }
        let mut payload = [0u8; 64];
        payload.copy_from_slice(&buf[1..]);
        Ok(payload)
    }

    /// Send one command, drain its ACK, and leave a small guard interval like the vendor tool.
    fn write(&mut self, payload: &[u8; 64]) -> Result<(), String> {
        self.set_payload(payload)?;
        thread::sleep(Duration::from_millis(12));
        let _ = self.get_payload();
        thread::sleep(Duration::from_millis(4));
        Ok(())
    }

    /// Return the firmware to an idle transaction state. Some table writes leave the
    /// reply cursor parked until `04 02`, `04 f0`, `04 18` are acknowledged again.
    fn normalize(&mut self) -> Result<(), String> {
        for (code, tag) in [(0x02u8, 0u8), (0xF0, 0), (0x18, 0)] {
            let mut p = blank(); p[0] = 0x04; p[1] = code; p[8] = tag;
            self.set_payload(&p)?;
            thread::sleep(Duration::from_millis(14));
            let _ = self.get_payload();
            thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    /// Send a request and wait for a response that differs from the request echo.
    fn query(&mut self, payload: &[u8; 64]) -> Result<[u8; 64], String> {
        self.set_payload(payload)?;
        for _ in 0..50 {
            thread::sleep(Duration::from_millis(4));
            match self.get_payload() {
                Ok(reply) => {
                    if reply != *payload && reply.iter().any(|b| *b != 0) { return Ok(reply); }
                }
                Err(_) => continue,
            }
        }
        Err(format!("设备未返回有效回复（请求 {}…）", hex(&payload[..6])))
    }

    fn write_lighting(&mut self, lighting: &Lighting) -> Result<[u8; 64], String> {
        let packet = lighting.wire_packet()?;
        self.normalize()?;
        // The vendor uses the same 65-byte feature write for this short effect frame.
        self.set_payload(&packet)?;
        thread::sleep(Duration::from_millis(16));
        let ack = self.get_payload()?;
        thread::sleep(Duration::from_millis(5));
        Ok(ack)
    }

    /// Read the vendor's 144-entry RGB table. `04 f5` returns block 0; each following
    /// bare GET_FEATURE advances by 64 bytes, so nine reads produce 576 bytes.
    fn read_led_table(&mut self) -> Result<Vec<u8>, String> {
        let mut req = [0u8; 64]; req[0] = 0x04; req[1] = 0xF5; req[9] = 0x09;
        // Do not poll with repeated GET_FEATURE before taking block 0: the firmware
        // advances its 64-byte read cursor on every GET_FEATURE. The vendor tool
        // sleeps about 20 ms after SET_FEATURE and then performs exactly nine gets.
        self.set_payload(&req)?;
        let mut first = [0u8; 64];
        let mut valid = false;
        for _ in 0..10 {
            thread::sleep(Duration::from_millis(8));
            match self.get_payload() {
                Ok(reply) => {
                    first = reply;
                    if !(first[0] == 0x04 && first[1] == 0xF5) && first.iter().any(|b| *b != 0) { valid = true; break; }
                }
                Err(_) => continue,
            }
        }
        if !valid { return Err("设备未返回 f5 灯色块（可能处于非配置连接模式）".into()); }
        let mut table = Vec::with_capacity(TABLE_LEN);
        table.extend_from_slice(&first);
        for block in 1..9usize {
            let mut got = None;
            for _ in 0..12 {
                thread::sleep(Duration::from_millis(6));
                if let Ok(reply) = self.get_payload() {
                    if reply[0] == (block as u8 * 0x10) { got = Some(reply); break; }
                }
            }
            let reply = got.ok_or_else(|| format!("读取灯色表第 {block} 块超时"))?;
            table.extend_from_slice(&reply);
        }
        Ok(table)
    }

    fn read_colors(&mut self) -> Result<(Vec<u8>, BTreeMap<u8, [u8; 3]>), String> {
        let table = self.read_led_table()?;
        let mut colors = BTreeMap::new();
        for key in KEYS {
            let off = key.light as usize * 4;
            let e = &table[off..off + 4];
            if e[0] == key.light && e[1..] != [0x97, 0x97, 0x97] {
                colors.insert(key.light, [e[1], e[2], e[3]]);
            }
        }
        Ok((table, colors))
    }
}

fn blank() -> [u8; 64] { [0u8; 64] }
fn command(code: u8, count: u8) -> [u8; 64] {
    let mut p = blank(); p[0] = 0x04; p[1] = code; p[8] = count; p
}
fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ") }

fn write_colors_table(dev: &mut Esc66Device, current_table: &[u8], changed: &BTreeMap<u8, [u8; 3]>) -> Result<(), String> {
    let mut table = vec![0u8; TABLE_LEN];
    for k in 0..144usize {
        let off = k * 4;
        let src_ok = current_table.len() >= off + 4 && current_table[off] == k as u8;
        table[off] = k as u8;
        if let Some(rgb) = changed.get(&(k as u8)) {
            table[off + 1..off + 4].copy_from_slice(rgb);
        } else if src_ok {
            table[off + 1..off + 4].copy_from_slice(&current_table[off + 1..off + 4]);
        }
    }
    table[574] = 0xAA; table[575] = 0x55;
    dev.normalize()?;
    // The open-source HFD tools begin table uploads with one zero feature report.
    dev.write(&blank())?;
    dev.write(&command(0x18, 0))?;
    dev.write(&command(0x23, 0x09))?;
    for i in 0..9 {
        let mut chunk = [0u8; 64];
        chunk.copy_from_slice(&table[i * 64..i * 64 + 64]);
        if i == 8 { chunk[62] = 0xAA; chunk[63] = 0x55; }
        dev.write(&chunk)?;
    }
    dev.write(&command(0x02, 0))?;
    dev.write(&command(0xF0, 0))?;
    dev.normalize()?;
    // Flash/EEPROM commit is asynchronous on this controller; let it settle before
    // the next process opens the interface for a read or light change.
    thread::sleep(Duration::from_millis(650));
    Ok(())
}

fn write_remap_table(dev: &mut Esc66Device, layer: &str, entries: &BTreeMap<u8, [u8; 4]>) -> Result<(), String> {
    let code = match layer { "top" => 0x11u8, "fn" => 0x27u8, _ => return Err("layer 只能是 top 或 fn".into()) };
    let mut table = vec![0u8; TABLE_LEN];
    for (index, action) in entries {
        if key_by_index(*index).is_none() { return Err(format!("无效 key_index {index}")); }
        let off = *index as usize * 4;
        if off + 4 > 574 { return Err(format!("key_index {index} 超出可写槽位")); }
        if action[0] == 0 { continue; }
        table[off..off + 4].copy_from_slice(action);
    }
    table[574] = 0xAA; table[575] = 0x55;
    dev.normalize()?;
    dev.write(&blank())?;
    dev.write(&command(0x18, 0))?;
    dev.write(&command(code, 0x09))?;
    for i in 0..9 {
        let mut chunk = [0u8; 64];
        chunk.copy_from_slice(&table[i * 64..i * 64 + 64]);
        if i == 8 { chunk[62] = 0xAA; chunk[63] = 0x55; }
        dev.write(&chunk)?;
    }
    dev.write(&command(0x02, 0))?;
    dev.write(&command(0xF0, 0))?;
    dev.normalize()?;
    // Flash/EEPROM commit is asynchronous on this controller; let it settle before
    // the next process opens the interface for a read or light change.
    thread::sleep(Duration::from_millis(650));
    Ok(())
}

fn local_profile_path() -> std::path::PathBuf {
    // Explicit override is useful for portable installs and isolated compatibility tests.
    if let Some(path) = std::env::var_os("ESC66_PROFILE_PATH") { return std::path::PathBuf::from(path); }
    crate::paths::cache_dir().join("esc66-profile.json")
}
fn load_local_profile() -> Esc66Profile {
    std::fs::read(local_profile_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn save_local_profile(profile: &Esc66Profile) -> Result<(), String> {
    let path = local_profile_path();
    if let Some(parent) = path.parent() { crate::paths::ensure_dir(parent)?; }
    let bytes = serde_json::to_vec_pretty(profile).map_err(|e| e.to_string())?;
    // Small local preset file. A direct write is deliberate here: atomic temp files
    // in some protected LOCALAPPDATA folders are rejected by endpoint policy.
    std::fs::write(&path, &bytes).map_err(|e| format!("写入 {} 失败：{e}", path.display()))
}

fn parse_color(s: &str) -> Result<[u8; 3], String> {
    let s = s.trim().trim_start_matches('#').to_ascii_lowercase();
    let named: [(&str, [u8; 3]); 11] = [
        ("red", [255, 0, 0]), ("green", [0, 255, 0]), ("blue", [0, 0, 255]), ("white", [255, 255, 255]),
        ("black", [0, 0, 0]), ("off", [0, 0, 0]), ("yellow", [255, 255, 0]), ("cyan", [0, 255, 255]),
        ("magenta", [255, 0, 255]), ("orange", [255, 128, 0]), ("purple", [128, 0, 255]),
    ];
    if let Some((_, c)) = named.iter().find(|(n, _)| *n == s) { return Ok(*c); }
    if s.len() != 6 { return Err(format!("颜色 {s} 必须是 RRGGBB 或颜色名")); }
    let v = u32::from_str_radix(&s, 16).map_err(|_| format!("无效颜色 {s}"))?;
    Ok([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}
fn color_hex(c: &[u8; 3]) -> String { format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]) }
fn parse_mode(s: &str) -> Result<u8, String> {
    let low = s.to_ascii_lowercase();
    if let Ok(n) = low.parse::<u8>() { if n <= 19 { return Ok(n); } return Err("mode 取值范围 0..19".into()); }
    MODE_ALIASES.iter().position(|n| *n == low).map(|i| i as u8).ok_or_else(|| format!("未知灯效 {s}；可选 {}", MODE_ALIASES.join(", ")))
}
fn mode_label(mode: u8) -> String {
    if let Some(n) = MODE_ALIASES.get(mode as usize) { format!("{mode} / {n} / {}", MODE_NAMES[mode as usize]) } else { format!("{mode}") }
}

fn usage_from_name(raw: &str) -> Option<u8> {
    let n = raw.to_ascii_lowercase().replace('-', "_");
    if n.len() == 1 {
        let c = n.as_bytes()[0];
        if c.is_ascii_lowercase() { return Some(0x04 + (c - b'a')); }
        if (b'1'..=b'9').contains(&c) { return Some(0x1E + (c - b'1')); }
        if c == b'0' { return Some(0x27); }
    }
    let table: [(&str, u8); 78] = [
        ("enter", 0x28), ("return", 0x28), ("esc", 0x29), ("escape", 0x29), ("backspace", 0x2A), ("bksp", 0x2A), ("tab", 0x2B), ("space", 0x2C),
        ("minus", 0x2D), ("-", 0x2D), ("equal", 0x2E), ("=", 0x2E), ("left_bracket", 0x2F), ("[", 0x2F), ("right_bracket", 0x30), ("]", 0x30),
        ("backslash", 0x31), ("\\", 0x31), ("semicolon", 0x33), (";", 0x33), ("quote", 0x34), ("'", 0x34), ("grave", 0x35), ("`", 0x35), ("tilde", 0x35),
        ("comma", 0x36), (",", 0x36), ("period", 0x37), (".", 0x37), ("slash", 0x38), ("/", 0x38), ("caps", 0x39), ("caps_lock", 0x39),
        ("f1", 0x3A), ("f2", 0x3B), ("f3", 0x3C), ("f4", 0x3D), ("f5", 0x3E), ("f6", 0x3F), ("f7", 0x40), ("f8", 0x41), ("f9", 0x42), ("f10", 0x43), ("f11", 0x44), ("f12", 0x45),
        ("printscreen", 0x46), ("print", 0x46), ("scroll_lock", 0x47), ("pause", 0x48), ("insert", 0x49), ("ins", 0x49), ("home", 0x4A), ("page_up", 0x4B), ("pgup", 0x4B),
        ("del", 0x4C), ("delete", 0x4C), ("end", 0x4D), ("page_down", 0x4E), ("pgdn", 0x4E), ("right", 0x4F), ("left", 0x50), ("down", 0x51), ("up", 0x52),
        ("num_lock", 0x53), ("numpad_/", 0x54), ("numpad_*", 0x55), ("numpad_-", 0x56), ("numpad_+", 0x57), ("numpad_enter", 0x58),
        ("numpad_1", 0x59), ("numpad_2", 0x5A), ("numpad_3", 0x5B), ("numpad_4", 0x5C), ("numpad_5", 0x5D), ("numpad_6", 0x5E), ("numpad_7", 0x5F), ("numpad_8", 0x60), ("numpad_9", 0x61),
    ];
    table.iter().find(|(name, _)| *name == n).map(|(_, usage)| *usage)
}
fn modifier_bit(raw: &str) -> Option<u8> {
    let n = raw.to_ascii_lowercase().replace('-', "_");
    match n.as_str() {
        "ctrl" | "control" | "lctrl" | "left_ctrl" => Some(0x01), "shift" | "lshift" | "left_shift" => Some(0x02),
        "alt" | "lalt" | "left_alt" => Some(0x04), "win" | "lwin" | "left_win" | "gui" => Some(0x08),
        "rctrl" | "right_ctrl" => Some(0x10), "rshift" | "right_shift" => Some(0x20), "ralt" | "right_alt" => Some(0x40), "rwin" | "right_win" => Some(0x80),
        _ => None,
    }
}
fn media_code(raw: &str) -> Option<u8> {
    match raw.to_ascii_lowercase().as_str() {
        "play_pause" | "play" | "media_play" => Some(0xCD), "stop" | "media_stop" => Some(0xB7), "prev" | "previous" | "media_prev" => Some(0xB6),
        "next" | "media_next" => Some(0xB5), "vol_up" | "volume_up" => Some(0xE9), "vol_down" | "volume_down" => Some(0xEA), "mute" | "volume_mute" => Some(0xE2), _ => None,
    }
}
fn parse_action(target: &str, mods_raw: &str) -> Result<[u8; 4], String> {
    let t = target.trim();
    if t.eq_ignore_ascii_case("default") || t.eq_ignore_ascii_case("none") || t.eq_ignore_ascii_case("disable") { return Ok([0, 0, 0, 0]); }
    if let Some(rest) = t.strip_prefix("raw:") {
        let b = rest.split(|c| c == ':' || c == ' ' || c == '-').filter(|s| !s.is_empty()).map(|s| u8::from_str_radix(s, 16)).collect::<Result<Vec<_>, _>>().map_err(|_| "raw action 必须是 4 个十六进制字节".to_string())?;
        if b.len() != 4 || b[0] == 1 { return Err("raw action 需为 4 字节；类型 0x01 为保留特殊功能，请勿手写".into()); }
        return Ok([b[0], b[1], b[2], b[3]]);
    }
    let mut mods = 0u8;
    for m in mods_raw.split(|c| c == ',' || c == '+').filter(|s| !s.trim().is_empty()) {
        mods |= modifier_bit(m.trim()).ok_or_else(|| format!("未知修饰键 {m}"))?;
    }
    if mods == 0 && modifier_bit(t).is_some() { return Ok([0x02, modifier_bit(t).unwrap(), 0, 0]); }
    if let Some(code) = media_code(t) {
        if mods != 0 { return Err("多媒体键不能再叠加修饰键".into()); }
        return Ok([0x03, code, 0, 0]);
    }
    let usage = usage_from_name(t).ok_or_else(|| format!("未知目标键 {t}。可用 keys 查看物理键；目标支持 A-Z, 0-9, F1-F12, 常见符号/控制键, 媒体键"))?;
    Ok([0x02, mods, usage, 0])
}

fn option(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}
fn has(args: &[String], name: &str) -> bool { args.iter().any(|a| a == name) }
fn positional(args: &[String]) -> Vec<&str> {
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip { skip = false; continue; }
        if a.starts_with("--") {
            if !matches!(a.as_str(), "--json" | "--all" | "--yes") { skip = true; }
            continue;
        }
        out.push(a.as_str());
    }
    out
}

pub fn run_cli(args: &[String]) -> Result<(), String> {
    let pos = positional(args);
    let Some(cmd) = pos.first().copied() else { println!("{}", usage()); return Ok(()); };
    match cmd {
        "help" | "--help" | "-h" => { println!("{}", usage()); Ok(()) }
        "keys" => cmd_keys(has(args, "--json")),
        "status" | "info" => cmd_status(has(args, "--json")),
        "lighting" | "light" => cmd_lighting(args),
        "colors" | "rgb" => cmd_colors(args),
        "remap" => cmd_remap(args),
        "remap-reset" => cmd_remap_reset(args),
        "profile" => cmd_profile(&pos, args),
        "raw" => cmd_raw(args),
        "macros" => Err("宏表协议属于 HFD801KJC 的可选能力，但尚未在 ESC66 实机上验证；本版未开放写入，以免留下不可恢复的宏表。".into()),
        _ => Err(format!("未知 esc66 子命令 {cmd}\n{}", usage())),
    }
}

fn usage() -> String {
    r#"ESC66 键盘控制（HFD801KJC / 05AC:024F 有线 65 字节 Feature）
  x-battery.exe esc66 status [--json]
  x-battery.exe esc66 keys [--json]
  x-battery.exe esc66 lighting [--json]
       [--mode off|static|single_on|...|shuttle|0..19] [--brightness 0..15]
       [--speed 0..10] [--direction 0|1] [--color RRGGBB|red|blue|...]
       [--colorful on|off]
  x-battery.exe esc66 colors [--json] [--all RRGGBB] [--set id=RRGGBB ...]
  x-battery.exe esc66 remap --layer top|fn --key <id> (--to <key|media|modifier> [--mods ctrl,shift] | --raw RRGGBBAA)
  x-battery.exe esc66 remap-reset --layer top|fn|all
  x-battery.exe esc66 profile save <file> | load <file> | apply <file> | path
  x-battery.exe esc66 raw <HEX payload, up to 64 bytes>
  x-battery.exe esc66-panel   打开中文图形控制台（WinForms）
  说明：top/Fn 表每次整表写入；本地配置保存在 %LOCALAPPDATA%\\rog-mouse-ctl\\esc66-profile.json。"#.into()
}

fn cmd_keys(json: bool) -> Result<(), String> {
    if json {
        #[derive(Serialize)] struct Row<'a> { index: u8, light: u8, usage: u8, id: &'a str, label: &'a str }
        let rows: Vec<_> = KEYS.iter().map(|k| Row { index: k.index, light: k.light, usage: k.usage, id: k.id, label: k.label }).collect();
        println!("{}", serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())?);
    } else {
        println!("INDEX LIGHT USAGE ID              LABEL");
        for k in KEYS { println!("{:>5} {:>5}   0x{:02X}  {:<15} {}", k.index, k.light, k.usage, k.id, k.label); }
    }
    Ok(())
}

fn cmd_status(json: bool) -> Result<(), String> {
    let mut dev = Esc66Device::open()?;
    let profile = load_local_profile();
    let ack = dev.query(&{ let mut p = blank(); p[0] = 0x04; p[1] = 0x18; p })?;
    let colors_result = dev.read_colors();
    if json {
        let (colors_len, colors) = match &colors_result { Ok((_, c)) => (true, c.clone()), Err(_) => (false, BTreeMap::new()) };
        let v = serde_json::json!({
            "device": {"model":"ESC66 66-key","mcu":"HFD801KJC","vid":"05AC","pid":"024F","interface":"MI_00","feature_bytes":65,"product":"USB DEVICE"},
            "handshake_ack": ack[3] == 1,
            "led_table_readable": colors_len,
            "colors": colors.iter().map(|(k,v)| (k.to_string(), color_hex(v))).collect::<BTreeMap<_,_>>(),
            "profile": profile,
        });
        println!("{}", serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?);
    } else {
        println!("设备       ESC66 66 键三模键盘（HFD801KJC 兼容固件）");
        println!("USB        {:04X}:{:04X}  MI_00  Feature 65 bytes  Product=\"USB DEVICE\"", VID, PID);
        println!("握手       {}", if ack.get(3) == Some(&1) { "OK" } else { "已发送（设备未返回标准 ACK）" });
        match &colors_result {
            Ok((_, colors)) => println!("灯色表     可读，匹配物理键 {} / {} 个 light_index", colors.len(), KEYS.len()),
            Err(e) => println!("灯色表     暂不可读：{e}"),
        }
        println!("当前灯效   {}", mode_label(profile.lighting.mode));
        println!("亮度/速度  {}/{}  方向 {}  颜色 #{}  随机颜色 {}", profile.lighting.brightness, profile.lighting.speed, profile.lighting.direction, color_hex(&profile.lighting.color), if profile.lighting.colorful { "开" } else { "关" });
        println!("本地上层改键 {} 项，Fn 改键 {} 项", profile.remap_top.len(), profile.remap_fn.len());
        println!("本地档案   {}", local_profile_path().display());
        println!("提示       设备当前灯效/键位表是只写寄存器，工具以本地档案 + 可读灯色表管理；切换电脑后请重新 Apply。");
    }
    Ok(())
}

fn cmd_lighting(args: &[String]) -> Result<(), String> {
    let mut profile = load_local_profile();
    let old = profile.lighting.clone();
    if let Some(v) = option(args, "--mode") { profile.lighting.mode = parse_mode(&v)?; }
    if let Some(v) = option(args, "--brightness") { profile.lighting.brightness = v.parse().map_err(|_| "brightness 需为 0..15 整数")?; }
    if let Some(v) = option(args, "--speed") { profile.lighting.speed = v.parse().map_err(|_| "speed 需为 0..10 整数")?; }
    if let Some(v) = option(args, "--direction") { profile.lighting.direction = v.parse().map_err(|_| "direction 需为 0 或 1")?; }
    if let Some(v) = option(args, "--color") { profile.lighting.color = parse_color(&v)?; }
    if let Some(v) = option(args, "--colorful") {
        profile.lighting.colorful = match v.to_ascii_lowercase().as_str() { "on" | "1" | "true" | "yes" => true, "off" | "0" | "false" | "no" => false, _ => return Err("--colorful 取 on/off 或 1/0".into()) };
    }
    let packet = profile.lighting.wire_packet()?;
    let changed = profile.lighting != old;
    if changed || has(args, "--apply") || !has(args, "--dry-run") {
        let mut dev = Esc66Device::open()?;
        let ack = dev.write_lighting(&profile.lighting)?;
        save_local_profile(&profile)?;
        if has(args, "--json") {
            println!("{}", serde_json::json!({"wire_payload": hex(&packet[..16]), "reply_prefix": hex(&ack[..16]), "lighting": profile.lighting}));
        } else {
            println!("已发送灯效：{}", mode_label(profile.lighting.mode));
            println!("颜色 #{}  随机颜色 {}  亮度 {}  速度 {}  方向 {}", color_hex(&profile.lighting.color), if profile.lighting.colorful {"开"} else {"关"}, profile.lighting.brightness, profile.lighting.speed, profile.lighting.direction);
            println!("64 字节 payload: {}", hex(&packet[..16]));
        }
    } else {
        println!("dry-run payload: {}", hex(&packet[..16]));
    }
    Ok(())
}

fn cmd_colors(args: &[String]) -> Result<(), String> {
    let mut dev = Esc66Device::open()?;
    let (current_table, current_colors) = dev.read_colors()?;
    if has(args, "--json") && !has(args, "--all") && !has(args, "--set") {
        let out: BTreeMap<String, String> = current_colors.iter().map(|(k, v)| (k.to_string(), format!("#{}", color_hex(v)))).collect();
        println!("{}", serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?);
        return Ok(());
    }
    let mut changed = BTreeMap::new();
    if let Some(value) = option(args, "--all").or_else(|| option(args, "--background")) {
        let rgb = parse_color(&value)?;
        for key in KEYS { changed.insert(key.light, rgb); }
    }
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--set" {
            let Some(spec) = args.get(i + 1) else { return Err("--set 需要 id=RRGGBB".into()); };
            let (id, rgb) = spec.split_once('=').ok_or("--set 格式为 id=RRGGBB")?;
            let key = resolve_key(id)?;
            changed.insert(key.light, parse_color(rgb)?);
            i += 2;
        } else { i += 1; }
    }
    if changed.is_empty() {
        println!("当前可读灯色（仅显示非填充值，完整表 {} 项）：", current_colors.len());
        for key in KEYS {
            if let Some(c) = current_colors.get(&key.light) { println!("  {:<14} #{:<6}  light_index={}", key.id, color_hex(c), key.light); }
        }
        return Ok(());
    }
    write_colors_table(&mut dev, &current_table, &changed)?;
    let mut profile = load_local_profile();
    for (k, v) in &changed { profile.colors.insert(*k, *v); }
    save_local_profile(&profile)?;
    println!("已写入逐键 RGB 表：{} 个键受影响（其余槽位保留读取到的当前值）。", changed.len());
    println!("若当前不是自定义灯光页，请在键盘上切到对应自定义灯效查看颜色；灯色表可由 `esc66 colors` 读回。");
    Ok(())
}

fn resolve_key(raw: &str) -> Result<KeyPos, String> {
    if let Ok(index) = raw.parse::<u8>() { return key_by_index(index).ok_or_else(|| format!("没有 key_index {index}（仅 66 个物理键）")); }
    key_by_id(raw).ok_or_else(|| format!("未知物理键 {raw}；用 esc66 keys 查看 id"))
}

fn cmd_remap(args: &[String]) -> Result<(), String> {
    let layer = option(args, "--layer").unwrap_or_else(|| "top".into());
    if layer != "top" && layer != "fn" { return Err("--layer 只能是 top 或 fn".into()); }
    let key_arg = option(args, "--key").ok_or("缺少 --key <物理键 id 或 index>")?;
    let key = resolve_key(&key_arg)?;
    let action = if let Some(raw) = option(args, "--raw") { parse_action(&format!("raw:{raw}"), "")? }
        else { let target = option(args, "--to").ok_or("缺少 --to <目标键|媒体键|default>，或 --raw 4字节动作")?; parse_action(&target, &option(args, "--mods").unwrap_or_default())? };
    let mut profile = load_local_profile();
    let map = if layer == "top" { &mut profile.remap_top } else { &mut profile.remap_fn };
    if action[0] == 0 { map.remove(&key.index); } else { map.insert(key.index, action); }
    let entries = map.clone();
    let mut dev = Esc66Device::open()?;
    write_remap_table(&mut dev, &layer, &entries)?;
    save_local_profile(&profile)?;
    if action[0] == 0 { println!("已清除 {} / {} 的改键（{}=默认行为）。整层表已重新提交。", layer, key.id, key.index); }
    else { println!("已写入 {} / {} ({})：action={:02X} {:02X} {:02X} {:02X}。整层表已提交并保存到本地档案。", layer, key.id, key.index, action[0], action[1], action[2], action[3]); }
    Ok(())
}

fn cmd_remap_reset(args: &[String]) -> Result<(), String> {
    let layer = option(args, "--layer").unwrap_or_else(|| "all".into());
    if !matches!(layer.as_str(), "top" | "fn" | "all") { return Err("--layer 取 top/fn/all".into()); }
    let mut profile = load_local_profile();
    let mut dev = Esc66Device::open()?;
    if layer == "top" || layer == "all" { write_remap_table(&mut dev, "top", &BTreeMap::new())?; profile.remap_top.clear(); }
    if layer == "fn" || layer == "all" { write_remap_table(&mut dev, "fn", &BTreeMap::new())?; profile.remap_fn.clear(); }
    save_local_profile(&profile)?;
    println!("已清空并提交 {} 层改键表（全部槽位默认行为）。", layer);
    Ok(())
}

fn apply_profile(profile: &mut Esc66Profile) -> Result<(), String> {
    let mut dev = Esc66Device::open()?;
    let light_ack = dev.write_lighting(&profile.lighting)?;
    if !profile.colors.is_empty() {
        let (table, _) = dev.read_colors()?;
        write_colors_table(&mut dev, &table, &profile.colors)?;
    }
    if !profile.remap_top.is_empty() { write_remap_table(&mut dev, "top", &profile.remap_top)?; }
    if !profile.remap_fn.is_empty() { write_remap_table(&mut dev, "fn", &profile.remap_fn)?; }
    let _ = light_ack;
    save_local_profile(profile)?;
    Ok(())
}

fn cmd_profile(pos: &[&str], _args: &[String]) -> Result<(), String> {
    let action = pos.get(1).copied().unwrap_or("path");
    match action {
        "path" => { println!("{}", local_profile_path().display()); Ok(()) }
        "show" => { println!("{}", serde_json::to_string_pretty(&load_local_profile()).map_err(|e| e.to_string())?); Ok(()) }
        "save" | "export" => {
            let file = pos.get(2).ok_or("profile save 需要文件路径")?;
            let p = load_local_profile();
            let data = serde_json::to_vec_pretty(&p).map_err(|e| e.to_string())?;
            if let Some(parent) = std::path::Path::new(file).parent().filter(|p| !p.as_os_str().is_empty()) { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
            std::fs::write(file, data).map_err(|e| e.to_string())?;
            println!("已导出本地档案到 {file}"); Ok(())
        }
        "load" | "apply" | "import" => {
            let file = pos.get(2).ok_or("profile apply 需要文件路径")?;
            let mut p: Esc66Profile = serde_json::from_slice(&std::fs::read(file).map_err(|e| e.to_string())?).map_err(|e| format!("档案 JSON 无效：{e}"))?;
            p.lighting.validate()?;
            apply_profile(&mut p)?;
            println!("已应用 {file}：灯效={}、改键上层 {}、Fn {}、颜色覆盖 {}。", mode_label(p.lighting.mode), p.remap_top.len(), p.remap_fn.len(), p.colors.len());
            if p.colors.is_empty() { println!("提示：该档案没有 colors 字段，未改动逐键 RGB 表。"); }
            Ok(())
        }
        _ => Err(format!("未知 profile 动作 {action}")),
    }
}

fn cmd_raw(args: &[String]) -> Result<(), String> {
    let pos = positional(args);
    let hexstr = pos.get(1).ok_or("raw 需要十六进制 payload，例如 04:18 或 0418")?;
    let clean: String = hexstr.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if clean.len() % 2 != 0 || clean.len() > 128 { return Err("raw payload 必须为偶数个十六进制字符且 ≤64 字节".into()); }
    let bytes = (0..clean.len()).step_by(2).map(|i| u8::from_str_radix(&clean[i..i + 2], 16)).collect::<Result<Vec<_>, _>>().map_err(|_| "无效十六进制")?;
    let mut payload = [0u8; 64]; payload[..bytes.len()].copy_from_slice(&bytes);
    let dev = Esc66Device::open()?;
    dev.set_payload(&payload)?; thread::sleep(Duration::from_millis(8));
    let reply = dev.get_payload()?;
    println!("TX {}", hex(&payload[..bytes.len()]));
    println!("RX {}", hex(&reply));
    Ok(())
}
