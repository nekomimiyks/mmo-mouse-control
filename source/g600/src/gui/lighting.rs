//! Read-only Windows Dynamic Lighting information for both pointer panels.
use super::{i18n::tr, theme};
use crate::mouse_backup::Mouse;
use eframe::egui::{self, Color32};

pub const SETTINGS_URI: &str = "ms-settings:personalization-lighting";

// Windows 11 build 26100, Windows.UI.SettingsAppThreshold:
// SystemSettings_Devices_DLAdvancedToggle/DisplayName (device-specific switch).
pub(super) const DEVICE_SWITCH: &str = "このデバイスで動的ライティングを使用する";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    On,
    Off,
    Unknown,
}

impl From<Option<bool>> for Reading {
    fn from(value: Option<bool>) -> Self {
        match value {
            Some(true) => Self::On,
            Some(false) => Self::Off,
            None => Self::Unknown,
        }
    }
}

impl Reading {
    fn label(self) -> &'static str {
        match self {
            Self::On => "オン",
            Self::Off => "オフ",
            Self::Unknown => "確認できません",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    // One value per physical mouse. Only a successful, empty scan means disconnected.
    pub mice: Vec<Reading>,
}

impl Default for Status {
    fn default() -> Self {
        Self { mice: vec![Reading::Unknown] }
    }
}

#[derive(Default)]
pub struct Panel {
    pub status: Status,
    requested: bool,
    failed: bool,
}

impl Panel {
    pub fn sample() -> Self {
        Self {
            status: Status { mice: vec![Reading::On] },
            ..Self::default()
        }
    }

    pub fn handle_link(&mut self, launch: impl FnOnce(&str) -> bool) {
        if std::mem::take(&mut self.requested) {
            self.failed = !launch(SETTINGS_URI);
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, model: Mouse, name: &str, muted: Color32) {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.label(theme::bold("動的ライティング"));
                match self.status.mice.as_slice() {
                    [] => Self::reading(ui, name, "未接続", muted),
                    [value] => Self::reading(ui, name, value.label(), muted),
                    _ => {}
                }
            });
            if self.status.mice.len() > 1 {
                for (i, value) in self.status.mice.iter().enumerate() {
                    Self::reading(ui, &format!("{name} #{}", i + 1), value.label(), muted);
                }
            }
            ui.label(steps(model));
            if ui.link(tr("動的ライティングの設定を開く")).clicked() {
                self.requested = true;
                ui.ctx().request_repaint();
            }
            if self.failed {
                ui.label(tr(OPEN_FAILED));
            }
        });
    }

    // Keep a mouse name and its read-only value together when the header wraps.
    fn reading(ui: &mut egui::Ui, name: &str, value: &str, muted: Color32) {
        let mut job = egui::text::LayoutJob::default();
        for part in [egui::RichText::new(format!("{name}  ")).color(muted), theme::bold(value)] {
            part.append_to(&mut job, ui.style(), egui::FontSelection::Default, egui::Align::Center);
        }
        ui.label(job);
    }
}

const OPEN_FAILED: &str = "設定を開けませんでした。Windowsの「設定」→「個人用設定」→「動的ライティング」を開いてください。";

fn steps(model: Mouse) -> String {
    let device_switch = tr(DEVICE_SWITCH);
    tr(match model {
        Mouse::G600 => "Windowsの設定画面上部で「G600」を選び、「{}」をオフにします。",
        Mouse::M908 => "Windowsの設定画面上部で対象のマウスを選び、「{}」をオフにします。",
    }).replace("{}", &device_switch)
}

/// Consume only the initial device scan. Later hotplugs update the inline panel only.
pub enum StartupNotice {
    Waiting,
    Open { g600: bool, m908: bool, failed: bool },
    Done,
}

impl StartupNotice {
    pub fn new(first_launch: bool) -> Self {
        if first_launch { Self::Waiting } else { Self::Done }
    }

    pub fn observe(&mut self, g: &Status, m: &Status) {
        if !matches!(self, Self::Waiting) { return; }
        let g600 = g.mice.contains(&Reading::On);
        let m908 = m.mice.contains(&Reading::On);
        *self = if g600 || m908 {
            Self::Open { g600, m908, failed: false }
        } else {
            Self::Done
        };
    }

    pub fn show(&mut self, ctx: &egui::Context, m908_name: &str, launch: impl FnOnce(&str) -> bool) {
        let Self::Open { g600, m908, failed } = *self else { return };
        let dialog = egui::Modal::new(egui::Id::new("first-run-lighting")).show(ctx, |ui| {
            let screen = ctx.screen_rect();
            ui.set_width(theme::s(510.0).min((screen.width() - 56.0).max(180.0)));
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.heading(tr("動的ライティングについて"));
            ui.separator();
            egui::ScrollArea::vertical().max_height((screen.height() - theme::s(150.0)).max(64.0))
                .auto_shrink([false, true]).show(ui, |ui| {
                    for (enabled, name, model, symptom) in [
                        (g600, "G600 / G600r", Mouse::G600, "PC起動時やUSB再接続後に、G7～G20などの特殊ボタンに割り当てた操作が効かなくなる場合があります。"),
                        (m908, m908_name, Mouse::M908, "PC起動時やUSB再接続後に、サイドボタンなどに割り当てた操作が効かなくなる場合があります。"),
                    ] {
                        if enabled {
                            ui.label(theme::bold(format!("{name}   {}", tr("オン"))));
                            ui.label(tr(symptom));
                            ui.label(steps(model));
                            ui.add_space(theme::s(6.0));
                        }
                    }
                    if failed { ui.colored_label(ui.visuals().error_fg_color, tr(OPEN_FAILED)); }
                });
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("設定を開く")).clicked() { Some(true) }
                else if ui.button(tr("閉じる")).clicked() { Some(false) }
                else { None }
            }).inner
        });
        match dialog.inner {
            Some(true) if !launch(SETTINGS_URI) => *self = Self::Open { g600, m908, failed: true },
            Some(_) => *self = Self::Done,
            None if dialog.should_close() => *self = Self::Done,
            None => return,
        }
        ctx.request_repaint();
    }
}
