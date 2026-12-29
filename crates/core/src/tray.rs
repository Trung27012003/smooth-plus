//! Splitting live notification icons between the bar and the overflow on each monitor.
use crate::config::{Config, StatusItem};

/// Keep the old network-in-overflow default until the user explicitly drags it onto the Dock.
pub fn status_hidden(cfg: &Config, item: StatusItem) -> bool {
    item != StatusItem::Overflow && (cfg.tray.hidden_buttons.contains(&item) || item == StatusItem::Network && cfg.tray.chevron && !cfg.tray.network_on_bar)
}

/// Commit a system-button drop. Remove the source before locating the target so left-to-right
/// and right-to-left moves use the same insertion rule. The overflow button cannot hide itself.
pub fn place_status(cfg: &mut Config, item: StatusItem, hidden: bool, target: Option<(StatusItem, bool)>) {
    if item == StatusItem::Overflow && hidden {
        return;
    }
    if target.is_some_and(|(other, _)| other == item) {
        return;
    }
    if item == StatusItem::Network {
        cfg.tray.network_on_bar = !hidden;
    }
    if hidden {
        cfg.tray.chevron = true;
        if cfg.tray.network && !cfg.tray.network_on_bar && !cfg.tray.hidden_buttons.contains(&StatusItem::Network) {
            cfg.tray.hidden_buttons.push(StatusItem::Network);
        }
    }
    cfg.tray.hidden_buttons.retain(|b| *b != item);
    let order = if hidden { &mut cfg.tray.hidden_buttons } else { &mut cfg.tray.buttons };
    if !hidden && target.is_none() {
        // A drop on empty Dock space reveals a button without unexpectedly moving its saved slot.
        return;
    }
    order.retain(|b| *b != item);
    let at = target.and_then(|(other, after)| order.iter().position(|b| *b == other).map(|i| i + usize::from(after))).unwrap_or(order.len());
    order.insert(at.min(order.len()), item);
}

/// One order across application tray icons and system buttons. Populate it from the actual
/// rendered row on the first drop; keep offline keys so reconnecting apps retain their place.
pub fn place_dock(cfg: &mut Config, key: &str, live: &[String], target: Option<(&str, bool)>) {
    let order = &mut cfg.tray.dock_order;
    for item in live.iter().map(String::as_str).chain(std::iter::once(key)) {
        if !order.iter().any(|saved| saved == item) {
            order.push(item.to_owned());
        }
    }
    if target.is_some_and(|(other, _)| other == key) {
        return;
    }
    order.retain(|saved| saved != key);
    let at = target.and_then(|(other, after)| order.iter().position(|saved| saved == other).map(|i| i + usize::from(after))).unwrap_or(order.len());
    order.insert(at.min(order.len()), key.to_owned());
}

/// New/unknown buttons keep their fallback order until explicitly moved.
pub fn dock_rank(order: &[String], key: Option<&str>) -> usize {
    key.and_then(|key| order.iter().position(|saved| saved == key)).unwrap_or(usize::MAX)
}

#[derive(Debug, Default, PartialEq)]
pub struct Icons {
    pub visible: Vec<usize>,
    pub overflow: Vec<usize>,
}

impl Icons {
    /// One index per available icon, even for programs sharing a pin key.
    pub fn arrange<'a>(cfg: &Config, icons: impl Iterator<Item = (usize, &'a str)>, capacity: usize) -> Self {
        Self::with_attention(cfg, icons, capacity, |_| false)
    }
    pub fn with_attention<'a>(cfg: &Config, icons: impl Iterator<Item = (usize, &'a str)>, capacity: usize, active: impl Fn(&str) -> bool) -> Self {
        let pins = &cfg.bar.tray_pins;
        let mut live: Vec<_> = icons.collect();
        let rank = |order: &[String], key: &str| order.iter().position(|id| id == key).unwrap_or(usize::MAX);
        live.sort_by_key(|&(_, k)| (rank(pins, k), rank(&cfg.tray.order, k)));
        let mut out = Icons::default();
        for (i, key) in live {
            if out.visible.len() < capacity && (pins.iter().any(|id| id == key) || cfg.tray.attention.iter().any(|id| id == key) && active(key)) {
                out.visible.push(i);
            } else {
                out.overflow.push(i);
            }
        }
        out
    }
}

