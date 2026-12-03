use eframe::egui;

pub(super) fn accent() -> egui::Color32 {
    egui::Color32::from_rgb(174, 105, 255)
}

pub(super) fn apply(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.spacing.item_spacing = egui::vec2(12.0, 10.0);
    style.visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(24, 22, 31);
    style.visuals.panel_fill = egui::Color32::from_rgb(15, 14, 20);
    style.visuals.window_fill = egui::Color32::from_rgb(22, 20, 29);
    ctx.set_style(style);
}
