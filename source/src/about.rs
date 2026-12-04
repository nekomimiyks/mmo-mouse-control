use eframe::egui;
use g600ctl::gui::{i18n::tr, single::WINDOW_TITLE};

const GITHUB: &str = "https://github.com/nekomimiyks";
const STORE_WEB: &str = "https://apps.microsoft.com/search/publisher?name=nekomimiyks";

pub fn link(ui: &mut egui::Ui, open: &mut bool) {
    if ui
        .link(egui::RichText::new(tr("アプリについて")).small())
        .clicked()
    {
        *open = true;
    }
}

pub fn show(ctx: &egui::Context, open: &mut bool) {
    if !*open {
        return;
    }
    let mut close = false;
    egui::Window::new(tr("アプリについて"))
        .id(egui::Id::new("about-app"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .default_width(230.0)
        .frame(
            egui::Frame::window(&ctx.style())
                .inner_margin(0)
                .fill(egui::Color32::from_rgb(32, 37, 35))
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    egui::Color32::from_rgb(61, 71, 99),
                ))
                .corner_radius(10),
        )
        .show(ctx, |ui| {
            ui.set_min_width(230.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.visuals_mut().override_text_color = Some(egui::Color32::from_rgb(237, 240, 238));
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(25, 32, 46))
                .corner_radius(egui::CornerRadius {
                    nw: 9,
                    ne: 9,
                    sw: 0,
                    se: 0,
                })
                .inner_margin(egui::Margin::symmetric(6, 1))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(tr("アプリについて"));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            close |= ui
                                .add_sized(
                                    [26.0, 26.0],
                                    egui::Button::new(egui::RichText::new("×").size(16.0))
                                        .frame(false),
                                )
                                .on_hover_text(tr("閉じる"))
                                .clicked();
                        });
                    });
                });
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(28, 23))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.label(WINDOW_TITLE);
                    ui.label(
                        egui::RichText::new(format!(
                            "{}: {}",
                            tr("バージョン"),
                            env!("CARGO_PKG_VERSION")
                        ))
                        .color(egui::Color32::from_rgb(169, 190, 205)),
                    );
                    ui.add_space(8.0);
                    ui.scope(|ui| {
                        ui.visuals_mut().override_text_color = None;
                        ui.visuals_mut().hyperlink_color = egui::Color32::from_rgb(119, 218, 201);
                        ui.hyperlink_to(tr("GitHubの公開アプリ"), GITHUB);
                        if ui.link(tr("Microsoft Storeの公開アプリ")).clicked() {
                            open_store(ctx, launch_store_app);
                        }
                    });
                    ui.add_space(8.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 40.0),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            close |= ui
                                .add_sized(
                                    [114.0, 40.0],
                                    egui::Button::new(tr("閉じる"))
                                        .fill(egui::Color32::from_rgb(38, 45, 42))
                                        .stroke(egui::Stroke::new(
                                            1.0_f32,
                                            egui::Color32::from_rgb(77, 88, 84),
                                        ))
                                        .corner_radius(0),
                                )
                                .clicked();
                        },
                    );
                });
        });
    if close {
        *open = false;
    }
}

fn open_store(ctx: &egui::Context, launch_app: impl FnOnce() -> bool) {
    if !launch_app() {
        ctx.open_url(egui::OpenUrl::new_tab(STORE_WEB));
    }
}

#[cfg(windows)]
fn launch_store_app() -> bool {
    use windows_sys::Win32::UI::{
        Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    };

    let uri = g600ctl::gui::single::wide("ms-windows-store://publisher/?name=nekomimiyks");
    // 指定していないシェル引数は、Windows APIの既定値（NULLまたは0）にする。
    let mut request: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    request.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    request.fMask = SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC;
    request.lpFile = uri.as_ptr();
    request.nShow = SW_SHOWNORMAL;
    unsafe { ShellExecuteExW(&mut request) != 0 }
}

#[cfg(not(windows))]
fn launch_store_app() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_opens_in_browser_only_when_native_launch_fails() {
        let ctx = egui::Context::default();
        for launch_succeeded in [false, true] {
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                open_store(ctx, || launch_succeeded);
            });
            let url = output
                .platform_output
                .commands
                .iter()
                .find_map(|command| match command {
                    egui::OutputCommand::OpenUrl(open) => Some(open.url.as_str()),
                    _ => None,
                });
            assert_eq!(url, (!launch_succeeded).then_some(STORE_WEB));
        }
    }
}
