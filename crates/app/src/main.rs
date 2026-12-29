#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod days;
#[cfg(feature = "drive")]
mod drive;
mod hub;
mod keep;
mod renew;
mod saved;
mod shelf;
mod theme;
mod tones;
mod ui;
mod work;

use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, point, px, size};
use gpui_component::Root;
use shelf::{Shelf, shelf};
use ui::window::Main;

fn main() {
    gpui_platform::application().with_assets(assets::Assets).run(move |cx: &mut App| {
        gpui_component::init(cx);
        assets::load_fonts(cx);
        Shelf::install(cx);
        renew::Renew::install(cx);
        hub::Hub::install(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        open(cx);
    });
}

fn open(cx: &mut App) {
    let saved = shelf(cx).read(cx).saved.clone();
    let hidden = std::env::var_os("VIBESERT_DRIVE").is_some();
    let middle = Bounds::centered(None, size(px(1240.), px(820.)), cx);
    let old = saved.place.map(|[x, y, wide, high]| Bounds::new(point(px(x), px(y)), size(px(wide), px(high))));
    let bounds = old.filter(|old| cx.displays().iter().any(|display| display.bounds().contains(&old.center()))).unwrap_or(middle);
    let options = WindowOptions {
        window_bounds: Some(if saved.full { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) }),
        window_min_size: Some(size(px(860.), px(540.))),
        titlebar: Some(TitlebarOptions { title: Some("Vibesert".into()), appears_transparent: true, traffic_light_position: None }),
        show: !hidden,
        focus: !hidden,
        ..Default::default()
    };
    let opened = cx.open_window(options, move |window, cx| {
        theme::apply(window, cx);
        let main = cx.new(|cx| Main::new(window, cx));
        let kept = main.downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            let full = window.is_maximized();
            let place = window.bounds();
            shelf(cx).update(cx, |shelf, _| {
                shelf.saved.full = full;
                if !full {
                    let part = [place.origin.x, place.origin.y, place.size.width, place.size.height];
                    shelf.saved.place = Some(part.map(|part| part.as_f32()));
                }
                shelf.saved.store();
            });
            kept.update(cx, |main, cx| main.may_close(cx)).unwrap_or(true)
        });
        #[cfg(feature = "drive")]
        drive::start(window.window_handle(), main.clone(), cx);
        cx.new(|cx| Root::new(main, window, cx))
    });
    cx.spawn(async move |_| {
        if let Err(error) = opened.await {
            eprintln!("{error:#}");
        }
    })
    .detach();
}
