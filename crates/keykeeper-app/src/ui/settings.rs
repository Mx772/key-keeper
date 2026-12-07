//! Settings: appearance, dates, security, password, export, updates.

use keykeeper_core::{DateFormat, PriceScope};
use rune::{El, Link, LinkPaint, ScrollSpec, Span, Tx, col, el, rich, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Kit, TextInput};

use super::{card, chip, field, hstack, muted, primary, sess_edit, title_style};
use crate::app::{AppState, ExportKind, Session, today};
use crate::theme::ThemeId;
use crate::trade_actions::sample_var;
use keykeeper_core::template::{self, TemplateError};
use rune_kit::TextArea;

fn option_row(k: &Kit, label: &str, control: El) -> El {
    // Label above the control: the two-column layout leaves too little width side by side.
    col()
        .w_full()
        .gap(8.0)
        .child(
            text(label.to_string())
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
        )
        .child(control)
}

fn number_chips(
    k: &Kit,
    key: &str,
    values: &[u32],
    current: u32,
    fmt: fn(u32) -> String,
    set: fn(&mut keykeeper_core::Settings, u32),
) -> El {
    let mut r = hstack().gap(6.0).flex_wrap();
    for &v in values {
        r = r.child(chip(
            k,
            format!("{key}-{v}"),
            fmt(v),
            current == v,
            move |s| s.update_settings(|st| set(st, v)),
        ));
    }
    r
}

