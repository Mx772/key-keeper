//! Sample data for screenshots (`--scene`) and UI tests. Never touches the user's vault: it
//! writes a throwaway vault in the temp dir with insecure fast KDF parameters.

use jiff::civil::date;
use keykeeper_core::{
    GameKey, KdfParams, KeyStatus, Platform, Trade, TradeStatus, Vault, VaultData,
};

use crate::app::AppState;

pub const SAMPLE_CSV: &str = "Website,Bundle,Game Name,Key,Redeemed,Redeem/Trade Date,Trade Link,Redemption Deadline
Humble,Humble Conquer COVID-19 Bundle,Undertale,UNDR7-TALE0-00001,Redeemed,8/20/2025,https://lestrades.com/offer/100002/,None
Humble,In Case You Missed It: Gems of 2022,\"Haiku, the Robot\",HA1KU-R0B0T-00002,X,1/7/2026,https://lestrades.com/offer/100001/,
Fanatical,Mystery Bundle,Celeste,QQ7RT-PP2MN-ZZ9XY,,,,12/31/2026
Fanatical,Mystery Bundle,Hades,HD5S2-77KLM-NB3VC,maybe,,,
Humble,Humble Choice,Outer Wilds,,,,,
";

/// What the browser extension sends from a Green Man Gaming bundle page (the `import-store` scene).
pub const STORE_PAGE: &str = r#"{"url": "https://www.greenmangaming.com/account/my-games/", "source": "Green Man Gaming", "keys": [
  {"name": "Frozen Synapse Prime", "key": "PIB3F-M5CHZ-9FL3X", "platform": "Steam", "bundle": "GamesAid 50 Game Charity Bundle 2018"},
  {"name": "Puzzle Chronicles", "key": "IJ793-3I6IP-IQIP4", "platform": "Steam", "bundle": "GamesAid 50 Game Charity Bundle 2018"},
  {"name": "Teslagrad", "key": "T3SLA-GR4D0-00031", "platform": "Steam", "bundle": "GamesAid 50 Game Charity Bundle 2018"},
  {"name": "Hades", "key": "HD5S2-77KLM-NB3VC", "platform": "Steam", "bundle": null}
]}"#;

/// name, key, bundle, source, status, Steam app id, redemption deadline (y, m, d)
type DemoRow = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    KeyStatus,
    Option<u32>,
    Option<(i16, i8, i8)>,
);

