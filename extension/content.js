// On an offer page: a button that sends the trade to KeyKeeper, pressed for you once the offer
// is accepted.
const api = globalThis.browser ?? chrome;
const RETRY_MS = 10_000;
const RECENT_MS = 7 * 24 * 3600_000; // looking up an old trade shouldn't fill the cart

const profile = (a) => a && new URL(a.href).pathname.toLowerCase().replace(/\/$/, "");

/** The offer on this page, or null when it isn't one of mine. */
function readOffer() {
  const me = profile(document.querySelector('#mm-summary a, #userbox a[href*="/@"]'));
  const sides = [...document.querySelectorAll("fieldset.tradables")].map((f) => ({
    owner: f.querySelector('legend a[href*="/@"]'),
    games: [...f.querySelectorAll('.gdata > strong a[href*="/game/"]')].map((a) => ({
      name: a.textContent.trim(),
      app_id: Number(a.dataset.appid) || null,
    })),
  }));
  const mine = sides.find((s) => me && profile(s.owner) === me);
  const theirs = sides.find((s) => s !== mine && s.owner);
  if (!mine || !theirs) return null;
  const id = location.pathname.match(/^\/offer\/(\d+)/)?.[1];
  return {
    url: `https://lestrades.com/offer/${id}/`,
    partner_url: theirs.owner.href,
    give: mine.games,
    get: theirs.games,
  };
}

/** "Offer from A to B, current status: Accepted, sent …, updated …" */
function justAccepted() {
  const status = [...document.querySelectorAll("#main h2 > strong")].find((s) => !s.querySelector("a"));
  const updated = [...document.querySelectorAll("#main h2 > time")].at(-1);
  return /^accepted/i.test(status?.textContent.trim() ?? "")
    && Date.now() - Date.parse(updated?.dateTime) < RECENT_MS;
}

async function start() {
  const offer = readOffer();
  if (!offer) return;
  const box = document.createElement("div");
  box.style.cssText = "position:fixed;right:16px;bottom:16px;z-index:9999;max-width:280px;padding:10px;"
    + "border-radius:10px;background:#1a1d27;color:#e2e8f0;font:13px system-ui;box-shadow:0 4px 20px #0006";
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = "Send to KeyKeeper";
  const status = document.createElement("div");
  status.setAttribute("role", "status");
  box.append(button, status);
  document.body.append(box);

  const sentKey = `sent:${offer.url}`;
  const send = async () => {
    const r = await api.runtime.sendMessage({ path: "/offer", body: offer });
    status.textContent = r.text;
    if (r.status === 200) await api.storage.local.set({ [sentKey]: true });
    return r.status;
  };
  button.addEventListener("click", async () => {
    if (await send() === 401) api.runtime.sendMessage({ options: true });
  });

  // Keep trying while KeyKeeper is locked (0, 503) or its cart is in use (409).
  const auto = async () => {
    if ((await api.storage.local.get(sentKey))[sentKey]) return;
    if (document.hidden || [0, 409, 503].includes(await send())) setTimeout(auto, RETRY_MS);
  };
  if (justAccepted()) auto();
}

start();
