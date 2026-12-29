//! Calendar, agenda and notification centre, independent of the tabs in Home.
use super::home;
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::{long_date, tr};
use std::rc::Rc;

fn calendar_height(st: &State) -> f32 {
    112.0 + home::weeks(st, st.calendar_month) as f32 * 40.0 + home::agenda_height(st)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    (404.0_f32.min(ctx.w - 16.0), (calendar_height(st) + 76.0).min(686.0).min(ctx.h - 100.0))
}

pub fn draw(ui: &mut Ui) {
    let mut a = ui.p.area().inset(18.0, 16.0);
    let mut head = a.cut_top(44.0);
    let quiet = ui.st.cfg.alerts.do_not_disturb;
    let b = head.cut_right(34.0).center(32.0, 32.0);
    let s = ui.icon_button(b, if quiet { g::MOON } else { g::BELL }, tr("Quiet"), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true)));
    s.role = Role::Toggle(quiet);
    s.tip = Some(tr("Quiet").into());
    ui.text(&long_date(ui.st.today()), head, 15.0, 600, ui.c.text);
    ui.out.body = Some((a, calendar_height(ui.st)));
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    home::calendar(ui, ui.p.area(), st.calendar_month);
}