/// Apply a drop once, on release. Keep offline apps in the saved order.
pub fn place(cfg: &mut Config, key: &str, pinned: bool, live: &[String], before: Option<&str>) {
    if before == Some(key) {
        return;
    }
    cfg.tray.attention.retain(|id| id != key);
    if cfg.bar.tray_pins.iter().any(|id| id == key) != pinned {
        cfg.bar.toggle_tray_pin(key);
    }
    let order = if pinned { &mut cfg.bar.tray_pins } else { &mut cfg.tray.order };
    if !pinned {
        for id in live {
            if !order.contains(id) {
                order.push(id.clone());
            }
        }
    }
    order.retain(|k| k != key);
    let at = before.and_then(|id| order.iter().position(|k| k == id)).unwrap_or(order.len());
    order.insert(at, key.to_owned());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_can_leave_its_legacy_hidden_slot_and_stay_visible_after_restart() {
        let mut cfg = Config::default();
        assert!(status_hidden(&cfg, StatusItem::Network));
        place_status(&mut cfg, StatusItem::Network, false, Some((StatusItem::Volume, false)));
        let cfg = Config::parse(&toml::to_string(&cfg).unwrap());
        assert!(cfg.tray.network_on_bar);
        assert!(!status_hidden(&cfg, StatusItem::Network));
        let at = cfg.tray.buttons.iter().position(|b| *b == StatusItem::Network).unwrap();
        assert_eq!(cfg.tray.buttons[at + 1], StatusItem::Volume);
    }

    #[test]
    fn hiding_volume_keeps_the_panel_reachable_and_network_occurs_only_once() {
        let mut cfg = Config::default();
        cfg.tray.chevron = false;
        place_status(&mut cfg, StatusItem::Volume, true, Some((StatusItem::Network, true)));
        assert!(cfg.tray.chevron);
        assert!(status_hidden(&cfg, StatusItem::Volume));
        assert_eq!(cfg.tray.hidden_buttons, [StatusItem::Network, StatusItem::Volume]);
        let cfg = Config::parse(&toml::to_string(&cfg).unwrap());
        assert_eq!(cfg.tray.hidden_buttons, [StatusItem::Network, StatusItem::Volume]);
    }

    #[test]
    fn every_system_button_reorders_in_both_directions_and_survives_reload() {
        for &item in StatusItem::ALL {
            for &other in StatusItem::ALL {
                if item == other {
                    continue;
                }
                for after in [false, true] {
                    let mut cfg = Config::default();
                    place_status(&mut cfg, item, false, Some((other, after)));
                    let expected = cfg.tray.buttons.clone();
                    let cfg = Config::parse(&toml::to_string(&cfg).unwrap());
                    assert_eq!(cfg.tray.buttons, expected);
                    assert_eq!(cfg.tray.buttons.len(), StatusItem::ALL.len());
                    let from = cfg.tray.buttons.iter().position(|b| *b == item).unwrap();
                    let to = cfg.tray.buttons.iter().position(|b| *b == other).unwrap();
                    assert_eq!(if after { from - 1 } else { from + 1 }, to, "{item:?} {other:?} {after}");
                }
            }
        }
    }

    #[test]
    fn hidden_icons_cannot_hide_their_own_access_button() {
        let mut cfg = Config::default();
        let before = cfg.clone();
        place_status(&mut cfg, StatusItem::Overflow, true, None);
        assert_eq!(cfg, before);
        assert!(!status_hidden(&cfg, StatusItem::Overflow));
    }

    #[test]
    fn old_arrow_position_migrates_without_overriding_explicit_order() {
        for (last, expected) in [(false, 0), (true, StatusItem::ALL.len() - 1)] {
            for buttons in ["", "\nbuttons=['bell','screenshot','task-manager','desktop']"] {
                let cfg = Config::parse(&format!("[tray]\narrow_last={last}{buttons}"));
                assert_eq!(cfg.tray.buttons[expected], StatusItem::Overflow);
            }
        }
        let cfg = Config::parse("[tray]\narrow_last=false\nbuttons=['bell','overflow','screenshot','task-manager','desktop']");
        assert_eq!(cfg.tray.buttons[1], StatusItem::Overflow);
    }

    #[test]
    fn application_and_system_icons_share_one_saved_dock_order() {
        let mut cfg = Config::default();
        let live: Vec<_> = ["status:bell", "status:screenshot", "app:tailscale:1", "app:chat:1", "status:task-manager", "status:desktop"]
            .into_iter().map(str::to_owned).collect();
        place_dock(&mut cfg, "app:tailscale:1", &live, Some(("status:bell", false)));
        assert_eq!(cfg.tray.dock_order[0], "app:tailscale:1");
        place_dock(&mut cfg, "app:chat:1", &live, Some(("status:screenshot", false)));
        let chat = dock_rank(&cfg.tray.dock_order, Some("app:chat:1"));
        let shot = dock_rank(&cfg.tray.dock_order, Some("status:screenshot"));
        assert_eq!(chat + 1, shot);
        place_dock(&mut cfg, "status:desktop", &live, Some(("app:tailscale:1", false)));
        let cfg = Config::parse(&toml::to_string(&cfg).unwrap());
        assert_eq!(&cfg.tray.dock_order[..3], ["status:desktop", "app:tailscale:1", "status:bell"]);
    }

    #[test]
    fn shared_order_keeps_offline_icons_and_ignores_drops_on_the_same_icon() {
        let mut cfg = Config::default();
        cfg.tray.dock_order = vec!["app:offline:1".into(), "status:bell".into(), "app:tailscale:1".into()];
        let live = vec!["status:bell".into(), "app:tailscale:1".into(), "app:new:1".into()];
        place_dock(&mut cfg, "app:new:1", &live, Some(("status:bell", false)));
        let before = cfg.tray.dock_order.clone();
        place_dock(&mut cfg, "app:tailscale:1", &live, Some(("app:tailscale:1", true)));
        assert_eq!(cfg.tray.dock_order, before);
        assert_eq!(cfg.tray.dock_order[0], "app:offline:1");
        assert_eq!(dock_rank(&cfg.tray.dock_order, Some("app:unknown:1")), usize::MAX);
        assert_eq!(cfg.tray.dock_order.len(), 4);
    }

    #[test]
    fn alert_icons_yield_to_pins_and_return_to_overflow() {
        let cfg = Config::parse("[bar]\ntray_pins=['fixed']\n[tray]\nattention=['mail','chat']");
        let icons = || ["mail", "chat", "fixed"].into_iter().enumerate();
        assert_eq!(Icons::with_attention(&cfg, icons(), 2, |k| k == "mail").visible, [2, 0]);
        assert_eq!(Icons::with_attention(&cfg, icons(), 1, |_| true).visible, [2]);
        assert_eq!(Icons::arrange(&cfg, icons(), 3).overflow, [0, 1]);
    }

    #[test]
    fn pins_can_overflow_and_return_on_a_wider_monitor() {
        let cfg = Config::parse("[bar]\ntray_pins=['offline','b','a','b']\n[tray]\ncolumns=200");
        assert_eq!(cfg.tray.columns, 8);
        assert_eq!(cfg.bar.tray_pins, ["offline", "b", "a"]);
        let icons = || ["a", "b", "c", "c"].into_iter().enumerate();
        assert_eq!(Icons::arrange(&cfg, icons(), 1), Icons { visible: vec![1], overflow: vec![0, 2, 3] });
        assert_eq!(Icons::arrange(&cfg, icons(), 4).visible, [1, 0]);
    }

    #[test]
    fn drag_between_areas_then_restart_with_a_different_arrival_order() {
        let mut cfg = Config::default();
        let live = ["a".into(), "b".into(), "c".into()];
        place(&mut cfg, "c", true, &[], None);
        place(&mut cfg, "b", true, &[], Some("c"));
        assert_eq!(cfg.bar.tray_pins, ["b", "c"]);
        place(&mut cfg, "b", false, &live, Some("a"));
        place(&mut cfg, "c", false, &live, Some("b"));
        place(&mut cfg, "a", false, &live, Some("b"));
        let cfg = Config::parse(&toml::to_string(&cfg).unwrap());
        assert_eq!(cfg.tray.order, ["c", "a", "b"]);
        assert_eq!(Icons::arrange(&cfg, ["b", "c", "a"].into_iter().enumerate(), 3).overflow, [1, 2, 0]);
    }
}
