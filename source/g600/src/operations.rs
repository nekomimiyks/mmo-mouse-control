use std::path::{Path, PathBuf};
use hidapi::HidDevice;
use crate::{backup, device};

pub trait ProfileDevice {
    fn read_settings(&self) -> Result<device::ReadSettings, String>;
    fn write_profile(&self, index: u8, data: &[u8]) -> Result<(), String>;
}

impl ProfileDevice for HidDevice {
    fn read_settings(&self) -> Result<device::ReadSettings, String> { device::read_settings(self) }
    fn write_profile(&self, index: u8, data: &[u8]) -> Result<(), String> { device::write_profile(self, index, data) }
}

pub trait RecoveryDevice: ProfileDevice {
    fn active(&self) -> Result<crate::protocol::Active, String>;
    fn select(&self, profile: u8) -> Result<(), String>;
    fn restore_dpi(&self, slot: u8) -> Result<(), String>;
}

impl RecoveryDevice for HidDevice {
    fn active(&self) -> Result<crate::protocol::Active, String> {
        use crate::protocol::{Active, ACTIVE_LEN, REPORT_ACTIVE};
        Active::parse(&device::get_report(self, REPORT_ACTIVE, ACTIVE_LEN)?)
    }
    fn select(&self, profile: u8) -> Result<(), String> { device::select_profile(self, profile) }

    fn restore_dpi(&self, slot: u8) -> Result<(), String> {
        device::set_report(self, &[crate::protocol::REPORT_ACTIVE, 0x40 | (slot << 1), 0, 0])
    }
}

fn select_with_dpi<D: RecoveryDevice>(dev: &D, active: crate::protocol::Active, restore_slot: bool) -> Result<(), String> {
    dev.select(active.profile)?;
    let selected = dev.active()?;
    if selected.profile != active.profile {
        return Err("使用中のプロファイルが変化しました。".into());
    }
    if restore_slot && selected.dpi_slot != active.dpi_slot { dev.restore_dpi(active.dpi_slot)?; }
    Ok(())
}

/// Profile selection resets the slot to its default. A backup edited after capture
/// can also have disabled the saved slot, in which case keep the device default.
pub fn restore_active<D: RecoveryDevice>(dev: &D, active: crate::protocol::Active, profiles: &[(u8, Vec<u8>)]) -> Result<device::ReadSettings, String> {
    let (_, raw) = profiles.iter().find(|(id, _)| *id == active.profile).ok_or("復元するプロファイルがありません。")?;
    let profile = crate::protocol::Profile::parse(raw)?;
    let enabled = profile.dpi.get(active.dpi_slot as usize).is_some_and(|&dpi| dpi != 0);
    select_with_dpi(dev, active, enabled)?;
    let after = dev.read_settings()?;
    verify_readback(&after, profiles.iter().map(|(id, data)| (*id, data.as_slice())), Some(active.profile))?;
    if enabled && after.active.dpi_slot != active.dpi_slot {
        return Err("復元後のDPIスロットが一致しません。".into());
    }
    Ok(after)
}

/// Reactivate the onboard assignment after a KVM switch without writing any profile data.
pub fn recover_buttons<D: RecoveryDevice>(dev: &D, expected_profile: Option<u8>) -> Result<device::ReadSettings, String> {
    let before = dev.read_settings()?;
    let active = before.active;
    if expected_profile.is_some_and(|expected| expected != active.profile) || dev.active()? != active {
        return Err("実機の設定が変化しました。もう一度お試しください。".into());
    }
    select_with_dpi(dev, active, true)?;
    let after = dev.read_settings()?;
    if after.active != active { return Err("使用中のDPIまたはプロファイルが一致しません".into()); }
    verify_readback(&after, before.profiles.iter().enumerate().map(|(i,p)| (i as u8,p.raw.as_slice())), None)?;
    Ok(after)
}

#[derive(Debug)]
pub struct WriteError { pub backup: Option<PathBuf>, pub message: String }

pub fn write_profiles<D: ProfileDevice>(dev: &D, profiles: &[(u8, Vec<u8>)], dir: &Path, mut progress: impl FnMut(Option<u8>, &Path)) -> Result<PathBuf, WriteError> {
    let settings = dev.read_settings().map_err(without_backup)?;
    let path = save_before_write(&settings, dir)?;
    progress(None, &path);
    for (index, data) in profiles {
        dev.write_profile(*index, data).map_err(|message| WriteError { backup: Some(path.clone()), message })?;
        progress(Some(*index), &path);
    }
    Ok(path)
}

fn without_backup(message: String) -> WriteError {
    WriteError { backup: None, message }
}

