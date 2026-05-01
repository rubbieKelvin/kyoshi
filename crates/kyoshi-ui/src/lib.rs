use kyoshi_core::prelude::RenderState;

pub struct KyoshiApp {
    /// Placeholder `kyoshi_core::RenderState` until the viewport runs the real `wgpu` path.
    _render: RenderState,
}

impl KyoshiApp {
    /// Construct the shared app. `_cc` is the eframe creation context;
    /// later phases will use it to grab the wgpu device for `RenderState`.
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        return Self {
            _render: RenderState::new(),
        };
    }
}

impl eframe::App for KyoshiApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // The provided `ui` has no margin/background, so wrap our content in
        // a central-panel `egui::Frame` for sensible default padding + theme.
        egui::Frame::central_panel(ui.style()).show(ui, |ui| {
            ui.heading("Kyoshi Engine");
        });
    }
}
