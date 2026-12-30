// Store ownership belongs to the platform account, never to a pilot save.
// Desktop and Steam include the game. On phones only an SDK entitlement
// can open paid content. A network failure is not evidence of revocation.
use crate::campaign::{Career, Choice, Layout, Menu};

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "ios")]
mod ios;

pub const TRIAL: u8 = 3;
const STORE: &str = "Full game";

pub(crate) struct Store {
    pub full: bool,
    busy: bool,
    price: Option<String>,
    request_price: bool,
    pending: i32,
    message: &'static str,
    back: &'static str,
    #[cfg(any(target_os = "android", target_os = "ios"))]
    last: Option<std::time::Instant>,
}
impl Default for Store {
    fn default() -> Self {
        Self {
            full: !crate::MOBILE,
            busy: false,
            price: None,
            request_price: false,
            pending: if crate::MOBILE { 3 } else { 0 },
            message: "",
            back: "front",
            #[cfg(any(target_os = "android", target_os = "ios"))]
            last: None,
        }
    }
}

impl Career {
    pub(crate) fn ceiling(&self) -> u8 {
        if self.store.full {
            10
        } else {
            TRIAL
        }
    }
    pub(crate) fn open_tier(&self) -> u8 {
        self.profile.tier().min(self.ceiling())
    }
    pub(crate) fn offer_game(&mut self, back: &'static str) {
        self.store.back = back;
        self.store.price = None;
        self.store.request_price = !self.store.full;
        self.store.message = "";
        self.show_store()
    }
    fn show_store(&mut self) {
        let s = &self.store;
        let mut menu = Menu::new(STORE)
            .back(s.back)
            .subtitle(if s.full {
                "All tiers included"
            } else {
                "FREE  /  3 tiers  +  9 puzzles"
            })
            .info(if s.busy {
                "Waiting for the store..."
            } else if !s.message.is_empty() {
                s.message
            } else if s.full {
                "Your progress stays on this device."
            } else {
                "10 tiers and 30 puzzles as you progress."
            });
        menu.layout = Layout::FullGame { owned: s.full };
        let buy = [903., 489., 544., 86.];
        let restore = [792., 579., 322., 70.];
        let back = [1074., 579., 202., 70.];
        if !s.full {
            let title = s.price.as_ref().map_or_else(
                || "View price and unlock".to_owned(),
                |price| format!("Unlock for {price}"),
            );
            menu.panel(Choice::new(title, "store:buy").disabled(s.busy), buy);
        }
        menu.panel(
            Choice::new("Restore purchases", "store:restore").disabled(s.busy),
            if s.full {
                [903., 579., 544., 70.]
            } else {
                restore
            },
        );
        menu.panel(
            Choice::new(if s.full { "Continue" } else { "Back" }, s.back),
            if s.full { buy } else { back },
        );
        self.show(menu);
        if self.store.busy || self.store.full {
            self.focus = self.menu.as_ref().unwrap().items.len() - 1;
        }
    }
    pub(crate) fn store_action(&mut self, action: &str) {
        if action == "store:settings" {
            self.offer_game("controls");
            return;
        }
        if action == "store:lift" {
            self.offer_game("home");
            return;
        }
        if action == "store:front" {
            self.offer_game("front");
            return;
        }
        if self.store.busy || !self.menu.as_ref().is_some_and(|m| m.title == STORE) {
            return;
        }
        self.store.pending = match action {
            "store:buy" if !self.store.full => 1,
            "store:restore" => 2,
            _ => return,
        };
        self.store.busy = true;
        self.show_store();
    }

    #[cfg(any(test, target_os = "android", target_os = "ios"))]
    fn store_result(&mut self, status: i32) {
        if status == 0 {
            return;
        }
        let s = &mut self.store;
        let before = (s.full, s.busy, s.message);
        s.busy = status == 3;
        s.message = match status {
            1 => {
                s.full = false;
                ""
            }
            2 => {
                s.full = true;
                "Your full game is ready."
            }
            3 => "",
            4 => "Store unavailable. Check your connection.",
            5 => "Purchase cancelled.",
            7 => {
                s.full = false;
                "No purchase found on this account."
            }
            _ => "Store request failed. Please retry.",
        };
        if before == (s.full, s.busy, s.message) {
            return;
        }
        let changed = before.0 != s.full;
        if let Some(m) = &self.menu {
            if m.title == STORE {
                self.show_store()
            } else if changed {
                match m.title.as_str() {
                    "Tetrilaunch" => self.front(),
                    "Tier hub" => self.home(),
                    "Settings and controls" => self.action("controls"),
                    _ => {}
                }
            }
        }
    }

