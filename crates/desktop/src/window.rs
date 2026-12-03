//! The window skeleton on craft-ui: the standard layout's panels, each saying that it is empty.
//! craft-ui installs its theme and fonts; editor, shell, variables and Python come in Phase 2.

use std::process::ExitCode;

use craft_behavior::placement::Defaults;
use craft_ui::runtime::env::RootEnv;
use craft_ui::runtime::frame::FrameInput;
use craft_ui::shell::app::{AppSpec, ShellApp};
use egui::Ui;
use thonny_app::{Layout, PanelId, Region, Settings, tr};

const APP_ID: &str = "org.thonny.rs";

struct Skeleton {
    settings: Settings,
    layout: Layout,
}

impl Skeleton {
    fn new() -> Self {
        let settings = Settings::default();
        let layout = Layout::new(&settings, false, false, false);
        Self { settings, layout }
    }

    fn panel(&self, ui: &mut Ui, panel: PanelId) {
        ui.group(|ui| {
            ui.set_min_width(ui.available_width());
            ui.strong(tr(self.settings.language, panel.title()));
            ui.label(tr(self.settings.language, "Not available yet"));
        });
    }
}

impl ShellApp for Skeleton {
    fn frame_input(&mut self) -> FrameInput {
        FrameInput::new(RootEnv::new())
    }

    fn ui(&mut self, ui: &mut Ui) {
        ui.columns(2, |columns| {
            let [main, side] = columns else { return };
            for region in [Region::Center, Region::Bottom] {
                for panel in self.layout.in_region(region) {
                    self.panel(main, panel);
                }
            }
            for region in [Region::RightTop, Region::RightBottom] {
                for panel in self.layout.in_region(region) {
                    self.panel(side, panel);
                }
            }
        });
    }
}

pub fn run() -> ExitCode {
    let spec = AppSpec::new(APP_ID, "Thonny (pre-alpha)", Defaults::new([1100.0, 750.0], [700.0, 480.0]));
    match craft_ui::shell::app::run(spec, |_| Skeleton::new()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("the window could not be opened: {error}");
            ExitCode::FAILURE
        }
    }
}