pub fn sample_data() -> VaultData {
    let rows: [DemoRow; 18] = [
        (
            "Undertale",
            "UNDR7-TALE0-00001",
            "Humble Conquer COVID-19 Bundle",
            "Humble",
            KeyStatus::Traded,
            Some(391540),
            None,
        ),
        (
            "Haiku, the Robot",
            "HA1KU-R0B0T-00002",
            "In Case You Missed It: Gems of 2022",
            "Humble",
            KeyStatus::Available,
            Some(1231880),
            Some((2026, 12, 15)),
        ),
        (
            "Spiritfarer",
            "SP1R1-T4RER-00001",
            "Humble Choice March",
            "Humble",
            KeyStatus::Available,
            Some(972660),
            None,
        ),
        (
            "Celeste",
            "QQ7RT-PP2MN-ZZ9XY",
            "Fanatical Mystery",
            "Fanatical",
            KeyStatus::Reserved,
            Some(504230),
            Some((2026, 12, 2)),
        ),
        (
            "Hades",
            "HD5S2-77KLM-NB3VC",
            "Humble Choice",
            "Humble",
            KeyStatus::Available,
            Some(1145360),
            None,
        ),
        (
            "Outer Wilds",
            "OW7LD-SS2N3-QQ8PL",
            "Humble Choice",
            "Humble",
            KeyStatus::Redeemed,
            Some(753640),
            None,
        ),
        (
            "Inscryption",
            "1NSCR-YPT10-N0002",
            "Fanatical Build Your Own",
            "Fanatical",
            KeyStatus::Available,
            Some(1092790),
            None,
        ),
        (
            "Dredge",
            "AB12C-DE34F-GH56I",
            "In Case You Missed It: Gems of 2022",
            "Humble",
            KeyStatus::Unknown,
            Some(1562430),
            Some((2026, 11, 20)),
        ),
        (
            "Disco Elysium",
            "D1SC0-ELYS1-UM999",
            "Humble Choice",
            "Humble",
            KeyStatus::Gifted,
            Some(632470),
            None,
        ),
        (
            "Return of the Obra Dinn",
            "0BRA9-D1NN7-RTRN4",
            "Humble Indie Bundle",
            "Humble",
            KeyStatus::Available,
            Some(653530),
            None,
        ),
        (
            "Slay the Spire",
            "SL4YS-P1RE7-77777",
            "Fanatical Mystery",
            "Fanatical",
            KeyStatus::Available,
            Some(646570),
            None,
        ),
        (
            "Hollow Knight",
            "H0LL0-WKN1G-HT321",
            "Humble Choice",
            "Humble",
            KeyStatus::Traded,
            Some(367520),
            None,
        ),
        (
            "Tunic",
            "TUN1C-F0X99-AAAA1",
            "Humble Choice",
            "Humble",
            KeyStatus::Available,
            Some(553420),
            Some((2027, 3, 1)),
        ),
        (
            "A Short Hike",
            "SH0RT-H1KE2-BBBB2",
            "Itch.io Bundle for Racial Justice",
            "Itch",
            KeyStatus::Available,
            Some(1055540),
            None,
        ),
        (
            "Cult of the Lamb",
            "CULT0-FLAMB-CCCC3",
            "Fanatical Mystery",
            "Fanatical",
            KeyStatus::Available,
            Some(1313140),
            None,
        ),
        (
            "Death's Door",
            "DEATH-SD00R-DDDD4",
            "Humble Choice",
            "Humble",
            KeyStatus::Available,
            Some(894020),
            None,
        ),
        (
            "Stardew Valley",
            "ST4RD-EWV4L-EEEE5",
            "",
            "GOG",
            KeyStatus::Available,
            None,
            None,
        ),
        (
            "Pentiment",
            "PENT1-MENT7-FFFF6",
            "Humble Choice",
            "Humble",
            KeyStatus::Unknown,
            Some(1205520),
            None,
        ),
    ];
    let mut data = VaultData::default();
    let mut trade = Trade::new();
    trade.partner_name = "lumen".into();
    trade.trade_url = Some("https://lestrades.com/offer/100001/".into());
    trade.status = TradeStatus::Completed;
    trade.completed_at = jiff::Timestamp::from_second(1_767_787_200).ok(); // 2026-01-07
    let base =
        jiff::Timestamp::from_second(1_767_225_600).unwrap_or_else(|_| jiff::Timestamp::now()); // 2026-01-01
    for (i, (name, code, bundle, source, status, app, deadline)) in rows.into_iter().enumerate() {
        let mut k = GameKey::new(name, code);
        k.bundle = Some(bundle.to_string()).filter(|b| !b.is_empty());
        k.source = Some(source.to_string());
        k.status = status;
        k.steam_app_id = app;
        k.redemption_deadline = deadline.and_then(|(y, m, d)| jiff::civil::Date::new(y, m, d).ok());
        k.created_at = base
            .checked_add(jiff::SignedDuration::from_hours(i as i64 * 30))
            .unwrap_or(base);
        if let Some(app) = app {
            // Plausible-looking demo metadata so screenshots show ratings and ownership.
            let percent = [
                94u8, 97, 90, 96, 98, 95, 92, 89, 93, 98, 97, 97, 90, 97, 92, 89, 96, 81,
            ][i % 18];
            let label = if percent >= 95 {
                "Overwhelmingly Positive"
            } else if percent >= 80 {
                "Very Positive"
            } else {
                "Mostly Positive"
            };
            let ownership = match app {
                1145360 | 632470 => keykeeper_core::Ownership::Wishlisted,
                391540 | 367520 => keykeeper_core::Ownership::Owned,
                _ => keykeeper_core::Ownership::NotOwned,
            };
            k.steam = Some(keykeeper_core::SteamMeta {
                rating: Some(keykeeper_core::SteamRating {
                    desc: label.into(),
                    percent,
                    total: 1_000 + (app % 90_000),
                }),
                ownership,
                fetched_at: base,
            });
            data.prices.insert(app, demo_prices(app, base));
        }
        if name == "Stardew Valley" {
            k.platform = Platform::Gog;
        }
        if status == KeyStatus::Traded {
            k.status_date = Some(date(2026, 1, 7));
            k.trade_id = Some(trade.id);
            trade.key_ids.push(k.id);
        }
        data.keys.push(k);
    }
    data.trades.push(trade);
    for (app, info) in demo_info(base) {
        data.app_info.insert(app, info);
    }
    data
}

