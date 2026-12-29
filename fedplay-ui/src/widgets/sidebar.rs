//! Sidebar de navegação do Fedplay

use gtk4::prelude::*;
use libadwaita as adw;

/// Sidebar do Fedplay
pub struct Sidebar {
    pub widget: adw::ToolbarView,
    pub list_box: gtk4::ListBox,
    pub search: gtk4::SearchEntry,
}

impl Sidebar {
    /// Cria uma nova sidebar
    pub fn new() -> Self {
        let list_box = gtk4::ListBox::new();
        list_box.add_css_class("fedplay-sidebar");
        list_box.add_css_class("navigation-sidebar");
        list_box.set_selection_mode(gtk4::SelectionMode::Single);

        // Header com logo
        let header_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        header_box.set_margin_start(16);
        header_box.set_margin_end(16);
        header_box.set_margin_top(16);
        header_box.set_margin_bottom(8);

        let logo_icon = crate::theme::logo();

        let logo_label = gtk4::Label::new(Some("Fedplay"));
        logo_label.add_css_class("title-2");
        logo_label.set_halign(gtk4::Align::Start);
        logo_label.set_hexpand(true);

        header_box.append(&logo_icon);
        header_box.append(&logo_label);

        let search = gtk4::SearchEntry::new();
        search.set_placeholder_text(Some(&crate::i18n::tr("Search the library")));
        search.update_property(&[gtk4::accessible::Property::Label(&crate::i18n::tr(
            "Search the library",
        ))]);
        search.set_margin_start(12);
        search.set_margin_end(12);
        search.set_margin_top(8);
        search.set_margin_bottom(16);
        let collection_label = gtk4::Label::new(Some(&crate::i18n::tr("COLLECTION")));
        collection_label.add_css_class("section-caption");
        collection_label.set_halign(gtk4::Align::Start);
        collection_label.set_margin_start(20);
        collection_label.set_margin_bottom(6);

        // Itens de navegação (ordem define o índice: 0=Músicas, 1=Artistas, etc.)
        let nav_items = [
            ("audio-x-generic-symbolic", "Músicas"),
            ("avatar-default-symbolic", "Artistas"),
            ("media-optical-symbolic", "Álbuns"),
            ("view-list-symbolic", "Listas de Reprodução"),
        ];

        for (icon_name, label) in nav_items {
            let row = gtk4::ListBoxRow::new();
            row.add_css_class("nav-item");

            let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
            row_box.set_margin_start(8);
            row_box.set_margin_end(8);
            row_box.set_margin_top(6);
            row_box.set_margin_bottom(6);

            let icon = gtk4::Image::from_icon_name(icon_name);
            icon.set_pixel_size(20);

            let label = match label {
                "Músicas" => crate::i18n::tr("All Music"),
                "Artistas" => crate::i18n::tr("Artists"),
                "Álbuns" => crate::i18n::tr("Albums"),
                _ => crate::i18n::tr("Playlists"),
            };
            let label_widget = gtk4::Label::new(Some(&label));
            label_widget.set_halign(gtk4::Align::Start);
            label_widget.set_hexpand(true);
            label_widget.add_css_class("body-medium");

            row_box.append(&icon);
            row_box.append(&label_widget);
            row.set_child(Some(&row_box));

            list_box.append(&row);
        }

        // Selecionar primeiro item por padrão
        if let Some(first_row) = list_box.row_at_index(0) {
            list_box.select_row(Some(&first_row));
        }

        let spacer = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        spacer.set_vexpand(true);
        let status = gtk4::Box::new(gtk4::Orientation::Vertical, 5);
        status.add_css_class("sound-panel");
        status.set_margin_start(12);
        status.set_margin_end(12);
        status.set_margin_bottom(12);
        let status_title = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let indicator = gtk4::Label::new(Some("●"));
        indicator.add_css_class("status-dot");
        status_title.append(&indicator);
        status_title.append(&gtk4::Label::new(Some("Fedplay Audio")));
        status.append(&status_title);
        let status_subtitle = gtk4::Label::new(Some(&crate::i18n::tr("Local library")));
        status_subtitle.add_css_class("dim-label");
        status_subtitle.add_css_class("caption");
        status_subtitle.set_halign(gtk4::Align::Start);
        status.append(&status_subtitle);

        // Montar layout vertical
        let content_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        content_box.append(&header_box);
        content_box.append(&search);
        content_box.append(&collection_label);
        content_box.append(&list_box);
        content_box.append(&spacer);
        content_box.append(&status);
        content_box.set_vexpand(true);

        // ToolbarView
        let toolbar_view = adw::ToolbarView::new();
        toolbar_view.add_css_class("sound-sidebar");
        toolbar_view.set_content(Some(&content_box));

        Self {
            widget: toolbar_view,
            list_box,
            search,
        }
    }
}
