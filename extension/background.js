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

api.runtime.onInstalled.addListener(({ reason }) => {
  if (reason === "install") api.runtime.openOptionsPage();
});
