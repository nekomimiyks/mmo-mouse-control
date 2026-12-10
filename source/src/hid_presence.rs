//! Match lighting interfaces to connected configuration interfaces by physical USB instance.
use crate::combined::Mouse;
use std::{ffi::CStr, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Devices::{DeviceAndDriverInstallation::*, Properties::*},
    System::Registry::*,
};

const LIGHTING: &str = r"Software\Microsoft\Lighting";
const DEVICES: &str = r"Software\Microsoft\Lighting\Devices";
const ENABLED: &str = "AmbientLightingEnabled";

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

fn devnode(interface: &str) -> Option<u32> {
    let path = wide(interface);
    let mut id = [0u16; MAX_DEVICE_ID_LEN as usize];
    let mut bytes = (id.len() * 2) as u32;
    let mut ty = 0;
    let mut node = 0;
    unsafe {
        if CM_Get_Device_Interface_PropertyW(path.as_ptr(), &DEVPKEY_Device_InstanceId, &mut ty,
            id.as_mut_ptr().cast(), &mut bytes, 0) != CR_SUCCESS || ty != DEVPROP_TYPE_STRING {
            return None;
        }
        (CM_Locate_DevNodeW(&mut node, id.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS).then_some(node)
    }
}

pub fn arrival(path: &CStr) -> Option<u64> {
    let node = devnode(path.to_str().ok()?)?;
    let mut time = 0u64;
    let mut bytes = 8;
    let mut ty = 0;
    let ok = unsafe { CM_Get_DevNode_PropertyW(node, &DEVPKEY_Device_LastArrivalDate, &mut ty,
        (&mut time as *mut u64).cast(), &mut bytes, 0) };
    (ok == CR_SUCCESS && ty == DEVPROP_TYPE_FILETIME && bytes == 8).then_some(time)
}

fn is_usb_device(id: &str) -> bool {
    let mut parts = id.split('\\');
    let (Some(bus), Some(hardware), Some(instance)) = (parts.next(), parts.next(), parts.next()) else { return false };
    let hardware = hardware.to_ascii_uppercase();
    let Some((vid, pid)) = hardware.strip_prefix("VID_").and_then(|s| s.split_once("&PID_")) else { return false };
    bus.eq_ignore_ascii_case("USB") && [vid, pid].iter().all(|s| s.len() == 4 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        && !instance.is_empty() && parts.next().is_none()
}

fn usb_owner(interface: &str) -> Option<String> {
    let mut node = devnode(interface)?;
    loop {
        let mut id = [0u16; MAX_DEVICE_ID_LEN as usize];
        if unsafe { CM_Get_Device_IDW(node, id.as_mut_ptr(), id.len() as u32, 0) } != CR_SUCCESS { return None; }
        let id = String::from_utf16_lossy(&id[..id.iter().position(|x| *x == 0).unwrap_or(id.len())]);
        if is_usb_device(&id) { return Some(id.to_ascii_uppercase()); }
        let mut parent = 0;
        if unsafe { CM_Get_Parent(&mut parent, node, 0) } != CR_SUCCESS { return None; }
        node = parent;
    }
}

struct OpenKey(HKEY);
impl Drop for OpenKey {
    fn drop(&mut self) { unsafe { RegCloseKey(self.0); } }
}

fn open(path: &str, access: u32) -> Option<OpenKey> {
    let mut handle = null_mut();
    (unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, wide(path).as_ptr(), 0, access, &mut handle) } == 0)
        .then(|| OpenKey(handle))
}