    // The font atlas is ASCII. Never silently drop a currency symbol or
    // a digit. Unsupported formats use the native localized confirmation.
    #[cfg(any(test, target_os = "android", target_os = "ios"))]
    fn update_price(&mut self, formatted: &str) {
        let mut text = String::new();
        for c in formatted.trim().chars() {
            match c {
                '€' => text.push_str("EUR"),
                '£' => text.push_str("GBP"),
                '\u{a0}' | '\u{202f}' => text.push(' '),
                _ => text.push(c),
            }
        }
        let valid = text.len() <= 22
            && text.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
            && text.bytes().any(|b| b.is_ascii_digit());
        let next = valid.then_some(text);
        if next != self.store.price {
            self.store.price = next;
            self.show_store();
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(crate) fn refresh_store(&mut self) {
        if !self.store.busy && self.store.pending == 0 {
            self.store.request_price = !self.store.full;
            self.store.pending = 3
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(crate) fn poll_store(&mut self, el: &winit::event_loop::ActiveEventLoop) {
        let s = &mut self.store;
        if s.pending == 0 && s.last.is_some_and(|t| t.elapsed().as_millis() < 250) {
            return;
        }
        s.last = Some(std::time::Instant::now());
        let action = std::mem::take(&mut s.pending);
        #[cfg(target_os = "android")]
        let status = android::poll(el, action);
        #[cfg(target_os = "ios")]
        let status = ios::poll(el, action);
        self.store_result(status);
        // Quoting never starts checkout or blocks restoring an existing purchase.
        if !self.store.full
            && self
                .menu
                .as_ref()
                .is_some_and(|m| matches!(m.layout, Layout::FullGame { .. }))
        {
            let request = std::mem::take(&mut self.store.request_price);
            #[cfg(target_os = "android")]
            let quote = android::price(el, request);
            #[cfg(target_os = "ios")]
            let quote = ios::price(request);
            self.update_price(&quote);
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn trial() -> Career {
        let mut c = Career::default();
        c.store.full = false;
        c.profile.mark = 2;
        c.profile.licence = 10;
        c.tier = 3;
        c.home();
        c
    }
    #[test]
    fn quoting_is_not_a_purchase_and_keeps_restore_focused() {
        let mut c = trial();
        c.offer_game("front");
        c.focus = 1;
        c.update_price("HK$ 22.00");
        assert_eq!(c.focus, 1);
        assert_eq!(
            c.menu.as_ref().unwrap().items[0].label,
            "Unlock for HK$ 22.00"
        );
        c.update_price("2,99\u{a0}€");
        assert_eq!(
            c.menu.as_ref().unwrap().items[0].label,
            "Unlock for 2,99 EUR"
        );
        for price in ["", "₹199", "£", "not a price", "USD 123456789012345678901"] {
            c.update_price(price);
            assert_eq!(
                c.menu.as_ref().unwrap().items[0].label,
                "View price and unlock"
            );
        }
        assert!(!c.store.full && !c.store.busy && c.store.request_price);
        assert_eq!(c.store.pending, 0);
        c.store_result(2);
        assert!(c
            .menu
            .as_ref()
            .unwrap()
            .items
            .iter()
            .all(|i| i.action != "store:buy"));
    }
    #[test]
    fn trial_preserves_win_until_confirmed_entitlement() {
        let mut c = trial();
        c.profile.tier_run_done = true;
        c.action("run:claim");
        assert_eq!(c.menu.as_ref().unwrap().title, STORE);
        assert_eq!(c.profile.mark, 2);
        c.action("store:buy");
        assert_eq!(std::mem::take(&mut c.store.pending), 1);
        c.action("store:buy");
        c.action("store:restore");
        assert_eq!(c.store.pending, 0);
        for code in [3, 5, 4, 6, 7, 1] {
            c.store_result(code);
            assert!(c.profile.ready());
            assert!(!c.store.full);
        }
        c.action("store:restore");
        assert_eq!(std::mem::take(&mut c.store.pending), 2);
        c.store_result(2);
        assert!(c.store.full);
        c.action("home");
        c.action("run:claim");
        assert_eq!(c.profile.mark, 3);
        assert_eq!(c.open_tier(), 4);
        c.store_result(6);
        assert_eq!(c.open_tier(), 4);
        c.store_result(1);
        assert_eq!(c.open_tier(), 3);
        assert_eq!(c.profile.mark, 3);
    }
    #[test]
    fn waiting_for_the_store_preserves_a_paid_lift_ride() {
        let mut c = trial();
        c.profile.mark = 4;
        c.profile.celebrated_mark = Some(3);
        c.home();
        assert_eq!(c.tier, 3);
        assert_eq!(c.profile.celebrated_mark, Some(3));
        c.store_result(2);
        assert_eq!(c.tier, 5);
        assert_eq!(c.profile.celebrated_mark, Some(4));
    }
    #[test]
    fn locked_sets_and_sandbox_cannot_bypass_the_trial() {
        let mut c = trial();
        c.profile.mark = 9;
        c.action("floor:4");
        assert_eq!(c.menu.as_ref().unwrap().title, STORE);
        c.action("mission:set:3");
        assert!(!c
            .menu
            .as_ref()
            .unwrap()
            .items
            .iter()
            .any(|a| a.action == "mission:set:4"));
        c.action("mission:set:4");
        assert_eq!(c.menu.as_ref().unwrap().title, "Tier hub");
        c.tier_s = true;
        c.action("mission:sandbox");
        c.action("mission:set-tier:4");
        assert_eq!(c.menu.as_ref().unwrap().title, STORE);
        c.tier = 4;
        c.action("run:deep");
        assert!(c.bay.is_none());
        assert_eq!(c.menu.as_ref().unwrap().title, STORE);
    }
    #[test]
    fn every_promotion_adds_exactly_three_puzzles_and_no_stamps_are_required() {
        let mut c = Career::default();
        c.action("skip");
        assert!(c.store.full);
        for tier in 1..=10 {
            c.action(&format!("mission:set:{}", tier + 1));
            assert_eq!(c.menu.as_ref().unwrap().title, "Tier hub");
            for n in 1..=tier {
                c.action(&format!("mission:set:{n}"));
                let m = c.menu.as_ref().unwrap();
                assert_eq!(
                    m.items
                        .iter()
                        .filter(|a| a.action.starts_with("mission:ticket:"))
                        .count(),
                    3
                );
                assert_eq!(
                    m.items
                        .iter()
                        .any(|a| a.action == format!("mission:set:{}", n + 1)),
                    n < tier
                );
            }
            c.profile.tier_run_done = true;
            c.action("run:claim");
            assert_eq!(c.profile.mark, tier);
            assert!(c.profile.claimed_contracts.is_empty());
        }
    }
}
