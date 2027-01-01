//! The layout of a window that plays a video above its details.

use gtk::{gdk, glib, prelude::*};
use std::{cell::RefCell, rc::Rc, time::Duration};

/// What stays visible of the details when a video starts.
const MIN_DETAILS_HEIGHT: i32 = 180;
const HIDE_CONTROLS_AFTER: Duration = Duration::from_secs(3);

/// Fills `window` with the details, and with the video above them once it is
/// visible. In fullscreen mode, only the video is shown.
pub fn set_content(window: &gtk::Window, video: &gtk::Video, details: &impl IsA<gtk::Widget>) {
    let fullscreen = gtk::Button::from_icon_name("view-fullscreen-symbolic");
    fullscreen.set_tooltip_text(Some("Fullscreen (F11)"));
    fullscreen.set_halign(gtk::Align::End);
    fullscreen.set_valign(gtk::Align::Start);
    fullscreen.set_margin_top(12);
    fullscreen.set_margin_end(12);
    fullscreen.add_css_class("osd");

    let player = gtk::Overlay::new();
    player.set_child(Some(video));
    player.add_overlay(&fullscreen);
    video
        .bind_property("visible", &player, "visible")
        .sync_create()
        .build();

    let paned = gtk::Paned::new(gtk::Orientation::Vertical);
    paned.set_start_child(Some(&player));
    paned.set_end_child(Some(details));
    paned.set_shrink_start_child(false);
    paned.set_resize_end_child(false);
    window.set_child(Some(&paned));

    let player_paned = paned.clone();
    player.connect_map(move |_| {
        let (width, height) = (player_paned.width(), player_paned.height());
        let video_height = (width * 9 / 16).min(height - MIN_DETAILS_HEIGHT);
        player_paned.set_position(video_height);
    });

    let details = details.clone().upcast::<gtk::Widget>();
    let button = fullscreen.clone();
    window.connect_fullscreened_notify(move |window| {
        let is_fullscreen = window.is_fullscreen();
        details.set_visible(!is_fullscreen);
        button.set_icon_name(if is_fullscreen {
            "view-restore-symbolic"
        } else {
            "view-fullscreen-symbolic"
        });
    });

    add_controls(window, video, &player, &fullscreen);
}

fn add_controls(
    window: &gtk::Window,
    video: &gtk::Video,
    player: &gtk::Overlay,
    fullscreen: &gtk::Button,
) {
    let toggle = {
        let window = window.downgrade();
        let video = video.downgrade();
        move || {
            if let (Some(window), Some(video)) = (window.upgrade(), video.upgrade())
                && (window.is_fullscreen() || video.is_visible())
            {
                window.set_fullscreened(!window.is_fullscreen());
            }
        }
    };

    let button_toggle = toggle.clone();
    fullscreen.connect_clicked(move |_| button_toggle());

    let clicks = gtk::GestureClick::new();
    clicks.set_button(gdk::BUTTON_PRIMARY);
    let click_toggle = toggle.clone();
    clicks.connect_released(move |_, presses, _, _| {
        if presses == 2 {
            click_toggle();
        }
    });
    video.add_controller(clicks);

    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let key_window = window.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        let is_fullscreen = key_window
            .upgrade()
            .is_some_and(|window| window.is_fullscreen());
        if key == gdk::Key::F11 || (key == gdk::Key::Escape && is_fullscreen) {
            toggle();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    window.add_controller(keys);

    show_while_pointer_moves(player, fullscreen);
}

/// Shows the button as long as the controls of the video.
///
/// It only becomes transparent, because GTK does not send clicks to a button
/// that appears under a resting pointer.
fn show_while_pointer_moves(player: &gtk::Overlay, button: &gtk::Button) {
    let hide_timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    let button = button.downgrade();
    let show = move || {
        let Some(shown) = button.upgrade() else {
            return;
        };
        shown.set_opacity(1.0);

        if let Some(timer) = hide_timer.take() {
            timer.remove();
        }
        let button = button.clone();
        let finished_timer = Rc::clone(&hide_timer);
        let timer = glib::timeout_add_local_once(HIDE_CONTROLS_AFTER, move || {
            finished_timer.take();
            if let Some(button) = button.upgrade() {
                button.set_opacity(0.0);
            }
        });
        hide_timer.replace(Some(timer));
    };

    let shown_first = show.clone();
    player.connect_map(move |_| shown_first());

    // GTK also reports a motion without a change of position.
    let last_position = RefCell::new((0.0, 0.0));
    let motion = gtk::EventControllerMotion::new();
    let shown_on_enter = show.clone();
    motion.connect_enter(move |_, _, _| shown_on_enter());
    motion.connect_motion(move |_, x, y| {
        if last_position.replace((x, y)) != (x, y) {
            show();
        }
    });
    player.add_controller(motion);
}
