//! Shows in a list how far each entry was watched.

use crate::history::WatchHistory;
use gtk::prelude::*;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// Selected rows have the same colour as the filled part of a bar.
const STYLE: &str = "
    row:selected progressbar > trough {
        background: alpha(@theme_selected_fg_color, 0.3);
        border-color: transparent;
    }
    row:selected progressbar > trough > progress {
        background: @theme_selected_fg_color;
        border-color: @theme_selected_fg_color;
    }
";

pub fn load_style(display: &gtk::gdk::Display) {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(STYLE);
    gtk::style_context_add_provider_for_display(
        display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// The progress bars of one list, kept up to date during playback.
pub struct ProgressBars {
    history: Rc<WatchHistory>,
    bars: RefCell<HashMap<String, gtk::ProgressBar>>,
}

impl ProgressBars {
    pub fn new(history: &Rc<WatchHistory>) -> Rc<Self> {
        let progress = Rc::new(Self {
            history: Rc::clone(history),
            bars: RefCell::default(),
        });

        let changed = Rc::downgrade(&progress);
        history.connect_changed(move |guid| {
            if let Some(progress) = changed.upgrade()
                && let Some(bar) = progress.bars.borrow().get(guid)
            {
                progress.update(guid, bar);
            }
        });

        progress
    }

    /// Creates the bar for one entry. It is hidden unless the entry is in progress.
    pub fn add(&self, guid: &str) -> gtk::ProgressBar {
        let bar = gtk::ProgressBar::new();
        bar.update_property(&[gtk::accessible::Property::Label("Watched")]);
        self.update(guid, &bar);
        self.bars.borrow_mut().insert(guid.to_owned(), bar.clone());
        bar
    }

    /// Forgets all bars. Call this before filling the list again.
    pub fn clear(&self) {
        self.bars.borrow_mut().clear();
    }

    fn update(&self, guid: &str, bar: &gtk::ProgressBar) {
        let fraction = self.history.fraction(guid);
        bar.set_visible(fraction.is_some());
        bar.set_fraction(fraction.unwrap_or(0.0));
    }
}
