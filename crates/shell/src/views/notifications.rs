//! The notification centre, separate from the clock's calendar.
use super::home;
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use std::rc::Rc;

fn total(st: &State) -> f32 {
    if st.cfg.context.presentation {
        42.0
    } else if st.notes.is_empty() {
        58.0
    } else {
        st.notes.len() as f32 * 62.0 + 34.0
    }
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    (404.0_f32.min(ctx.w - 16.0), (total(st) + 76.0).min(686.0).min(ctx.h - 100.0))
}

pub fn draw(ui: &mut Ui) {
    let mut a = ui.p.area().inset(18.0, 16.0);
    let mut head = a.cut_top(44.0);
    let settings = head.cut_right(34.0).center(32.0, 32.0);
    ui.icon_button(settings, g::SETTINGS, tr("Notification settings"), Act::Url("ms-settings:notifications".into()));
    let quiet = ui.st.cfg.alerts.do_not_disturb;
    let b = head.cut_right(34.0).center(32.0, 32.0);
    let button = ui.icon_button(b, if quiet { g::MOON } else { g::BELL }, tr("Quiet"), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true)));
    button.role = Role::Toggle(quiet);
    button.tip = Some(tr("Quiet").into());
    ui.text(tr("Notifications"), head, 15.0, 600, ui.c.text);
    ui.out.body = Some((a, total(ui.st)));
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let a = ui.p.area();
    if st.cfg.context.presentation {
        ui.center(tr("Presentation mode"), a, 13.0, 500, ui.c.dim);
    } else if st.notes_denied && st.notes.is_empty() {
        ui.button(a.inset(0.0, 10.0), None, tr("Allow access in Windows settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
    } else if st.notes.is_empty() {
        ui.center(tr("No notifications"), a, 13.0, 400, ui.c.dim);
    } else {
        home::notifications(ui, a);
    }
}
