//! Manual Night Light switch. Only the state record is changed, never the schedule or strength.
//! CloudStore is undocumented: reject unfamiliar records rather than patching arbitrary bytes.
use crate::util;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::{h, HSTRING};
use windows::Win32::System::Registry::*;

const PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate";
const HEADER: &[u8] = &[0x43, 0x42, 1, 0];

fn varint(data: &[u8], pos: &mut usize) -> Option<u64> {
    let mut value = 0;
    for shift in (0..70).step_by(7) {
        let b = *data.get(*pos)?;
        *pos += 1;
        if shift == 63 && b > 1 {
            return None;
        }
        value |= u64::from(b & 127) << shift;
        if b & 128 == 0 {
            return Some(value);
        }
    }
    None
}

fn put(out: &mut Vec<u8>, mut value: u64) {
    while value >= 128 {
        out.push(value as u8 | 128);
        value >>= 7;
    }
    out.push(value as u8);
}

fn decode(data: &[u8]) -> Option<(bool, u64)> {
    if !data.starts_with(&[0x43, 0x42, 1, 0, 0x0a, 2, 1, 0, 0x2a, 6]) {
        return None;
    }
    let mut pos = 10;
    let stamp = varint(data, &mut pos)?;
    if data.get(pos..pos + 3)? != [0x2a, 0x2b, 0x0e] {
        return None;
    }
    pos += 3;
    let len = usize::try_from(varint(data, &mut pos)?).ok()?;
    let end = pos.checked_add(len)?;
    let inner = data.get(pos..end)?;
    if !inner.starts_with(HEADER) || data.get(end..)? != [0, 0, 0] {
        return None;
    }
    let mut p = 4;
    let on = inner.get(p..p + 2) == Some(&[0x10, 0]);
    if on {
        p += 2;
    }
    if inner.get(p..p + 3) == Some(&[0xd0, 0x0a, 2]) {
        p += 3;
    }
    if inner.get(p..p + 2)? != [0xc6, 0x14] {
        return None;
    }
    p += 2;
    varint(inner, &mut p)?;
    // An explicit unusable flag (or any unknown field) must not be overwritten.
    if inner.get(p..)? != [0] {
        return None;
    }
    Some((on, stamp))
}

fn encode(on: bool, stamp: u64, filetime: u64) -> Vec<u8> {
    let mut inner = HEADER.to_vec();
    if on {
        inner.extend([0x10, 0]);
    }
    inner.extend([0xd0, 0x0a, 2, 0xc6, 0x14]);
    put(&mut inner, filetime);
    inner.push(0);
    let mut out = vec![0x43, 0x42, 1, 0, 0x0a, 2, 1, 0, 0x2a, 6];
    put(&mut out, stamp);
    out.extend([0x2a, 0x2b, 0x0e]);
    put(&mut out, inner.len() as u64);
    out.extend(inner);
    out.extend([0, 0, 0]);
    out
}

pub fn active() -> Option<bool> {
    decode(&util::reg_bytes(HKEY_CURRENT_USER, PATH, "Data")?).map(|s| s.0)
}

pub fn toggle() -> Result<bool, String> {
    let data = util::reg_bytes(HKEY_CURRENT_USER, PATH, "Data").ok_or("Night Light is unavailable on this display.")?;
    let (on, stamp) = decode(&data).ok_or("This Windows Night Light state is not supported.")?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?;
    let next = stamp.checked_add(2).ok_or("Invalid Night Light timestamp.")?.max(now.as_secs());
    let filetime = (now.as_secs() + 11_644_473_600) * 10_000_000 + u64::from(now.subsec_nanos() / 100);
    let bytes = encode(!on, next, filetime);
    unsafe {
        let mut key = HKEY::default();
        RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(PATH), None, KEY_SET_VALUE, &mut key).ok().map_err(|e| e.to_string())?;
        let result = RegSetValueExW(key, h!("Data"), None, REG_BINARY, Some(&bytes)).ok();
        let _ = RegCloseKey(key);
        result.map_err(|e| e.to_string())?;
    }
    Ok(!on)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_switch_round_trips_and_advances_time() {
        for on in [false, true] {
            let blob = encode(on, 1_800_000_000, 134_000_000_000_000_000);
            assert_eq!(decode(&blob), Some((on, 1_800_000_000)));
            for end in 0..blob.len() {
                assert_eq!(decode(&blob[..end]), None);
            }
        }
    }

    #[test]
    fn scheduled_state_is_supported_but_unknown_fields_are_not() {
        let mut blob = encode(false, 1_800_000_000, 134_000_000_000_000_000);
        let p = blob.windows(3).position(|b| b == [0xd0, 0x0a, 2]).unwrap();
        blob.drain(p..p + 3);
        blob[18] -= 3;
        assert_eq!(decode(&blob), Some((false, 1_800_000_000)));
        blob.push(1);
        assert_eq!(decode(&blob), None);
    }

    #[test]
    fn windows_manual_state_fixture_is_recognized() {
        let bytes = [
            0x43, 0x42, 1, 0, 0x0a, 2, 1, 0, 0x2a, 6, 0xb9, 0x92, 0xd1, 0xd9, 6, 0x2a, 0x2b, 0x0e, 0x13, 0x43, 0x42, 1, 0, 0xd0, 0x0a, 2, 0xc6, 0x14, 0xcc, 0x9c, 0x90, 0xde, 0x88, 0xfe, 0xe5, 0xee,
            1, 0, 0, 0, 0,
        ];
        assert_eq!(decode(&bytes).map(|s| s.0), Some(false));
    }

    #[test]
    #[ignore = "changes the local display briefly; run explicitly on a Night Light capable PC"]
    fn local_display_toggle_and_restore() {
        let before = active().expect("Night Light must be available");
        let changed = toggle().expect("toggle failed");
        let observed = active();
        let restored = toggle().expect("restore failed");
        assert_eq!(changed, !before);
        assert_eq!(observed, Some(!before));
        assert_eq!(restored, before);
        assert_eq!(active(), Some(before));
    }
}