pub(crate) fn save_before_write(settings: &device::ReadSettings, dir: &Path) -> Result<PathBuf, WriteError> {
    std::fs::create_dir_all(dir).map_err(|e| without_backup(format!("バックアップフォルダを作れません: {e}")))?;
    let path = backup::new_path(dir, "auto");
    backup::save_settings(settings, &path).map_err(without_backup)?;
    Ok(path)
}

pub fn verify_readback<'a>(
    settings: &device::ReadSettings,
    requested: impl IntoIterator<Item = (u8, &'a [u8])>,
    active: Option<u8>,
) -> Result<(), String> {
    for (slot, data) in requested {
        if settings.profiles.get(slot as usize).is_none_or(|profile| profile.raw != data) {
            return Err(format!("最終読み戻しでプロファイル{}が一致しません", slot + 1));
        }
    }
    if let Some(expected) = active {
        if settings.active.profile != expected {
            return Err("最終読み戻しで使用中のプロファイルが一致しません".into());
        }
    }
    Ok(())
}

/// 自動反映の直前に、編集中のプロファイルが実機で変更されていないか確認する。
pub fn write_automatic<D: ProfileDevice>(
    dev: &D,
    index: u8,
    expected: &[u8],
    data: &[u8],
    backup_dir: Option<&Path>,
) -> Result<Option<PathBuf>, WriteError> {
    let settings = dev.read_settings().map_err(without_backup)?;
    let current = settings.profiles.get(index as usize)
        .ok_or_else(|| without_backup("プロファイル番号が不正です".into()))?;
    if current.raw == data {
        return Ok(None);
    }
    if current.raw != expected {
        return Err(without_backup(format!(
            "プロファイル{}が実機で変更されています。実機設定を再読み込みしてください。", index + 1
        )));
    }
    let backup = backup_dir.map(|dir| save_before_write(&settings, dir)).transpose()?;
    dev.write_profile(index, data)
        .map_err(|message| WriteError { backup: backup.clone(), message })?;
    Ok(backup)
}

/// 自動バックアップを取らずに書き込む（GUI の即時反映で、起動後の最初の書き込みで
/// write_profiles によるバックアップを取り済みのときだけ使う）。1 件ずつ write_profile
/// （SET → 1 秒待つ → GET で照合）を完了させてから次へ進み、失敗したらそこで止める。
pub fn write_profiles_no_backup<D: ProfileDevice>(dev: &D, profiles: &[(u8, Vec<u8>)]) -> Result<(), String> {
    for (index, data) in profiles {
        dev.write_profile(*index, data)?;
    }
    Ok(())
}

