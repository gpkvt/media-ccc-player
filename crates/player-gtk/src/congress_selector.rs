//! The list of congresses, with a heading for every year.

use gtk::{gio, glib, prelude::*};
use player_core::ConferenceSummary;
use std::cell::Ref;

/// Lists `conferences`, which are sorted by year, without selecting one.
pub fn show(selector: &gtk::DropDown, conferences: &[ConferenceSummary]) {
    if selector.header_factory().is_none() {
        selector.set_factory(Some(&button_factory()));
        selector.set_list_factory(Some(&list_factory(selector)));
        selector.set_header_factory(Some(&header_factory()));
    }

    // Each part of a flattened list is a section, which gets a heading.
    let years = gio::ListStore::new::<gio::ListStore>();
    for year in conferences.chunk_by(|left, right| left.year() == right.year()) {
        let section = gio::ListStore::new::<glib::BoxedAnyObject>();
        for conference in year {
            section.append(&glib::BoxedAnyObject::new(conference.clone()));
        }
        years.append(&section);
    }
    selector.set_model(Some(&gtk::FlattenListModel::new(Some(years))));
    selector.set_selected(gtk::INVALID_LIST_POSITION);
}

fn with_conference(item: Option<glib::Object>, apply: impl FnOnce(&ConferenceSummary)) {
    if let Some(item) = item.and_downcast::<glib::BoxedAnyObject>() {
        let conference: Ref<ConferenceSummary> = item.borrow();
        apply(&conference);
    }
}

fn label() -> gtk::Label {
    gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build()
}

/// The closed list shows no heading, so the year is part of the text.
fn button_factory() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
            item.set_child(Some(&label()));
        }
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        if let Some(label) = item.child().and_downcast::<gtk::Label>() {
            with_conference(item.item(), |conference| {
                label.set_text(&conference.display_label());
            });
        }
    });
    factory
}

fn list_factory(selector: &gtk::DropDown) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    let selector = selector.downgrade();
    factory.connect_setup(move |_, item| {
        let (Some(item), Some(selector)) =
            (item.downcast_ref::<gtk::ListItem>(), selector.upgrade())
        else {
            return;
        };
        let check = gtk::Image::from_icon_name("object-select-symbolic");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.append(&label());
        row.append(&check);
        item.set_child(Some(&row));

        gtk::ClosureExpression::new::<f64>(
            [
                item.property_expression("item"),
                selector.property_expression("selected-item"),
            ],
            glib::closure!(|_: Option<glib::Object>,
                            item: Option<glib::Object>,
                            selected: Option<glib::Object>| {
                if item == selected { 1.0 } else { 0.0 }
            }),
        )
        .bind(&check, "opacity", None::<&glib::Object>);
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let label = item.child().and_then(|row| row.first_child());
        if let Some(label) = label.and_downcast::<gtk::Label>() {
            with_conference(item.item(), |conference| {
                label.set_text(conference.display_title());
            });
        }
    });
    factory
}

fn header_factory() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, header| {
        if let Some(header) = header.downcast_ref::<gtk::ListHeader>() {
            let label = label();
            label.add_css_class("heading");
            header.set_child(Some(&label));
        }
    });
    factory.connect_bind(|_, header| {
        let Some(header) = header.downcast_ref::<gtk::ListHeader>() else {
            return;
        };
        if let Some(label) = header.child().and_downcast::<gtk::Label>() {
            with_conference(header.item(), |conference| {
                let year = conference.year().map(|year| year.to_string());
                label.set_text(year.as_deref().unwrap_or("Other"));
            });
        }
    });
    factory
}
