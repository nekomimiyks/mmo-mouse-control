#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod about;
mod combined;
mod hid_presence;
mod first_launch;
mod capture;
mod pointer;
mod settings_backup;
mod store_restart;
mod theme;
mod ui;
mod update;

use g600ctl::gui;
use m908ctl::{device, identification};

#[cfg(windows)]
fn launch_uri(target: &str) -> bool {
    use windows_sys::Win32::UI::{
        Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    };

    let uri = g600ctl::gui::single::wide(target);
    // 指定していないシェル引数は、Windows APIの既定値（NULLまたは0）にする。
    let mut request: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    request.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    request.fMask = SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC;
    request.lpFile = uri.as_ptr();
    request.nShow = SW_SHOWNORMAL;
    unsafe { ShellExecuteExW(&mut request) != 0 }
}

#[cfg(not(windows))]
fn launch_uri(_target: &str) -> bool {
    false
}

fn main() -> eframe::Result {
    let mut capture_args = std::env::args_os().skip(1);
    if capture_args.next().as_deref() == Some(std::ffi::OsStr::new("--sample-capture")) {
        if let (Some(language), Some(screen), Some(output), None) =
            (capture_args.next(), capture_args.next(), capture_args.next(), capture_args.next())
        {
            return capture::run(language.to_string_lossy().into(), screen.to_string_lossy().into(), output.into());
        }
        std::process::exit(2);
    }
    device::initialize_hid();
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some(identification::WORKER_FLAG) {
        if identification::worker_main_with_args(args).is_err() {
            std::process::exit(1);
        }
        return Ok(());
    }

    let args = ui::Options::parse();
    let preview = args.capture.is_some();
    let _instance = if preview {
        None
    } else {
        match gui::single::acquire() {
            Some(instance) => Some(instance),
            None => return Ok(()),
        }
    };
    // Check before settings migration creates the Store data directory.
    let first_launch = !preview && first_launch::claim();
    if first_launch && update::is_packaged() && std::env::args_os().len() == 1 {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe.with_file_name("StoreShortcut.exe")).spawn();
        }
    }
    if !preview {
        if let Err(error) = settings_backup::apply_pending() {
            settings_backup::show_startup_error(&error);
            return Ok(());
        }
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("the bundled application icon is a valid PNG");
    eframe::run_native(
        gui::single::WINDOW_TITLE,
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_icon(icon)
                .with_inner_size(args.size)
                .with_min_inner_size([600.0, 300.0])
                .with_visible(!preview),
            ..Default::default()
        },
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            theme::install_fonts(ctx);
            let m908 = ui::App::new(ctx, args);
            if preview {
                return Ok(Box::new(combined::Preview(m908)));
            }
            let g600 = gui::App::new(ctx);
            let restart = store_restart::StoreRestart::register(cc);
            Ok(Box::new(combined::App::new(ctx, m908, g600, restart, first_launch)))
        }),
    )
}