pub fn view(s: &AppState, sess: &Session, k: &Kit, _overlays: &mut Vec<El>) -> El {
    let st = sess.settings();

    let mut themes = hstack().key("themes").gap(6.0).flex_wrap().w_full();
    for t in ThemeId::ALL {
        let on = s.theme == t;
        themes = themes.child(
            el().key(format!("theme-{}", t.slug()))
                .role("radio")
                .label(t.label())
                .checked(on)
                .focusable(true)
                .h(30.0)
                .px(14.0)
                .radius(15.0)
                .center()
                .fill(if on {
                    k.c.bg_accent
                } else {
                    k.c.surface_raised
                })
                .border(1.0, if on { k.c.bg_accent } else { k.c.border_weak })
                .on_press_tx(move |s: &mut AppState, tx: &mut Tx| s.set_theme(t, tx))
                .child(
                    text(t.label())
                        .font(k.ty.text_small_medium)
                        .color(if on { k.c.text_contrast } else { k.c.text_base })
                        .a11y_hidden(),
                ),
        );
    }
    let appearance = card(
        k,
        "settings-appearance",
        "Appearance",
        option_row(k, "Theme", themes),
    );

    let date_chips = hstack()
        .gap(6.0)
        .flex_wrap()
        .child(chip(
            k,
            "date-mdy",
            "M/D/YYYY (1/7 = Jan 7)",
            st.date_format == DateFormat::MonthDayYear,
            |s| s.update_settings(|x| x.date_format = DateFormat::MonthDayYear),
        ))
        .child(chip(
            k,
            "date-dmy",
            "D/M/YYYY (1/7 = Jul 1)",
            st.date_format == DateFormat::DayMonthYear,
            |s| s.update_settings(|x| x.date_format = DateFormat::DayMonthYear),
        ));
    let library = card(k, "settings-library", "Library", library_body(s, k));

    let data = card(
        k,
        "settings-data",
        "Dates & trades",
        col()
            .gap(14.0)
            .child(option_row(k, "Date format", date_chips))
            .child(option_row(
                k,
                "Received games",
                Checkbox::new(st.add_received_to_library)
                    .label("Add games received in trades to my library by default")
                    .on_toggle(|s: &mut AppState| {
                        s.update_settings(|x| {
                            x.add_received_to_library = !x.add_received_to_library
                        })
                    })
                    .build(k),
            )),
    );

    let minutes = |v: u32| {
        if v == 0 {
            "Never".to_string()
        } else {
            format!("{v} min")
        }
    };
    let seconds = |v: u32| {
        if v == 0 {
            "Never".to_string()
        } else {
            format!("{v} s")
        }
    };
    let count = |v: u32| {
        if v == 0 {
            "None".to_string()
        } else {
            v.to_string()
        }
    };
    let ui = &sess.settings_ui;
    let pw = |label: &str,
              key: &'static str,
              edit: &rune::TextEdit,
              access: fn(&mut Session) -> &mut rune::TextEdit| {
        field(
            k,
            label,
            TextInput::new(edit)
                .label(label.to_string())
                .secure()
                .width(Some(300.0))
                .on_edit(move |s: &mut AppState| sess_edit(s, access))
                .build(k)
                .key(key),
            None,
        )
    };
    let mut pw_form = col()
        .key("password-form")
        .gap(10.0)
        .child(pw("Current password", "pw-old", &ui.old_pw, |x| {
            &mut x.settings_ui.old_pw
        }))
        .child(pw("New password", "pw-new", &ui.new_pw, |x| {
            &mut x.settings_ui.new_pw
        }))
        .child(pw(
            "Confirm new password",
            "pw-confirm",
            &ui.confirm_pw,
            |x| &mut x.settings_ui.confirm_pw,
        ))
        .child(
            row().child(
                el().key("pw-change").child(
                    Button::new("Change password")
                        .variant(ButtonVariant::Outline)
                        .on_press(|s: &mut AppState| s.change_password())
                        .build(k),
                ),
            ),
        );
    if let Some((ok, m)) = &ui.pw_message {
        pw_form = pw_form.child(
            text(m.clone())
                .key("pw-message")
                .font(k.ty.text_small_medium)
                .color(if *ok {
                    k.c.success.icon
                } else {
                    k.c.danger.icon
                }),
        );
    }
    let security = card(
        k,
        "settings-security",
        "Security",
        col()
            .gap(14.0)
            .child(option_row(
                k,
                "Lock after inactivity",
                number_chips(
                    k,
                    "autolock",
                    &[0, 5, 10, 15, 30, 60],
                    st.auto_lock_minutes,
                    minutes,
                    |x, v| x.auto_lock_minutes = v,
                ),
            ))
            .child(option_row(
                k,
                "Clear copied keys after",
                number_chips(
                    k,
                    "clipboard",
                    &[0, 15, 30, 60, 120],
                    st.clipboard_clear_secs,
                    seconds,
                    |x, v| x.clipboard_clear_secs = v,
                ),
            ))
            .child(option_row(
                k,
                "Encrypted backups to keep",
                number_chips(
                    k,
                    "backups",
                    &[0, 3, 5, 10],
                    st.backups_to_keep,
                    count,
                    |x, v| x.backups_to_keep = v,
                ),
            ))
            .child(el().h(1.0).w_full().fill(k.c.border_weak))
            .child(option_row(k, "Change password", pw_form)),
    );

    let tu = &sess.templates_ui;
    let sample_date = st.date_format.format(today());
    let preview = |tpl: &str, errs: &[TemplateError], key: &str| -> El {
        if let Some(e) = errs.first() {
            return text(e.to_string())
                .key(key.to_string())
                .font(k.ty.text_small_medium)
                .color(k.c.danger.icon);
        }
        let out = template::render(tpl, |v| sample_var(v, &sample_date)).unwrap_or_default();
        super::cart::text_block(k, key, out)
    };
    let (ce, re, he) = (tu.checkout_errors(), tu.rep_errors(), tu.have_errors());
    let changed = tu.to_templates() != sess.repo.data().templates;
    let templates = card(
        k,
        "settings-templates",
        "Templates",
        col()
            .gap(14.0)
            .child(muted(k, "Use {variables} — write {{ or }} for a literal brace.").wrap())
            .child(field(
                k,
                "Checkout line (one per key)",
                TextArea::new(&tu.checkout).auto_grow(2, 6).scroll_bar(true).width(None).on_edit(|s: &mut AppState| sess_edit(s, |x| &mut x.templates_ui.checkout)).build(k).key("tpl-checkout"),
                None,
            ))
            .child(muted(k, "Key: {name} {key} {bundle} {platform} {steam_url} {notes} · Trade: {partner} {partner_url} {trade_url} {site} {date} {count} {games} {received}").wrap())
            .child(preview(&tu.checkout.text, &ce, "tpl-checkout-preview"))
            .child(field(
                k,
                "Reputation post (steamtrades.com)",
                TextArea::new(&tu.rep).auto_grow(4, 12).scroll_bar(true).width(None).on_edit(|s: &mut AppState| sess_edit(s, |x| &mut x.templates_ui.rep)).build(k).key("tpl-rep"),
                None,
            ))
            .child(muted(k, "Trade variables only — keys can't appear in a public post.").wrap())
            .child(preview(&tu.rep.text, &re, "tpl-rep-preview"))
            .child(field(
                k,
                "Have list (one line per game, from Copy have list in the library)",
                TextInput::new(&tu.have).width(None).on_edit(|s: &mut AppState| sess_edit(s, |x| &mut x.templates_ui.have)).build(k).key("tpl-have"),
                None,
            ))
            .child(muted(k, "{name} {count} {steam_url} {bundle} {platform} {rating} {price} — {count} is \" x2\" for two copies, empty for one. Never includes keys.").wrap())
            .child(preview(&tu.have.text, &he, "tpl-have-preview"))
            .child(
                hstack()
                    .child(primary(k, "tpl-save", "Save templates", changed && ce.is_empty() && re.is_empty() && he.is_empty(), |s, _| s.save_templates()))
                    .child(el().key("tpl-reset").child(Button::new("Reset to defaults").variant(ButtonVariant::GhostMuted).on_press(|s: &mut AppState| s.reset_templates()).build(k))),
            ),
    );

    let su = &sess.steam_ui;
    let busy = s.steam_busy();
    let has_key = !su.api_key.text.trim().is_empty();
    let mut steam_body = col()
        .gap(14.0)
        .child(field(
            k,
            "Your Steam profile",
            TextInput::new(&su.profile)
                .placeholder("SteamID64, profile link, or custom URL name")
                .width(Some(420.0))
                .on_edit(|s: &mut AppState| sess_edit(s, |x| &mut x.steam_ui.profile))
                .build(k)
                .key("steam-profile"),
            None,
        ))
        .child(field(
            k,
            "Steam Web API key (optional — needed to check your library)",
            TextInput::new(&su.api_key)
                .placeholder("32 hex characters")
                .secure()
                .width(Some(420.0))
                .on_edit(|s: &mut AppState| sess_edit(s, |x| &mut x.steam_ui.api_key))
                .build(k)
                .key("steam-api-key"),
            None,
        ))
        .child(api_key_hint(k))
        .child(
            hstack()
                .child(primary(
                    k,
                    "steam-check",
                    if has_key {
                        "Check wishlist & library"
                    } else {
                        "Check wishlist"
                    },
                    !busy,
                    |s, _| s.check_ownership(),
                ))
                .child(
                    el().key("steam-save").child(
                        Button::new("Save")
                            .variant(ButtonVariant::Outline)
                            .on_press(|s: &mut AppState| s.save_steam_settings())
                            .build(k),
                    ),
                ),
        );
    if let Some((ok, m)) = &su.status {
        steam_body = steam_body.child(
            text(m.clone())
                .key("steam-status")
                .font(k.ty.text_small_medium)
                .color(if *ok {
                    k.c.success.icon
                } else {
                    k.c.danger.icon
                })
                .wrap(),
        );
    }
    let steam = card(k, "settings-steam", "Steam", steam_body);

    let mut prices_body = col()
        .gap(14.0)
        .child(
            muted(
                k,
                "Shows each game's cheapest current store price in the library's Deals column (hover for every store). Use either service or both; keys are stored encrypted in your vault. gg.deals allows 100 games a minute and 1,000 an hour, so a large library fetches in batches a minute apart.",
            )
            .wrap(),
        )
        .child(field(
            k,
            "Country (two letters, sets currency and region)",
            TextInput::new(&su.country)
                .placeholder("US")
                .width(Some(120.0))
                .on_edit(|s: &mut AppState| sess_edit(s, |x| &mut x.steam_ui.country))
                .build(k)
                .key("prices-country"),
            None,
        ))
        .child(field(k, "Fetch prices for (a game is fetched if any of its keys counts)", {
            let mut r = hstack().key("price-scope").gap(6.0).flex_wrap();
            for sc in PriceScope::ALL {
                r = r.child(chip(
                    k,
                    format!("price-scope-{}", sc.slug()),
                    sc.label(),
                    st.price_scope == sc,
                    move |s| s.update_settings(|x| x.price_scope = sc),
                ));
            }
            r
        }, None))
        .child(field(
            k,
            "IsThereAnyDeal API key (every store's price and the all-time low)",
            TextInput::new(&su.itad_key)
                .placeholder("Your IsThereAnyDeal API key")
                .secure()
                .width(Some(420.0))
                .on_edit(|s: &mut AppState| sess_edit(s, |x| &mut x.steam_ui.itad_key))
                .build(k)
                .key("prices-itad-key"),
            None,
        ))
        .child(field(
            k,
            "gg.deals API key (cheapest store and keyshop price)",
            TextInput::new(&su.gg_key)
                .placeholder("Your gg.deals API key")
                .secure()
                .width(Some(420.0))
                .on_edit(|s: &mut AppState| sess_edit(s, |x| &mut x.steam_ui.gg_key))
                .build(k)
                .key("prices-gg-key"),
            None,
        ))
        .child(
            hstack()
                .child(primary(k, "prices-fetch", "Fetch prices now", !busy, |s, _| {
                    s.refresh_prices(true)
                }))
                .child(
                    el().key("prices-save").child(
                        Button::new("Save")
                            .variant(ButtonVariant::Outline)
                            .on_press(|s: &mut AppState| {
                                if let Some(e) = s.save_price_settings()
                                    && let Some(x) = s.session_mut()
                                {
                                    x.steam_ui.prices_status = Some((false, e));
                                }
                            })
                            .build(k),
                    ),
                ),
        );
    if let Some((ok, m)) = &su.prices_status {
        prices_body = prices_body.child(
            text(m.clone())
                .key("prices-status")
                .font(k.ty.text_small_medium)
                .color(if *ok {
                    k.c.success.icon
                } else {
                    k.c.danger.icon
                })
                .wrap(),
        );
    }
    let prices = card(k, "settings-prices", "Prices", prices_body);

    let export = card(
        k,
        "settings-export",
        "Backup & export",
        col()
            .gap(14.0)
            .child(muted(k, format!("Vault file: {}", sess.vault.path().display())).key("vault-path").wrap())
            .child(
                hstack()
                    .child(primary(k, "export-backup", "Save encrypted backup…", true, |s, tx| s.export_backup(tx)))
                    .child(el().key("export-csv").child(Button::new("Export CSV…").variant(ButtonVariant::Outline).on_press(|s: &mut AppState| s.ask_export(ExportKind::Csv)).build(k)))
                    .child(el().key("export-json").child(Button::new("Export JSON…").variant(ButtonVariant::Outline).on_press(|s: &mut AppState| s.ask_export(ExportKind::Json)).build(k))),
            )
            .child(muted(k, "CSV and JSON exports are not encrypted and include the keys in the current library view.").wrap()),
    );

    col()
        .key("settings")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .max_w(1480.0)
                .px(32.0)
                .pt(28.0)
                .pb(40.0)
                .gap(26.0)
                .child(text("Settings").font(title_style()).color(k.c.text_strong))
                .child(
                    // Two columns side by side when there's room, one under the other when not.
                    row()
                        .key("settings-columns")
                        .w_full()
                        .flex_wrap()
                        .items_start()
                        .gap(26.0)
                        .child(
                            settings_column("settings-general")
                                .child(appearance)
                                .child(library)
                                .child(data)
                                .child(security)
                                .child(export)
                                .child(super::update::settings_card(s, k)),
                        )
                        .child(
                            settings_column("settings-services")
                                .child(steam)
                                .child(prices)
                                .child(browser(s, sess, k))
                                .child(templates)
                                .child(diagnostics(s, k)),
                        ),
                ),
        )
}

