//! What the Windows settings say: dark mode, accent on title bars, language.

use crate::win32::wide;

#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        hkey: isize,
        sub_key: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut u32,
        size: *mut u32,
    ) -> i32;
}

const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
const RRF_RT_REG_DWORD: u32 = 0x10;

fn dword(sub: &str, name: &str) -> Option<u32> {
    let (sub, name) = (wide(sub), wide(name));
    let mut data: u32 = 0;
    let mut size: u32 = 4;
    let rc = unsafe { RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), &mut data, &mut size) };
    (rc == 0).then_some(data)
}

pub fn is_dark() -> bool {
    dword("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme") == Some(0)
}

/// Whether Windows paints its accent colour on title bars.
pub fn accent_on_title_bars() -> bool {
    dword("Software\\Microsoft\\Windows\\DWM", "ColorPrevalence") == Some(1)
}

/// Whether Windows is displayed in French.
pub fn is_french() -> bool {
    let id = unsafe { GetUserDefaultUILanguage() };
    id & 0x3ff == 0x0c
}
