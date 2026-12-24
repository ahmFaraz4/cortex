//! Draws every widget in a dark and a light style: target/shots/gallery-<style>.png
use egui::*;
use rc_ui::{icons, *};

fn shot(name: &str, style: &str) {
    let mut h = egui_kittest::Harness::builder().with_size([760.0, 560.0]).wgpu().build_ui({
        let style = style.to_string(); let mut first = true; let (mut on, mut txt, mut seg) = (true, String::from("Some text"), 1); let mut toast = Toasts::default();
        let mut menu = Menu::new(pos2(470.0, 150.0), vec![MenuItem::new("Cut", 1).accel("Ctrl+X"), MenuItem::new("Copy", 2).accel("Ctrl+C").enabled(false), MenuItem::Sep, MenuItem::new("Checked", 3).checked(true), MenuItem::sub("More", vec![MenuItem::new("Deep", 4)])]);
        move |ui: &mut Ui| {
            let ctx = ui.ctx().clone();
            if first { first = false; install(&ctx); set_theme(&ctx, rc_ui::Theme::by_name(&style, "cortex")); toast.show(&ctx, "Panels reset to their normal size and position"); return; }
            let t = th(&ctx); ui.painter().rect_filled(ui.max_rect(), 0.0, t.panel);
            ui.horizontal(|ui| { let _ = Btn::new("Normal").show(ui); let _ = Btn::primary("Recompile").icon(icons::RECOMPILE).show(ui); let _ = Btn::ghost("Ghost").show(ui); let _ = Btn::new("Delete").kind(Kind::Danger).show(ui); let _ = Btn::new("Disabled").enabled(false).show(ui); });
            ui.horizontal(|ui| { icon_btn(ui, icons::GEAR, false, ""); icon_btn(ui, icons::SIDEBAR, true, ""); switch(ui, &mut on, "Auto"); let mut off = false; switch(ui, &mut off, "Off"); spinner(ui, 22.0); });
            input(ui, &mut txt, "hint", 260.0); let mut e = String::new(); input(ui, &mut e, "Placeholder", 260.0);
            select(ui, "s", &mut seg, &[(1, "pdfLaTeX".into()), (2, "XeLaTeX".into())], 200.0); segmented(ui, &mut seg, &[(1, "Dark"), (2, "Light"), (3, "Windows")]);
            ui.label(RichText::new("Weight 500 äöüß — “quotes” ⋯ ✓ ✳").font(font_w(14.0, 500))); ui.label(RichText::new("Weight 700").font(font_w(14.0, 700))); ui.label(RichText::new("\\section{Mono} $x^2$").font(mono(13.5))); muted(ui, "muted small", 11.5);
            menu.show(&ctx); toast.ui(&ctx);
        }
    });
    h.run_steps(12);
    h.render().expect("render").save(rc_ui::testing::shot_dir().join(name)).unwrap();
}
#[test]
fn gallery() { shot("gallery-slate.png", "slate"); shot("gallery-stone.png", "stone"); }
/// The longest entry sets the width of the menu, so no entry may be cut off.
#[test]
fn long_menu_entries_are_complete() {
    let cut = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new())); let out = cut.clone();
    let ctx = Context::default(); install(&ctx); set_theme(&ctx, rc_ui::Theme::by_name("slate", "cortex"));
    for l in [vec![MenuItem::new("Open PDF in default viewer", 1), MenuItem::new("Cut", 2)], vec![MenuItem::new("Clean build (recompile from scratch)", 1).accel("Ctrl+Shift+B"), MenuItem::new("Cut", 2).accel("Ctrl+X")]] {
        let mut menu = Menu::new(pos2(20.0, 20.0), l); let mut last = None;
        for _ in 0..4 { let mut o = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 500.0))), ..Default::default() }, |ui| { menu.show(&ui.ctx().clone()); }); o.textures_delta.clear(); last = Some(o); }
        fn walk(s: &Shape, v: &mut Vec<String>) { match s { Shape::Vec(l) => l.iter().for_each(|s| walk(s, v)), Shape::Text(t) if t.galley.elided || t.galley.text().contains('…') => v.push(t.galley.text().into()), _ => {} } }
        let last = last.unwrap(); let texts = last.shapes.iter().filter(|s| matches!(s.shape, Shape::Text(_) | Shape::Vec(_))).count(); assert!(texts > 0, "nothing drawn");
        last.shapes.iter().for_each(|c| walk(&c.shape, &mut out.lock().unwrap()));
    }
    assert!(cut.lock().unwrap().is_empty(), "cut off: {:?}", cut.lock().unwrap());
}
