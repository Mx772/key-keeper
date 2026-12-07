// Talks to KeyKeeper: pages can't reach it, only the extension's own requests can.
const api = globalThis.browser ?? chrome;
const KEYKEEPER = "http://127.0.0.1:47615"; // also in crates/keykeeper-app/src/browser.rs

async function post(path, body) {
  const { code } = await api.storage.local.get("code");
  if (!code) return { status: 401, text: "Paste your pairing code in the extension's options" };
  try {
    const r = await fetch(KEYKEEPER + path, {
      method: "POST",
      headers: { Authorization: `Bearer ${code}` },
      body: JSON.stringify(body),
    });
    return { status: r.status, text: await r.text() };
  } catch {
    return { status: 0, text: "KeyKeeper is closed or locked, or its extension link is off" };
  }
}

api.runtime.onMessage.addListener((msg, _sender, reply) => {
  if (msg.options) api.runtime.openOptionsPage();
  else post(msg.path, msg.body).then(reply);
  return !msg.options; // the reply comes later
});

// The toolbar button: read the revealed keys on this tab (a store's order or bundle page) and open
// KeyKeeper's import wizard on them. Only this tab, only when pressed (activeTab).
api.action.onClicked.addListener(async (tab) => {
  let page = null;
  try {
    [{ result: page }] = await api.scripting.executeScript({ target: { tabId: tab.id }, files: ["scrape.js"] });
  } catch {
    // A page extensions can't read (the browser's own pages, the web store).
  }
  let r;
  if (!page) r = { status: 0, text: "KeyKeeper can't read this page" };
  else if (!page.keys.length) r = { status: 0, text: "No keys on this page. Reveal them first" };
  else r = await post("/import", page);
  if (r.status === 401) api.runtime.openOptionsPage();
  await notice(tab.id, r.text, r.status === 200);
});

/** Show `text` on the page for a few seconds, or on the button where the page can't be reached. */
async function notice(tabId, text, ok) {
  try {
    await api.scripting.executeScript({ target: { tabId }, func: showNotice, args: [text] });
  } catch {
    api.action.setBadgeText({ tabId, text: ok ? "✓" : "!" });
    api.action.setTitle({ tabId, title: text });
  }
}

function showNotice(text) {
  document.getElementById("keykeeper-notice")?.remove();
  const box = document.createElement("div");
  box.id = "keykeeper-notice";
  box.setAttribute("role", "status");
  box.textContent = text;
  box.style.cssText = "position:fixed;right:16px;bottom:16px;z-index:2147483647;max-width:320px;padding:10px 12px;"
    + "border-radius:10px;background:#1a1d27;color:#e2e8f0;font:13px system-ui;box-shadow:0 4px 20px #0006";
  document.body.append(box);
  setTimeout(() => box.remove(), 6000);
}

api.runtime.onInstalled.addListener(({ reason }) => {
  if (reason === "install") api.runtime.openOptionsPage();
});
