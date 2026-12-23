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
