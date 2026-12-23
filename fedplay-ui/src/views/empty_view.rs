//! Empty state view

use gtk4::prelude::*;
use libadwaita as adw;

/// View de biblioteca vazia
pub struct EmptyView {
    pub widget: adw::Clamp,
    add_folder_button: gtk4::Button,
}

impl EmptyView {
    /// Cria uma nova empty view
    pub fn new() -> Self {
        let clamp = adw::Clamp::new();
        clamp.set_maximum_size(480);

        let box_ = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        box_.add_css_class("empty-state");
        box_.set_valign(gtk4::Align::Center);
        box_.set_vexpand(true);

        let icon = gtk4::DrawingArea::new();
        icon.set_content_width(136);
        icon.set_content_height(136);
        icon.set_halign(gtk4::Align::Center);
        icon.set_draw_func(|_, cr, width, height| {
            let (x, y) = (width as f64 / 2.0, height as f64 / 2.0);
            let circle = |radius: f64| {
                cr.arc(x, y, radius, 0.0, std::f64::consts::TAU);
            };
            cr.set_source_rgb(0.17, 0.17, 0.17);
            circle(62.0);
            let _ = cr.fill();
            cr.set_source_rgb(0.28, 0.33, 0.40);
            cr.set_line_width(2.0);
            circle(51.0);
            let _ = cr.stroke();
            cr.set_dash(&[3.0, 5.0], 0.0);
            circle(39.0);
            let _ = cr.stroke();
            cr.set_dash(&[], 0.0);
            cr.set_source_rgb(0.27, 0.57, 0.95);
            circle(20.0);
            let _ = cr.fill();
            cr.set_source_rgb(0.08, 0.08, 0.08);
            circle(7.0);
            let _ = cr.fill();
        });

        // Título
        let title = gtk4::Label::new(Some(&crate::i18n::tr("Your library is empty")));
        title.add_css_class("empty-title");
        title.set_margin_top(12);
        title.set_margin_bottom(6);

        // Subtítulo
        let subtitle = gtk4::Label::new(Some(&crate::i18n::tr(
            "Add music folders or MP3/M4A files to get started.",
        )));
        subtitle.add_css_class("empty-subtitle");
        subtitle.set_justify(gtk4::Justification::Center);
        subtitle.set_wrap(true);

        // Botão principal
        let add_folder_button = gtk4::Button::with_label(&crate::i18n::tr("Add Music Folder"));

        add_folder_button.set_halign(gtk4::Align::Center);
        add_folder_button.set_margin_top(16);
        add_folder_button.add_css_class("suggested-action");
        add_folder_button.add_css_class("pill");

        let drop_card = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        drop_card.add_css_class("sound-panel");
        drop_card.set_margin_top(16);
        let drag_label = gtk4::Label::new(Some(&crate::i18n::tr("Or drag files here")));
        let formats_label = gtk4::Label::new(Some("MP3 · M4A"));
        formats_label.add_css_class("caption");
        formats_label.add_css_class("dim-label");
        drop_card.append(&drag_label);
        drop_card.append(&formats_label);

        let tips_card = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        tips_card.add_css_class("sound-panel");
        tips_card.set_margin_top(12);
        let tips_icon = gtk4::Image::from_icon_name("info-symbolic");
        let tips_text = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        let tips_title = gtk4::Label::new(Some(&crate::i18n::tr("Fedplay tip")));
        tips_title.set_halign(gtk4::Align::Start);
        tips_title.add_css_class("title-4");
        let tip = gtk4::Label::new(Some(&crate::i18n::tr(
            "Import a folder to organize your music and edit metadata.",
        )));
        tip.set_wrap(true);
        tip.set_halign(gtk4::Align::Start);
        tip.add_css_class("dim-label");
        tips_text.append(&tips_title);
        tips_text.append(&tip);
        tips_card.append(&tips_icon);
        tips_card.append(&tips_text);

        box_.append(&icon);
        box_.append(&title);
        box_.append(&subtitle);
        box_.append(&add_folder_button);
        box_.append(&drop_card);
        box_.append(&tips_card);

        clamp.set_child(Some(&box_));

        Self {
            widget: clamp,
            add_folder_button,
        }
    }

    pub fn connect_add_folder<F>(&self, callback: F)
    where
        F: Fn() + 'static,
    {
        self.add_folder_button.connect_clicked(move |_| callback());
    }
}