/// One of the two Settings columns: shares the width, at least [`SETTINGS_COLUMN_MIN`] wide.
fn settings_column(key: &str) -> El {
    col()
        .key(key.to_string())
        .grow(1.0)
        .w(SETTINGS_COLUMN_MIN)
        .min_w(SETTINGS_COLUMN_MIN)
        .gap(26.0)
}

/// Narrower than this, the columns stack.
const SETTINGS_COLUMN_MIN: f32 = 460.0;

/// The browser extension's link: on or off, and its pairing code.
fn browser(s: &AppState, sess: &Session, k: &Kit) -> El {
    let on = sess.repo.api_keys().browser.is_some();
    let mut buttons = hstack().child(
        el().key("browser-toggle").child(
            Button::new(if on { "Turn off" } else { "Turn on" })
                .variant(ButtonVariant::Outline)
                .on_press(|s: &mut AppState| s.toggle_browser_link())
                .build(k),
        ),
    );
    buttons = buttons.child(
        el().key("browser-get").child(
            Button::new("Get the extension")
                .variant(ButtonVariant::Outline)
                .help("Opens its folder, ready to load in your browser")
                .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.get_extension(tx))
                .build(k),
        ),
    );
    if on {
        buttons = buttons.child(primary(
            k,
            "browser-copy-code",
            "Copy pairing code",
            true,
            |s, tx| s.copy_browser_code(tx),
        ));
    }
    let status = match (&s.browser.error, on) {
        (Some(e), true) => format!("Couldn't start, retrying: {e}"),
        (None, true) => "On while the vault is unlocked.".into(),
        (_, false) => "Off.".into(),
    };
    card(
        k,
        "settings-browser",
        "Browser extension",
        col()
            .gap(14.0)
            .child(
                muted(
                    k,
                    "Its toolbar button sends the revealed keys on a store's page (Green Man Gaming, Fanatical, Humble, ...) to the import wizard, and an accepted Lestrade's offer fills your cart. It talks to KeyKeeper on this computer only, and KeyKeeper never sends it your keys.",
                )
                .wrap(),
            )
            .child(buttons)
            .child(
                muted(
                    k,
                    "To install: in Chrome or Edge, open chrome://extensions, turn on Developer mode and use Load unpacked on the folder. In Firefox, open about:debugging#/runtime/this-firefox, choose Load Temporary Add-on and pick manifest.json.",
                )
                .wrap()
                .selectable(true),
            )
            .child(muted(k, status).key("browser-status").wrap()),
    )
}

