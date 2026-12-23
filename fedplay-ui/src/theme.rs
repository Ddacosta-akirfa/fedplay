//! Aplica os tokens da referência quando o tema escuro está ativo.
use gtk4::prelude::*;

pub fn attach(widget: &impl IsA<gtk4::Widget>) {
    let style = libadwaita::StyleManager::default();
    let widget = widget.as_ref();
    if style.is_dark() {
        widget.add_css_class("sound-dark");
    }
    let weak = widget.downgrade();
    style.connect_dark_notify(move |style| {
        if let Some(widget) = weak.upgrade() {
            if style.is_dark() {
                widget.add_css_class("sound-dark");
            } else {
                widget.remove_css_class("sound-dark");
            }
        }
    });
}

/// Marca gráfica do leitor.
pub fn logo() -> gtk4::DrawingArea {
    let area = gtk4::DrawingArea::new();
    area.set_content_width(32);
    area.set_content_height(32);
    area.set_draw_func(|_, cr, _, _| {
        cr.set_source_rgb(0.27, 0.57, 0.95);
        cr.arc(16.0, 16.0, 15.0, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();
        cr.set_source_rgb(0.02, 0.13, 0.26);
        cr.set_line_width(2.5);
        cr.set_line_cap(gtk4::cairo::LineCap::Round);
        for (x, height) in [
            (8.0, 7.0),
            (12.0, 15.0),
            (16.0, 20.0),
            (20.0, 12.0),
            (24.0, 6.0),
        ] {
            cr.move_to(x, 16.0 - height / 2.0);
            cr.line_to(x, 16.0 + height / 2.0);
            let _ = cr.stroke();
        }
    });
    area
}
