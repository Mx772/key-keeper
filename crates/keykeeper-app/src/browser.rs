//! The link to the browser extension: a tiny HTTP server on 127.0.0.1 that takes trade offers
//! (filling the cart) and keys read off a store's page (opening the import wizard). It only runs
//! while the vault is unlocked and the link is turned on, every request needs the pairing code,
//! and it never sends keys out.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use keykeeper_core::Secret;
use keykeeper_core::import::page::PageKeys;
use keykeeper_core::offer::{Offer, OfferError};
use rune::{Tx, Waker};

use crate::app::{AppState, Page, today};
use crate::config::Config;

/// Also in `extension/background.js`.
pub const PORT: u16 = 47_615;
const MAX_REQUEST: usize = 256 * 1024; // a big order page's keys
const READ_TIME: Duration = Duration::from_secs(2);
const REPLY_TIME: Duration = Duration::from_secs(5);
const RETRY_SECS: f64 = 5.0;

macro_rules! extension_files {
    ($($name:literal),+ $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../extension/", $name)))),+]
    };
}

/// The extension itself, built in so it can be installed without a separate download.
const EXTENSION: &[(&str, &[u8])] = extension_files![
    "manifest.json",
    "background.js",
    "content.js",
    "scrape.js",
    "options.html",
    "options.js",
    "icon.png",
];

fn write_extension(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    EXTENSION
        .iter()
        .try_for_each(|(name, data)| std::fs::write(dir.join(name), data))
}

/// An HTTP status and the message the extension shows.
type Reply = (u16, String);

enum Request {
    Offer(Offer),
    Keys(PageKeys),
}

struct Incoming {
    request: Request,
    reply: Sender<Reply>,
}

/// The running server. Dropping it stops it.
pub struct Link {
    code: Secret,
    pub addr: SocketAddr,
    stop: Arc<AtomicBool>,
    offers: Receiver<Incoming>,
}

impl Link {
    fn start(port: u16, code: Secret, waker: Option<Waker>) -> std::io::Result<Link> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let addr = listener.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, offers) = channel();
        let (stopped, expected) = (stop.clone(), code.clone());
        std::thread::Builder::new()
            .name("keykeeper-browser".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    if stopped.load(Ordering::Relaxed) {
                        return;
                    }
                    let Ok(mut s) = stream else { continue };
                    let (status, text) = answer(&mut s, &expected, &tx, waker.as_ref());
                    let _ = s.write_all(
                        format!(
                            "HTTP/1.1 {status} \r\n\
                             Content-Type: text/plain; charset=utf-8\r\n\
                             Content-Length: {}\r\n\
                             Connection: close\r\n\r\n{text}",
                            text.len()
                        )
                        .as_bytes(),
                    );
                }
            })?;
        Ok(Link {
            code,
            addr,
            stop,
            offers,
        })
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Wake the thread out of accept().
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(100));
    }
}

/// The request's head and body, or `None` if it's malformed, too large or too slow.
fn read_request(s: &mut TcpStream) -> Option<(String, Vec<u8>)> {
    let deadline = Instant::now() + READ_TIME;
    let mut buf = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = std::str::from_utf8(&buf[..end]).ok()?;
            let len: usize = header(head, "content-length").unwrap_or("0").parse().ok()?;
            let body = end + 4;
            let total = body.checked_add(len).filter(|t| *t <= MAX_REQUEST)?;
            if buf.len() >= total {
                return Some((head.to_string(), buf[body..total].to_vec()));
            }
        }
        let left = deadline.checked_duration_since(Instant::now())?;
        s.set_read_timeout(Some(left.max(Duration::from_millis(1))))
            .ok()?;
        match s.read(&mut chunk) {
            Ok(n) if n > 0 && buf.len() + n <= MAX_REQUEST => buf.extend_from_slice(&chunk[..n]),
            _ => return None,
        }
    }
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines()
        .skip(1)
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim())
}

fn answer(
    s: &mut TcpStream,
    code: &Secret,
    offers: &Sender<Incoming>,
    waker: Option<&Waker>,
) -> Reply {
    let Some((head, body)) = read_request(s) else {
        return (400, "Bad request".into());
    };
    // No CORS headers are ever sent, so a web page can't get past its own preflight either.
    let sent = header(&head, "authorization").and_then(|a| a.strip_prefix("Bearer "));
    if sent != Some(code.expose()) {
        return (401, "KeyKeeper doesn't know this pairing code".into());
    }
    if head.starts_with("POST /hello ") {
        return (200, "Connected to KeyKeeper".into());
    }
    let parsed = if head.starts_with("POST /offer ") {
        Offer::parse(&body)
            .map(Request::Offer)
            .map_err(|e| e.to_string())
    } else if head.starts_with("POST /import ") {
        PageKeys::parse(&body)
            .map(Request::Keys)
            .map_err(|e| e.to_string())
    } else {
        return (404, "Not found".into());
    };
    let request = match parsed {
        Ok(r) => r,
        Err(e) => return (422, e),
    };
    let (reply, answered) = channel();
    if offers.send(Incoming { request, reply }).is_ok()
        && let Some(w) = waker
    {
        w();
    }
    answered
        .recv_timeout(REPLY_TIME)
        .unwrap_or_else(|_| (503, "KeyKeeper didn't answer".into()))
}