/// The activity log: recent lines, export, and the folder it lives in.
fn diagnostics(s: &AppState, k: &Kit) -> El {
    let lines = crate::logging::recent(if s.show_log { 120 } else { 0 });
    let mut body = col()
        .gap(14.0)
        .child(
            muted(
                k,
                "KeyKeeper logs what its Steam and price lookups do (requests, rate limits, errors) so you can see why something is slow or failed. Keys and API keys are never logged.",
            )
            .wrap(),
        );
    if let Some(p) = crate::logging::path() {
        body = body.child(
            muted(k, format!("Log file: {}", p.display()))
                .key("log-path")
                .wrap(),
        );
    }
    body = body.child(
        hstack()
            .child(primary(k, "log-export", "Export log…", true, |s, tx| {
                s.export_log(tx)
            }))
            .child(
                el().key("log-folder").child(
                    Button::new("Open log folder")
                        .variant(ButtonVariant::Outline)
                        .on_press_tx(|s: &mut AppState, tx: &mut Tx| s.open_log_folder(tx))
                        .build(k),
                ),
            )
            .child(
                el().key("log-toggle").child(
                    Button::new(if s.show_log {
                        "Hide recent activity"
                    } else {
                        "Show recent activity"
                    })
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut AppState| s.show_log = !s.show_log)
                    .build(k),
                ),
            ),
    );
    if s.show_log {
        let text = if lines.is_empty() {
            "Nothing logged yet.".to_string()
        } else {
            lines.join(
                "
",
            )
        };
        body = body.child(
            el().key("log-recent")
                .w_full()
                .max_h(320.0)
                .scroll(ScrollSpec::default())
                .child(super::cart::text_block(k, "log-lines", text)),
        );
    }
    card(k, "settings-diagnostics", "Diagnostics", body)
}

