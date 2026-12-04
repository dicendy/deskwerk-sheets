//! Software updates through `deskwerk-update` (crates/update): a signed catalog on Deskwerk's
//! own update server, a full MSI, Windows Installer. The desktop app turns the check at start on;
//! Help ▸ Check for Updates… checks now.

use crate::SheetApp;

pub(crate) struct Runtime {
    updater: deskwerk_update::Updater,
}

impl Default for Runtime {
    fn default() -> Self {
        Self { updater: deskwerk_update::Updater::new(env!("CARGO_PKG_VERSION")) }
    }
}

/// A check now (Help ▸ Check for Updates…, reports every outcome) or 3–12 s after start.
pub(crate) fn start(app: &mut SheetApp, manual: bool) {
    if manual {
        app.updates_rt.updater.check_now();
    } else {
        app.updates_rt.updater.schedule_startup_check();
    }
}

pub(crate) fn show(app: &mut SheetApp, ctx: &egui::Context) {
    // The app closes for the installation only with nothing unsaved.
    let idle = !app.session.documents().iter().any(|d| d.is_dirty());
    let lang = crate::i18n::current(ctx).code();
    if deskwerk_update::ui::show(ctx, &mut app.updates_rt.updater, lang, idle) == deskwerk_update::ui::UiAction::CloseForInstall {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

#[cfg(test)]
mod tests {
    use deskwerk_update::{Disabled, Status};

    /// A build without an update configuration never checks; Help ▸ Check for Updates… says so.
    #[test]
    fn without_a_configuration_a_check_explains_itself() {
        let mut app = crate::SheetApp::new(deskwerk_sheets_engine::Session::new(), crate::Services::default());
        super::start(&mut app, false);
        assert!(app.updates_rt.updater.next_wakeup().is_none(), "no check at start");
        assert!(!app.updates_rt.updater.wants_dialog());
        super::start(&mut app, true);
        assert!(matches!(app.updates_rt.updater.status(), Status::Disabled(Disabled::NotConfigured)));
        assert!(app.updates_rt.updater.wants_dialog(), "the manual check shows why");
    }
}