fn enabled(key: &OpenKey) -> Option<bool> {
    let mut value = 0u32;
    let mut size = 4;
    let result = unsafe { RegGetValueW(key.0, null(), wide(ENABLED).as_ptr(), RRF_RT_REG_DWORD,
        null_mut(), (&mut value as *mut u32).cast(), &mut size) };
    if result == 0 && size == 4 { Some(value != 0) } else { None }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MouseLamp {
    key: String,
    owner: String,
    pub mouse: Mouse,
}

impl MouseLamp {
    fn from_owner(key: String, owner: String, mice: &[(String, Mouse)]) -> Option<Self> {
        let mouse = mice.iter().find(|(id, _)| *id == owner)?.1;
        Some(Self { key, owner, mouse })
    }
}

pub fn enabled_lamps<'a>(interfaces: impl Iterator<Item = (&'a CStr, Mouse)>) -> Vec<MouseLamp> {
    let mut result = Vec::new();
    if open(LIGHTING, KEY_QUERY_VALUE).as_ref().and_then(enabled) == Some(false) { return result; }
    let Some(devices) = open(DEVICES, KEY_ENUMERATE_SUB_KEYS) else { return result };
    let mice: Vec<_> = interfaces.filter_map(|(path, model)| Some((usb_owner(path.to_str().ok()?)?, model))).collect();
    if mice.is_empty() { return result; }
    for index in 0.. {
        let mut name = [0u16; 256];
        let mut size = name.len() as u32;
        if unsafe { RegEnumKeyExW(devices.0, index, name.as_mut_ptr(), &mut size, null_mut(),
            null_mut(), null_mut(), null_mut()) } != 0 { break; }
        let name = String::from_utf16_lossy(&name[..size as usize]);
        if open(&format!(r"{DEVICES}\{name}"), KEY_QUERY_VALUE).as_ref().and_then(enabled) != Some(true) { continue; }
        if let Some(lamp) = usb_owner(&format!(r"\\?\{name}"))
            .and_then(|owner| MouseLamp::from_owner(name, owner, &mice)) { result.push(lamp); }
    }
    result
}

pub fn disable_lamp(lamp: &MouseLamp) -> bool {
    let name = &lamp.key;
    if name.contains('\\') || usb_owner(&format!(r"\\?\{name}")).as_ref() != Some(&lamp.owner) { return false; }
    let Some(key) = open(&format!(r"{DEVICES}\{name}"), KEY_QUERY_VALUE | KEY_SET_VALUE) else { return false; };
    if enabled(&key).is_none() { return false; }
    let zero = 0u32.to_ne_bytes();
    let result = unsafe { RegSetValueExW(key.0, wide(ENABLED).as_ptr(), 0, REG_DWORD, zero.as_ptr(), 4) };
    if result != 0 || enabled(&key) != Some(false) { return false; }
    // Notify Settings and other listeners without blocking on another application's window.
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    std::thread::spawn(|| unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0,
        wide(LIGHTING).as_ptr() as isize, SMTO_ABORTIFHUNG, 100, null_mut()) });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_physical_usb_instances_identify_a_mouse() {
        assert!(is_usb_device(r"usb\vid_04d9&pid_fc4d\A"));
        assert!(is_usb_device(r"USB\VID_046D&PID_C24A\B"));
        for interface in [r"HID\VID_04D9&PID_FC4D\A", r"USB\VID_04D9&PID_FC4D&MI_02\A",
            r"USB\VID_046D&PID_C24A&LAMPARRAY\B", r"USB\VID_04D9&PID_FC4D\"] {
            assert!(!is_usb_device(interface));
        }
    }

    #[test]
    fn simultaneous_lamps_match_their_exact_connected_mouse() {
        let red = r"USB\VID_04D9&PID_FC4D\A";
        let logi = r"USB\VID_046D&PID_C24A\B";
        let mice = vec![(logi.into(), Mouse::G600), (red.into(), Mouse::M908)];
        for (id, expected) in [(red, Mouse::M908), (logi, Mouse::G600)] {
            let lamp = MouseLamp::from_owner("virtual-light".into(), id.into(), &mice).unwrap();
            assert_eq!(lamp.mouse, expected);
            assert_eq!(lamp.owner, id);
        }
        assert!(MouseLamp::from_owner("old".into(), r"USB\VID_04D9&PID_FC4D\C".into(), &mice).is_none());
    }
}