/// Hover card, store details and the artwork cache.
fn library_body(s: &AppState, k: &Kit) -> El {
    let c = &s.config;
    let delay = c
        .hover_delay_ms
        .unwrap_or(crate::config::DEFAULT_HOVER_DELAY_MS);
    let mut delays = hstack().key("hover-delays").gap(6.0);
    for (label, ms) in [("Quick", 200u32), ("Normal", 450), ("Relaxed", 800)] {
        delays = delays.child(chip(
            k,
            format!("hover-delay-{ms}"),
            label,
            delay == ms,
            move |s| s.update_config(|c| c.hover_delay_ms = Some(ms)),
        ));
    }
    let cache_size = s.info.cache().map_or(0, |c| c.size());
    let cache_row = hstack()
        .gap(12.0)
        .child(muted(
            k,
            if cache_size == 0 {
                "Nothing cached yet".to_string()
            } else {
                format!("{} cached", crate::info::human_bytes(cache_size))
            },
        ))
        .child(
            el().key("clear-art-cache").child(
                Button::new("Clear")
                    .variant(ButtonVariant::Neutral)
                    .disabled(cache_size == 0)
                    .on_press(|s: &mut AppState| s.clear_art_cache())
                    .build(k),
            ),
        );
    col()
        .gap(14.0)
        .child(option_row(
            k,
            "Game details on hover",
            Checkbox::new(c.hover_cards())
                .label("Show a game's details when the pointer rests on its name")
                .on_toggle(|s: &mut AppState| {
                    s.update_config(|c| c.hover_cards = Some(!c.hover_cards()))
                })
                .build(k)
                .key("hover-cards"),
        ))
        .child(option_row(k, "Hover delay", delays))
        .child(option_row(
            k,
            "Store details & artwork",
            col()
                .gap(6.0)
                .w_full()
                .child(
                    Checkbox::new(c.fetch_store_info())
                        .label("Fetch descriptions, tags and artwork from Steam")
                        .on_toggle(|s: &mut AppState| {
                            s.update_config(|c| c.fetch_store_info = Some(!c.fetch_store_info()))
                        })
                        .build(k)
                        .key("fetch-store-info"),
                )
                .child(
                    muted(
                        k,
                        "Steam sees which games you look up, as it does when you refresh ratings. \
                         Artwork is cached encrypted next to your vault.",
                    )
                    .wrap(),
                ),
        ))
        .child(option_row(k, "Artwork cache", cache_row))
}

const STEAM_API_KEY_URL: &str = "https://steamcommunity.com/dev/apikey";

/// "Get one at steamcommunity.com/dev/apikey …" with the address as a link that opens the page.
fn api_key_hint(k: &Kit) -> El {
    let (before, shown) = ("Get one at ", "steamcommunity.com/dev/apikey");
    let msg = format!(
        "{before}{shown} — any domain name (e.g. localhost) is accepted. It's stored encrypted in your vault."
    );
    let range = before.len()..before.len() + shown.len();
    let accent = k.c.text_accent;
    rich(
        msg,
        vec![
            Span::new(range.start, range.end)
                .color(accent)
                .underline(accent.alpha(0.4)),
        ],
    )
    .font(k.ty.text_small)
    .color(k.c.text_muted)
    .wrap()
    .link(
        Link::new(range, STEAM_API_KEY_URL)
            .href(STEAM_API_KEY_URL)
            .hover(LinkPaint::new().underline(accent))
            .help(STEAM_API_KEY_URL),
    )
    .on_link(|_: &mut AppState, url: &str, tx: &mut Tx| {
        let _ = tx.open_url(url);
    })
    .key("steam-api-key-link")
}