pub fn backup_dir() -> Result<PathBuf, String> {
    crate::storage::backup_dir()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use crate::protocol::{Active, Profile, PROFILE_LEN, REPORT_PROFILES};

    struct Mock { writes: RefCell<Vec<u8>>, fail: Option<u8> }
    impl ProfileDevice for Mock {
        fn read_settings(&self) -> Result<device::ReadSettings, String> {
            let profiles = REPORT_PROFILES.iter().map(|id| {
                let mut raw = vec![0; PROFILE_LEN]; raw[0] = *id;
                Profile::parse(&raw).unwrap()
            }).collect();
            Ok(device::ReadSettings { active: Active { profile: 0, dpi_slot: 0 }, active_raw: vec![0xf0, 0, 0, 0], profiles })
        }
        fn write_profile(&self, index: u8, _: &[u8]) -> Result<(), String> {
            self.writes.borrow_mut().push(index);
            if self.fail == Some(index) { Err("読み戻し不一致".into()) } else { Ok(()) }
        }
    }

    #[test]
    fn kvm_recovery_reselects_active_profile_without_writing_and_restores_dpi() {
        use std::cell::Cell;
        struct Mouse { slot: Cell<u8>, selections: Cell<usize>, enabled: Cell<bool> }
        impl ProfileDevice for Mouse {
            fn read_settings(&self) -> Result<device::ReadSettings, String> {
                let mut s = Mock { writes: RefCell::default(), fail: None }.read_settings()?;
                s.active = Active { profile: 1, dpi_slot: self.slot.get() };
                s.active_raw[1] = 0x10 | (s.active.dpi_slot << 1);
                s.profiles[1].raw[44] = 0xab;
                s.profiles[1].raw[14] = 16;
                s.profiles[1].raw[16] = if self.enabled.get() { 24 } else { 0 };
                Ok(s)
            }
            fn write_profile(&self, _: u8, _: &[u8]) -> Result<(), String> {
                panic!("recovery must never write profile data")
            }
        }
        impl RecoveryDevice for Mouse {
            fn active(&self) -> Result<Active, String> { Ok(Active { profile: 1, dpi_slot: self.slot.get() }) }
            fn select(&self, profile: u8) -> Result<(), String> {
                assert_eq!(profile, 1);
                self.selections.set(self.selections.get() + 1);
                self.slot.set(0);
                Ok(())
            }
            fn restore_dpi(&self, slot: u8) -> Result<(), String> { self.slot.set(slot); Ok(()) }
        }
        let dev = Mouse { slot: Cell::new(2), selections: Cell::new(0), enabled: Cell::new(true) };
        assert!(recover_buttons(&dev, Some(0)).is_err());
        assert_eq!(dev.selections.get(), 0);
        let after = recover_buttons(&dev, Some(1)).unwrap();
        assert_eq!(dev.selections.get(), 1);
        assert_eq!(after.active, Active { profile: 1, dpi_slot: 2 });
        let backup = [(1, after.profiles[1].raw.clone())];
        dev.slot.set(0);
        assert_eq!(restore_active(&dev, after.active, &backup).unwrap().active, after.active);
        dev.enabled.set(false);
        let edited = [(1, dev.read_settings().unwrap().profiles[1].raw.clone())];
        assert_eq!(restore_active(&dev, after.active, &edited).unwrap().active.dpi_slot, 0);
    }

    #[test]
    fn backup_failure_prevents_writes() {
        let dev = Mock { writes: RefCell::new(vec![]), fail: None };
        let file = Path::new("Cargo.toml");
        let err = write_profiles(&dev, &[(0, vec![])], file, |_, _| {}).unwrap_err();
        assert!(err.backup.is_none());
        assert!(dev.writes.borrow().is_empty());
    }

    #[test]
    fn final_readback_rejects_a_profile_changed_after_its_individual_check() {
        let dev = Mock { writes: RefCell::new(vec![]), fail: None };
        let mut actual = dev.read_settings().unwrap();
        let requested = actual.profiles.iter().map(|p| p.raw.clone()).collect::<Vec<_>>();
        let profiles = || requested.iter().enumerate().map(|(slot, data)| (slot as u8, data.as_slice()));
        assert!(verify_readback(&actual, profiles(), Some(0)).is_ok());
        actual.profiles[0].raw[1] = 11;
        assert!(verify_readback(&actual, profiles(), Some(0)).is_err());
        actual.profiles[0].raw.clone_from(&requested[0]);
        actual.active.profile = 1;
        assert!(verify_readback(&actual, profiles(), Some(0)).is_err());
    }

    #[test]
    fn mismatch_stops_later_writes() {
        let dev = Mock { writes: RefCell::new(vec![]), fail: Some(1) };
        let dir = Path::new("target/operations-test-mismatch");
        let err = write_profiles(&dev, &[(0, vec![]), (1, vec![]), (2, vec![])], dir, |_, _| {}).unwrap_err();
        assert!(err.backup.is_some());
        assert_eq!(*dev.writes.borrow(), vec![0, 1]);
        std::fs::remove_file(err.backup.unwrap()).unwrap();
    }

    #[test]
    fn automatic_write_checks_the_device_baseline_before_writing() {
        let dev = Mock { writes: RefCell::new(vec![]), fail: None };
        let mut base = dev.read_settings().unwrap().profiles[0].raw.clone();
        let mut new = base.clone();
        new[1] = 9;

        base[1] = 2;
        assert!(write_automatic(&dev, 0, &base, &new, None).is_err());
        assert!(dev.writes.borrow().is_empty());
        assert!(write_automatic(&dev, 0, &new, &base, None).is_err());
        assert!(dev.writes.borrow().is_empty());

        base[1] = 0;
        assert!(write_automatic(&dev, 0, &new, &base, None).unwrap().is_none());
        assert!(dev.writes.borrow().is_empty());
        write_automatic(&dev, 0, &base, &new, None).unwrap();
        assert_eq!(*dev.writes.borrow(), [0]);
    }

    #[test]
    fn no_backup_writes_in_order_and_stops_on_mismatch() {
        let dev = Mock { writes: RefCell::new(vec![]), fail: None };
        write_profiles_no_backup(&dev, &[(2, vec![]), (0, vec![])]).unwrap();
        assert_eq!(*dev.writes.borrow(), vec![2, 0]);
        let dev = Mock { writes: RefCell::new(vec![]), fail: Some(0) };
        assert!(write_profiles_no_backup(&dev, &[(0, vec![]), (1, vec![])]).is_err());
        assert_eq!(*dev.writes.borrow(), vec![0]);
    }
}
