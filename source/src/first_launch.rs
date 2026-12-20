//! One opportunity per installation, even when no mouse has lighting enabled.
//! Only the primary interactive process gets here, never captures or HID workers.
use std::{fs, path::Path};

pub fn claim() -> bool {
    if crate::update::is_packaged() {
        // Earlier Store builds also created this private folder on every launch.
        // Create it exclusively so an upgrade is not treated as a fresh install.
        return std::env::var_os("LOCALAPPDATA").filter(|s| !s.is_empty())
            .is_some_and(|root| claim_store(&Path::new(&root).join("MMOMouseControl")));
    }
    std::env::current_exe().ok().and_then(|exe| exe.parent().map(claim_exe)).unwrap_or(false)
}

fn claim_store(data: &Path) -> bool {
    fs::create_dir(data).is_ok()
}

fn claim_exe(dir: &Path) -> bool {
    if dir.join(".mmo-installed").is_file() {
        // Setup creates this token on a new install only, including reinstall.
        return fs::remove_file(dir.join(".mmo-first-launch")).is_ok();
    }
    // A standalone test copy has its own lifetime, separate from installed apps.
    fs::File::create_new(dir.join(".mmo-launched")).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_run_is_separate_for_installer_portable_and_store() {
        let root = std::env::temp_dir().join(format!("mmo-first-{}-{:?}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root).unwrap();
        assert!(claim_exe(&root));
        assert!(!claim_exe(&root));
        fs::write(root.join(".mmo-installed"), "managed").unwrap();
        assert!(!claim_exe(&root)); // upgrade from an older installer
        fs::write(root.join(".mmo-first-launch"), "pending").unwrap();
        assert!(claim_exe(&root));
        assert!(!claim_exe(&root));
        let data = root.join("MMOMouseControl");
        assert!(claim_store(&data));
        fs::write(data.join("m908.draft"), "existing").unwrap();
        assert!(!claim_store(&data));
        assert_eq!(fs::read_to_string(data.join("m908.draft")).unwrap(), "existing");
        fs::remove_dir_all(root).unwrap();
    }
}