/// Store details for a few demo games, written for screenshots (not Steam's text).
fn demo_info(at: jiff::Timestamp) -> Vec<(u32, keykeeper_core::AppInfo)> {
    use keykeeper_core::{AppInfo, DeckCompat};
    /// app, name, developer, description, tags, release (unix), Deck
    type Row = (
        u32,
        &'static str,
        &'static str,
        &'static str,
        &'static [&'static str],
        i64,
        DeckCompat,
    );
    let rows: [Row; 6] = [
        (
            1231880,
            "Haiku, the Robot",
            "Mister Morris Games",
            "A small robot explores a broken mechanical world, upgrading itself and fighting corrupted machines on the way.",
            &["Metroidvania", "Adventure", "Pixel Graphics", "Cute"],
            1_651_154_399,
            DeckCompat::Verified,
        ),
        (
            1145360,
            "Hades",
            "Supergiant Games",
            "Fight your way out of the underworld in a fast roguelike where every escape attempt moves the story forward.",
            &["Roguelike", "Action", "Mythology", "Great Soundtrack"],
            1_600_300_000,
            DeckCompat::Verified,
        ),
        (
            972660,
            "Spiritfarer",
            "Thunder Lotus Games",
            "A cozy management game about caring for spirits on your boat before guiding them to the afterlife.",
            &["Management", "Cozy", "Hand-drawn", "Emotional"],
            1_597_708_800,
            DeckCompat::Verified,
        ),
        (
            553420,
            "TUNIC",
            "Andrew Shouldice",
            "A tiny fox explores a land of secrets, piecing together a mysterious instruction manual as it goes.",
            &["Adventure", "Souls-like", "Exploration", "Cute"],
            1_647_302_400,
            DeckCompat::Verified,
        ),
        (
            1092790,
            "Inscryption",
            "Daniel Mullins Games",
            "A deck-building roguelike wrapped in an escape room and a psychological horror story.",
            &["Card Game", "Deckbuilding", "Horror", "Puzzle"],
            1_634_860_800,
            DeckCompat::Verified,
        ),
        (
            653530,
            "Return of the Obra Dinn",
            "Lucas Pope",
            "An insurance investigator boards a ghost ship and deduces the fate of every crew member.",
            &["Mystery", "Detective", "Puzzle", "1-bit"],
            1_539_734_400,
            DeckCompat::Playable,
        ),
    ];
    rows.into_iter()
        .map(|(app, name, dev, desc, tags, released, deck)| {
            (
                app,
                AppInfo {
                    name: name.into(),
                    description: desc.into(),
                    developers: vec![dev.into()],
                    tags: tags.iter().map(|t| t.to_string()).collect(),
                    released: jiff::Timestamp::from_second(released).ok(),
                    deck,
                    header_url: None,
                    capsule_url: None,
                    fetched_at: at,
                },
            )
        })
        .collect()
}

