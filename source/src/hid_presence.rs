//! Match lighting interfaces to connected configuration interfaces by physical USB instance.
use g600ctl::gui::lighting::{Reading, Status};
use std::{ffi::{CStr, CString}, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Devices::{DeviceAndDriverInstallation::*, Properties::*},
    System::Registry::*,
};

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
    if result == 0 && size == 4 && value <= 1 { Some(value == 1) } else { None }
}

// Report only the per-device switch. Missing or conflicting values are unknown.
#[derive(Default)]
pub struct Lighting {
    devices: std::collections::HashMap<String, Option<bool>>,
}

impl Lighting {
    pub fn read() -> Self {
        let mut result = Self::default();
        let Some(devices) = open(DEVICES, KEY_ENUMERATE_SUB_KEYS) else { return result };
        for index in 0.. {
            let mut name = [0u16; 256];
            let mut size = name.len() as u32;
            if unsafe { RegEnumKeyExW(devices.0, index, name.as_mut_ptr(), &mut size, null_mut(),
                null_mut(), null_mut(), null_mut()) } != 0 { break; }
            let name = String::from_utf16_lossy(&name[..size as usize]);
            let Some(owner) = usb_owner(&format!(r"\\?\{name}")) else { continue };
            let value = open(&format!(r"{DEVICES}\{name}"), KEY_QUERY_VALUE).as_ref().and_then(enabled);
            result.record(owner, value);
        }
        result
    }

    fn record(&mut self, owner: String, value: Option<bool>) {
        self.devices.entry(owner)
            .and_modify(|previous| { if *previous != value { *previous = None; } })
            .or_insert(value);
    }

    pub fn for_paths(&self, paths: Option<&[CString]>) -> Status {
        let Some(paths) = paths else {
            return Status::default();
        };
        let owners = paths.iter().map(|path| path.to_str().ok().and_then(usb_owner));
        self.for_owners(owners)
    }

    fn for_owners(&self, owners: impl Iterator<Item = Option<String>>) -> Status {
        let mut owners: Vec<_> = owners.collect();
        owners.sort_unstable();
        owners.dedup();
        let mice = owners.iter().map(|owner| {
            let value = owner.as_ref().and_then(|id| self.devices.get(id)).copied().flatten();
            Reading::from(value)
        }).collect();
        Status { mice }
    }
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
    fn lighting_follows_each_physical_mouse() {
        let mut lighting = Lighting::default();
        lighting.record("B".into(), Some(false));
        lighting.record("A".into(), Some(true));
        let state = lighting.for_owners(["B", "A", "A", "C"].map(|s| Some(s.into())).into_iter());
        assert_eq!(state.mice, [Reading::On, Reading::Off, Reading::Unknown]);
        lighting.record("B".into(), Some(true));
        assert_eq!(lighting.for_owners([Some("B".into())].into_iter()).mice, [Reading::Unknown]);
    }

    #[test]
    fn missing_data_is_not_off_or_disconnected() {
        let lighting = Lighting::default();
        assert_eq!(lighting.for_paths(None).mice, [Reading::Unknown]);
        assert_eq!(lighting.for_owners([None].into_iter()).mice, [Reading::Unknown]);
        assert!(lighting.for_paths(Some(&[])).mice.is_empty());
    }
}
