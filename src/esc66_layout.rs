//! Auto-generated from the vendor KeyboardLayout.xml; physical 66-key ESC66/HFD801KJC layout.
#![allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct KeyPos {
    pub index: u8,
    pub light: u8,
    pub usage: u8,
    pub id: &'static str,
    pub label: &'static str,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

pub const KEYS: &[KeyPos] = &[
    KeyPos { index: 1, light: 1, usage: 0x29, id: "esc", label: "Esc", x: 29, y: 32, w: 38, h: 38 },
    KeyPos { index: 20, light: 20, usage: 0x1E, id: "1", label: "1", x: 77, y: 32, w: 38, h: 38 },
    KeyPos { index: 21, light: 21, usage: 0x1F, id: "2", label: "2", x: 122, y: 32, w: 38, h: 38 },
    KeyPos { index: 22, light: 22, usage: 0x20, id: "3", label: "3", x: 171, y: 32, w: 38, h: 38 },
    KeyPos { index: 23, light: 23, usage: 0x21, id: "4", label: "4", x: 218, y: 32, w: 38, h: 38 },
    KeyPos { index: 24, light: 24, usage: 0x22, id: "5", label: "5", x: 264, y: 32, w: 38, h: 38 },
    KeyPos { index: 25, light: 25, usage: 0x23, id: "6", label: "6", x: 310, y: 32, w: 38, h: 38 },
    KeyPos { index: 26, light: 26, usage: 0x24, id: "7", label: "7", x: 356, y: 32, w: 38, h: 38 },
    KeyPos { index: 27, light: 27, usage: 0x25, id: "8", label: "8", x: 403, y: 32, w: 38, h: 38 },
    KeyPos { index: 28, light: 28, usage: 0x26, id: "9", label: "9", x: 450, y: 32, w: 38, h: 38 },
    KeyPos { index: 29, light: 29, usage: 0x27, id: "0", label: "0", x: 497, y: 32, w: 38, h: 38 },
    KeyPos { index: 30, light: 30, usage: 0x2D, id: "-", label: "-", x: 544, y: 32, w: 38, h: 38 },
    KeyPos { index: 31, light: 31, usage: 0x2E, id: "=", label: "=", x: 590, y: 32, w: 38, h: 38 },
    KeyPos { index: 37, light: 37, usage: 0x2B, id: "tab", label: "Tab", x: 29, y: 83, w: 60, h: 38 },
    KeyPos { index: 38, light: 38, usage: 0x14, id: "q", label: "Q", x: 100, y: 83, w: 38, h: 38 },
    KeyPos { index: 39, light: 39, usage: 0x1A, id: "w", label: "W", x: 147, y: 83, w: 38, h: 38 },
    KeyPos { index: 40, light: 40, usage: 0x08, id: "e", label: "E", x: 194, y: 83, w: 38, h: 38 },
    KeyPos { index: 41, light: 41, usage: 0x15, id: "r", label: "R", x: 241, y: 83, w: 38, h: 38 },
    KeyPos { index: 42, light: 42, usage: 0x17, id: "t", label: "T", x: 288, y: 83, w: 38, h: 38 },
    KeyPos { index: 43, light: 43, usage: 0x1C, id: "y", label: "Y", x: 335, y: 83, w: 38, h: 38 },
    KeyPos { index: 44, light: 44, usage: 0x18, id: "u", label: "U", x: 380, y: 83, w: 38, h: 38 },
    KeyPos { index: 45, light: 45, usage: 0x0C, id: "i", label: "I", x: 427, y: 83, w: 38, h: 38 },
    KeyPos { index: 46, light: 46, usage: 0x12, id: "o", label: "O", x: 472, y: 83, w: 38, h: 38 },
    KeyPos { index: 47, light: 47, usage: 0x13, id: "p", label: "P", x: 518, y: 83, w: 38, h: 38 },
    KeyPos { index: 48, light: 48, usage: 0x2F, id: "[", label: "[", x: 566, y: 83, w: 38, h: 38 },
    KeyPos { index: 49, light: 49, usage: 0x30, id: "]", label: "]", x: 613, y: 83, w: 38, h: 38 },
    KeyPos { index: 55, light: 55, usage: 0x39, id: "caps", label: "Caps", x: 29, y: 132, w: 70, h: 38 },
    KeyPos { index: 56, light: 56, usage: 0x04, id: "a", label: "A", x: 112, y: 132, w: 38, h: 38 },
    KeyPos { index: 57, light: 57, usage: 0x16, id: "s", label: "S", x: 158, y: 132, w: 38, h: 38 },
    KeyPos { index: 58, light: 58, usage: 0x07, id: "d", label: "D", x: 204, y: 132, w: 38, h: 38 },
    KeyPos { index: 59, light: 59, usage: 0x09, id: "f", label: "F", x: 250, y: 132, w: 38, h: 38 },
    KeyPos { index: 60, light: 60, usage: 0x0A, id: "g", label: "G", x: 296, y: 132, w: 38, h: 38 },
    KeyPos { index: 61, light: 61, usage: 0x0B, id: "h", label: "H", x: 342, y: 132, w: 38, h: 38 },
    KeyPos { index: 62, light: 62, usage: 0x0D, id: "j", label: "J", x: 389, y: 132, w: 38, h: 38 },
    KeyPos { index: 63, light: 63, usage: 0x0E, id: "k", label: "K", x: 436, y: 132, w: 38, h: 38 },
    KeyPos { index: 64, light: 64, usage: 0x0F, id: "l", label: "L", x: 483, y: 132, w: 38, h: 38 },
    KeyPos { index: 65, light: 65, usage: 0x33, id: "semicolon", label: ";", x: 530, y: 132, w: 38, h: 38 },
    KeyPos { index: 66, light: 66, usage: 0x34, id: "quote", label: "'", x: 577, y: 132, w: 38, h: 38 },
    KeyPos { index: 67, light: 67, usage: 0x31, id: "backslash", label: "\\\\", x: 658, y: 83, w: 65, h: 38 },
    KeyPos { index: 73, light: 73, usage: 0xE1, id: "left_shift", label: "LShift", x: 29, y: 179, w: 93, h: 38 },
    KeyPos { index: 74, light: 74, usage: 0x1D, id: "z", label: "Z", x: 135, y: 179, w: 38, h: 38 },
    KeyPos { index: 75, light: 75, usage: 0x1B, id: "x", label: "X", x: 181, y: 179, w: 38, h: 38 },
    KeyPos { index: 76, light: 76, usage: 0x06, id: "c", label: "C", x: 227, y: 179, w: 38, h: 38 },
    KeyPos { index: 77, light: 77, usage: 0x19, id: "v", label: "V", x: 273, y: 179, w: 38, h: 38 },
    KeyPos { index: 78, light: 78, usage: 0x05, id: "b", label: "B", x: 320, y: 179, w: 38, h: 38 },
    KeyPos { index: 79, light: 79, usage: 0x11, id: "n", label: "N", x: 367, y: 179, w: 38, h: 38 },
    KeyPos { index: 80, light: 80, usage: 0x10, id: "m", label: "M", x: 414, y: 179, w: 38, h: 38 },
    KeyPos { index: 81, light: 81, usage: 0x36, id: "comma", label: ",", x: 461, y: 179, w: 38, h: 38 },
    KeyPos { index: 82, light: 82, usage: 0x37, id: "period", label: ".", x: 508, y: 179, w: 38, h: 38 },
    KeyPos { index: 83, light: 83, usage: 0x38, id: "slash", label: "/", x: 555, y: 179, w: 38, h: 38 },
    KeyPos { index: 84, light: 84, usage: 0xE5, id: "right_shift", label: "RShift", x: 602, y: 179, w: 70, h: 38 },
    KeyPos { index: 85, light: 85, usage: 0x28, id: "enter", label: "Enter", x: 625, y: 132, w: 95, h: 38 },
    KeyPos { index: 91, light: 91, usage: 0xE0, id: "left_ctrl", label: "LCtrl", x: 29, y: 231, w: 46, h: 38 },
    KeyPos { index: 92, light: 92, usage: 0xE3, id: "left_win", label: "Win", x: 90, y: 231, w: 46, h: 38 },
    KeyPos { index: 93, light: 93, usage: 0xE2, id: "left_alt", label: "LAlt", x: 148, y: 231, w: 46, h: 38 },
    KeyPos { index: 94, light: 94, usage: 0x2C, id: "space", label: "Space", x: 205, y: 231, w: 285, h: 38 },
    KeyPos { index: 95, light: 95, usage: 0xE6, id: "right_alt", label: "RAlt", x: 497, y: 231, w: 46, h: 38 },
    KeyPos { index: 96, light: 96, usage: 0xAF, id: "fn", label: "fn", x: 555, y: 231, w: 46, h: 38 },
    KeyPos { index: 99, light: 99, usage: 0x50, id: "left", label: "Left", x: 636, y: 229, w: 38, h: 38 },
    KeyPos { index: 100, light: 100, usage: 0x51, id: "down", label: "Down", x: 682, y: 229, w: 38, h: 38 },
    KeyPos { index: 101, light: 101, usage: 0x52, id: "up", label: "Up", x: 682, y: 179, w: 38, h: 38 },
    KeyPos { index: 102, light: 102, usage: 0x4F, id: "right", label: "Right", x: 728, y: 229, w: 38, h: 38 },
    KeyPos { index: 103, light: 103, usage: 0x2A, id: "backspace", label: "Bksp", x: 635, y: 32, w: 85, h: 38 },
    KeyPos { index: 118, light: 118, usage: 0x4B, id: "page_up", label: "PgUp", x: 728, y: 132, w: 38, h: 38 },
    KeyPos { index: 119, light: 119, usage: 0x4C, id: "del", label: "Del", x: 728, y: 83, w: 38, h: 38 },
    KeyPos { index: 121, light: 121, usage: 0x4E, id: "page_down", label: "PgDn", x: 728, y: 179, w: 38, h: 38 },
];

pub fn key_by_id(id: &str) -> Option<KeyPos> {
    KEYS.iter().copied().find(|k| k.id.eq_ignore_ascii_case(id))
}

pub fn key_by_index(index: u8) -> Option<KeyPos> {
    KEYS.iter().copied().find(|k| k.index == index)
}

pub fn key_by_usage(usage: u8) -> Option<KeyPos> {
    KEYS.iter().copied().find(|k| k.usage == usage)
}
