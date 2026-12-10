#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use g600ctl::{device, operations, protocol::{PRODUCT_G600, VENDOR_LOGITECH}};
use hidapi::{HidApi, HidDevice};
use std::{process::ExitCode, thread, time::{Duration, Instant}};

fn main() -> ExitCode {
    HidApi::disable_device_discovery();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let status = match ready_mouse() {
            Ok(Some((mouse, profile))) => {
                // Once selection starts, never repeat it on a later verification failure.
                return if operations::recover_buttons(&mouse, Some(profile)).is_ok() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                };
            }
            Ok(None) => ExitCode::from(2),
            Err(ProbeError::Ambiguous) => return ExitCode::from(3),
            Err(ProbeError::NotReady) => ExitCode::FAILURE,
        };
        if Instant::now() >= deadline { return status; }
        thread::sleep(Duration::from_secs(1));
    }
}

enum ProbeError { Ambiguous, NotReady }

fn ready_mouse() -> Result<Option<(HidDevice, u8)>, ProbeError> {
    let api = device::g600_interfaces().map_err(|_| ProbeError::NotReady)?;
    let mut targets = api.device_list().filter(|info| {
        info.vendor_id() == VENDOR_LOGITECH && info.product_id() == PRODUCT_G600
            && info.usage_page() == 0xff80 && info.usage() == 0x80
    });
    let Some(info) = targets.next() else { return Ok(None) };
    if targets.next().is_some() { return Err(ProbeError::Ambiguous); }
    let mouse = info.open_device(&api).map_err(|_| ProbeError::NotReady)?;
    let settings = device::read_settings(&mouse).map_err(|_| ProbeError::NotReady)?;
    Ok(Some((mouse, settings.active.profile)))
}
