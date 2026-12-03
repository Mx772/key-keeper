//! Trade offers sent by the browser extension, and filling the cart from one.

use jiff::civil::Date;
use serde::Deserialize;
use uuid::Uuid;

use crate::links;
use crate::model::{GameKey, KeyStatus, Platform, ReceivedItem, Trade, TradeSite, TradeStatus};
use crate::query::name_identity;
use crate::repo::Repo;

#[derive(Clone, Debug, Deserialize)]
pub struct OfferGame {
    pub name: String,
    #[serde(default)]
    pub app_id: Option<u32>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Offer {
    pub url: String,
    pub partner_url: String,
    /// What I give.
    pub give: Vec<OfferGame>,
    /// What I receive.
    pub get: Vec<OfferGame>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OfferError {
    #[error("That doesn't look like a Lestrade's offer")]
    Invalid,
    #[error("This trade is already in KeyKeeper")]
    Known,
    #[error("The cart has another trade in it. Send it or clear the cart first")]
    CartBusy,
    #[error("No key to trade for any of these games")]
    NoKeys,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferLoaded {
    pub key_ids: Vec<Uuid>,
    /// Games I give that I have no tradeable key for.
    pub missing: Vec<String>,
}

impl Offer {
    pub fn parse(json: &[u8]) -> Result<Offer, OfferError> {
        let offer: Offer = serde_json::from_slice(json).map_err(|_| OfferError::Invalid)?;
        let ours = |url: &str| links::host(url).as_deref() == Some("lestrades.com");
        if ours(&offer.url) && ours(&offer.partner_url) {
            Ok(offer)
        } else {
            Err(OfferError::Invalid)
        }
    }
}

impl OfferGame {
    /// By app id; by name only when either side has no app id.
    fn matches(&self, k: &GameKey) -> bool {
        match (self.app_id, k.steam_app_id) {
            (Some(_), _) if k.platform != Platform::Steam => false,
            (Some(a), Some(b)) => a == b,
            _ => name_identity(&self.name) == name_identity(&k.game_name),
        }
    }
}

impl Repo {
    /// The best key to give for `game`: Available before Unknown, then still redeemable, then
    /// the one that expires first.
    fn key_for(&self, game: &OfferGame, taken: &[Uuid], today: Date) -> Option<Uuid> {
        self.keys()
            .iter()
            .filter(|k| k.status.can_trade() && !taken.contains(&k.id) && game.matches(k))
            .min_by_key(|k| {
                let deadline = k.redemption_deadline.unwrap_or(Date::MAX);
                (k.status != KeyStatus::Available, deadline < today, deadline)
            })
            .map(|k| k.id)
    }

    /// Fill the empty cart from `offer`: a key for each game I give, the partner, the link and
    /// what I receive. One undo step.
    pub fn load_offer(&mut self, offer: &Offer, today: Date) -> Result<OfferLoaded, OfferError> {
        let same = |u: &str| u.trim_end_matches('/') == offer.url.trim_end_matches('/');
        // A cart whose keys were all deleted is replaced.
        let stale: Vec<Uuid> = match self.cart_len() {
            0 => self.cart().map(|t| t.id).into_iter().collect(),
            _ => Vec::new(),
        };
        if self.trades().iter().any(|t| {
            t.status != TradeStatus::Cancelled
                && !stale.contains(&t.id)
                && t.trade_url.as_deref().is_some_and(same)
        }) {
            return Err(OfferError::Known);
        }
        if self.cart_len() > 0 {
            return Err(OfferError::CartBusy);
        }
        let mut key_ids = Vec::new();
        let mut missing = Vec::new();
        for g in &offer.give {
            match self.key_for(g, &key_ids, today) {
                Some(id) => key_ids.push(id),
                None => missing.push(g.name.clone()),
            }
        }
        if key_ids.is_empty() {
            return Err(OfferError::NoKeys);
        }
        let mut cart = Trade {
            site: TradeSite::Lestrades,
            partner_name: links::profile_name(&offer.partner_url).unwrap_or_default(),
            partner_profile_url: Some(offer.partner_url.clone()),
            trade_url: Some(offer.url.clone()),
            received: offer
                .get
                .iter()
                .map(|g| ReceivedItem {
                    game_name: g.name.clone(),
                    key: None,
                    platform: Platform::Steam,
                })
                .collect(),
            ..Trade::new()
        };
        if !missing.is_empty() {
            cart.notes = format!("No key found for: {}", missing.join(", "));
        }
        let keys = self.reserve(&mut cart, &key_ids);
        self.apply_changes("Load offer", keys, vec![cart], &stale);
        Ok(OfferLoaded { key_ids, missing })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::VaultData;
    use jiff::civil::date;

    fn offer() -> Offer {
        Offer::parse(
            r#"{"url":"https://lestrades.com/offer/620594/",
                "partner_url":"https://lestrades.com/@revcat/",
                "give":[{"name":"PlateUp!","app_id":1599600},
                        {"name":"Please, Don’t Touch Anything","app_id":354240},
                        {"name":"Planet of the Eyes","app_id":350970}],
                "get":[{"name":"Ori: The Collection","app_id":1857080}]}"#
                .as_bytes(),
        )
        .unwrap()
    }

    fn key(name: &str, app: Option<u32>, f: impl FnOnce(&mut GameKey)) -> GameKey {
        let mut k = GameKey::new(name, "AAAAA-BBBBB-CCCCC");
        k.steam_app_id = app;
        f(&mut k);
        k
    }

    #[test]
    fn fills_the_cart_with_the_best_keys() {
        let today = date(2026, 12, 3);
        let plate = |f: fn(&mut GameKey)| key("PlateUp!", Some(1599600), f);
        let mut r = Repo::new(VaultData::default());
        let ids = r.add_keys(
            vec![
                plate(|k| k.status = KeyStatus::Unknown),
                plate(|k| k.redemption_deadline = Some(date(2026, 1, 1))),
                plate(|_| {}),
                plate(|k| k.redemption_deadline = Some(date(2027, 1, 1))),
                plate(|k| k.status = KeyStatus::Traded),
                key("please dont touch anything", None, |k| {
                    k.platform = Platform::Gog
                }),
                key("please dont touch anything", None, |_| {}),
                key("Planet of the Eyes", Some(1), |_| {}),
            ],
            "seed",
        );
        let done = r.load_offer(&offer(), today).unwrap();
        assert_eq!(done.key_ids, [ids[3], ids[6]]);
        assert_eq!(done.missing, ["Planet of the Eyes"]);
        let cart = r.cart().unwrap().clone();
        assert_eq!(cart.partner_name, "revcat");
        assert_eq!(cart.notes, "No key found for: Planet of the Eyes");
        assert_eq!(r.key(ids[3]).unwrap().status, KeyStatus::Reserved);
        // Survives the cart's text box, colon and all.
        let text = crate::trade::received_text(&cart.received);
        assert_eq!(crate::trade::parse_received(&text), cart.received);

        assert_eq!(r.load_offer(&offer(), today), Err(OfferError::Known));
        let mut other = offer();
        other.url = "https://lestrades.com/offer/2/".into();
        assert_eq!(r.load_offer(&other, today), Err(OfferError::CartBusy));

        r.undo();
        assert!(r.cart().is_none());
        assert_eq!(r.key(ids[3]).unwrap().status, KeyStatus::Available);
    }

    #[test]
    fn refuses_other_sites_and_games_without_keys() {
        for bad in [
            "",
            "{}",
            r#"{"url":"https://evil.example/offer/1","partner_url":"https://lestrades.com/@a","give":[],"get":[]}"#,
            r#"{"url":"https://lestrades.com/offer/1","partner_url":"file:///x","give":[],"get":[]}"#,
        ] {
            assert_eq!(
                Offer::parse(bad.as_bytes()).unwrap_err(),
                OfferError::Invalid
            );
        }
        let mut r = Repo::new(VaultData::default());
        let today = date(2026, 12, 3);
        assert_eq!(r.load_offer(&offer(), today), Err(OfferError::NoKeys));
        assert!(r.trades().is_empty());
    }
}