/// Made-up store prices so screenshots show the Deals column (not real data).
fn demo_prices(app: u32, at: jiff::Timestamp) -> keykeeper_core::GamePrices {
    use keykeeper_core::{GamePrices, Money, ShopPrice};
    let regular = 999 + (app % 3) as u64 * 1000;
    let usd = |c: u64| Money::new(c, "USD");
    let shop = |name: &str, cut: u64| ShopPrice {
        shop: name.into(),
        price: usd(regular * (100 - cut) / 100),
        regular: Some(usd(regular)),
        cut: cut as u8,
        url: Some(format!("https://isthereanydeal.com/steam/app/{app}/")),
    };
    let mut p = GamePrices::empty("US", at);
    p.shops = vec![
        shop("Steam", [0, 50, 0, 75][(app % 4) as usize]),
        shop("Fanatical", [10, 35, 60][(app % 3) as usize]),
        shop("GOG", [0, 10, 25, 40][(app % 4) as usize]),
        shop("Humble Store", 15),
    ];
    p.sort_shops();
    p.history_low = Some(usd(regular / 5));
    p.keyshop_low = Some(usd(regular * 35 / 100));
    p
}

/// Replace the screen with an unlocked demo session.
pub fn unlock(s: &mut AppState, data: VaultData) {
    // Unique per call: tests run in parallel within one process.
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path =
        std::env::temp_dir().join(format!("keykeeper-demo-{}-{n}.kkvault", std::process::id()));
    let _ = std::fs::remove_file(&path);
    if let Ok(v) = Vault::create(
        &path,
        "demo-password",
        KdfParams::INSECURE_FAST_FOR_TESTS,
        &data,
    ) {
        s.open_session(v, data);
    }
    // Screenshots use the default theme, whatever the user's config says (the light scene
    // picks Light before unlocking).
    if s.theme != crate::theme::ThemeId::Light {
        s.theme = crate::theme::ThemeId::Midnight;
    }
    // Demo state never talks to GitHub or Steam.
    s.mark_offline();
    s.updates.source = std::sync::Arc::new(crate::update::NoUpdates);
}

/// Put a fake newer release on offer, as the update banner shows it.
pub fn offer_update(s: &mut AppState) {
    s.updates.source = std::sync::Arc::new(crate::update::NoUpdates);
    let version = semver::Version::new(0, 2, 0);
    let mut r = crate::update::Release::new(
        version.clone(),
        "## What's new

- Faster import previews for large spreadsheets
- Steam ratings refresh in the background
- Fixes for the trade checkout text",
    );
    r.date = Some("2026-11-24".into());
    s.updates.status = crate::update_actions::CheckStatus::Available(version);
    s.updates.available = Some(r);
}

/// A match review with a few unmatched keys, for screenshots.
pub fn match_review(s: &mut AppState) {
    use crate::steam_actions::{MatchReview, ReviewRow};
    use keykeeper_steam::AppMatch;
    let Some(x) = s.session_mut() else { return };
    let ids: Vec<uuid::Uuid> = x.rows.iter().take(3).copied().collect();
    let m = |app_id: u32, name: &str| AppMatch {
        app_id,
        name: name.into(),
    };
    let rows = vec![
        (
            "Doom",
            vec![
                m(379720, "DOOM"),
                m(2280, "Ultimate Doom"),
                m(782330, "DOOM Eternal"),
            ],
            Some(379720),
        ),
        (
            "Hitman Trilogy",
            vec![
                m(1659040, "HITMAN World of Assassination"),
                m(236870, "HITMAN™"),
            ],
            None,
        ),
        ("Mystery Game (Steam key)", Vec::new(), None),
    ];
    x.match_review = Some(MatchReview {
        rows: rows
            .into_iter()
            .zip(ids)
            .map(|((name, matches, chosen), id)| ReviewRow {
                key_ids: vec![id],
                name: name.into(),
                term: rune::TextEdit::new(name),
                matches,
                chosen,
            })
            .collect(),
        open: None,
    });
}