/// The server, and why it isn't running when it should be.
pub struct Browser {
    pub port: u16,
    pub link: Option<Link>,
    pub error: Option<String>,
    retry_at: f64,
}

impl Default for Browser {
    fn default() -> Self {
        Browser {
            port: PORT,
            link: None,
            error: None,
            retry_at: 0.0,
        }
    }
}

impl AppState {
    /// Keep the server matching the vault (running only while unlocked and turned on), and take
    /// the offers it received.
    pub(crate) fn poll_browser(&mut self, now: f64, tx: &mut Tx) -> bool {
        let want = self
            .session()
            .filter(|_| !self.offline)
            .and_then(|s| s.repo.api_keys().browser.clone());
        let mut changed = false;
        if self.browser.link.as_ref().map(|l| &l.code) != want.as_ref() {
            changed = self.browser.link.take().is_some();
        }
        match want {
            None => {
                self.browser.error = None;
                self.browser.retry_at = 0.0;
            }
            Some(code) if self.browser.link.is_none() => {
                if now >= self.browser.retry_at {
                    changed = true;
                    match Link::start(self.browser.port, code, self.waker.clone()) {
                        Ok(l) => {
                            self.browser.link = Some(l);
                            self.browser.error = None;
                        }
                        Err(e) => {
                            self.browser.error = Some(e.to_string());
                            self.browser.retry_at = now + RETRY_SECS;
                        }
                    }
                }
                if self.browser.link.is_none() {
                    let wait = (self.browser.retry_at - now).max(0.0);
                    tx.wake_after(Duration::from_secs_f64(wait));
                }
            }
            Some(_) => {}
        }
        while let Some(i) = self
            .browser
            .link
            .as_ref()
            .and_then(|l| l.offers.try_recv().ok())
        {
            let reply = match &i.request {
                Request::Offer(o) => self.take_offer(o),
                Request::Keys(k) => self.take_page_keys(k),
            };
            let _ = i.reply.send(reply);
            changed = true;
        }
        changed
    }

    /// Fill the cart from an offer and show it.
    fn take_offer(&mut self, offer: &Offer) -> Reply {
        let Some(s) = self.session_mut() else {
            return (503, "KeyKeeper is locked".into());
        };
        s.sync_trade_form();
        let done = match s.repo.load_offer(offer, today()) {
            Ok(d) => d,
            Err(e) => {
                let status = match e {
                    OfferError::Known => 200,
                    OfferError::CartBusy => 409,
                    OfferError::Invalid | OfferError::NoKeys => 422,
                };
                return (status, e.to_string());
            }
        };
        s.reload_key_form(&done.key_ids);
        s.trade_form = None;
        self.cart_bump_pending = true;
        self.go(Page::Cart);
        let n = done.key_ids.len();
        let mut msg = format!(
            "Offer loaded: {n} key{} in the cart",
            if n == 1 { "" } else { "s" }
        );
        if !done.missing.is_empty() {
            msg.push_str(&format!(", no key for {}", done.missing.join(", ")));
        }
        self.toast_undo(msg.clone(), true);
        (200, msg)
    }

    /// Open the import wizard on the keys from a store's page. Nothing is added until the user
    /// imports them there.
    fn take_page_keys(&mut self, page: &PageKeys) -> Reply {
        self.import_table(page.source(), page.to_table());
        let Some(p) = self.session().and_then(|s| s.import.preview.as_ref()) else {
            return (503, "KeyKeeper is locked".into());
        };
        let (total, new) = (p.rows.len(), p.new_count());
        self.go(Page::Import);
        let mut msg = format!(
            "{total} key{} sent to KeyKeeper",
            if total == 1 { "" } else { "s" }
        );
        if new < total {
            msg.push_str(&format!(" ({new} new)"));
        }
        msg.push_str(". Check them there and choose Import.");
        (200, msg)
    }

    /// Turn the link on (with a new pairing code) or off.
    pub fn toggle_browser_link(&mut self) {
        let Some(s) = self.session_mut() else { return };
        let mut keys = s.repo.api_keys().clone();
        keys.browser = match keys.browser {
            Some(_) => None,
            None => Secret::random().ok(),
        };
        s.repo.set_api_keys(keys);
    }

    /// Write the extension's folder next to the app's data and show it, ready to load in a browser.
    pub fn get_extension(&mut self, tx: &mut Tx) {
        let Some(dir) = Config::extension_dir() else {
            self.toast_error("Couldn't save the extension", "No data folder");
            return;
        };
        if let Err(e) = write_extension(&dir) {
            self.toast_error("Couldn't save the extension", e.to_string());
        } else if let Err(e) = tx.reveal_path(dir.join("manifest.json")) {
            self.toast_error("Couldn't open the extension's folder", e.to_string());
        }
    }

    pub fn copy_browser_code(&mut self, tx: &mut Tx) {
        let code = self
            .session()
            .and_then(|s| s.repo.api_keys().browser.clone());
        if let Some(c) = code {
            self.copy_secret_text(c.expose().to_string(), tx);
            self.toast("Pairing code copied — paste it in the extension's options");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_extension_is_built_in() {
        let dir = tempfile::tempdir().unwrap();
        write_extension(dir.path()).unwrap();
        let names = |d: &Path| {
            let mut v: Vec<_> = std::fs::read_dir(d)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            v.sort();
            v
        };
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extension");
        assert_eq!(names(dir.path()), names(&source));
    }
}
