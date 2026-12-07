// Injected into the current tab when the toolbar button is pressed: reads the revealed keys on a
// store's page (a Green Man Gaming order, a Fanatical or Humble bundle, ...) with the game, the
// bundle and the DRM around each one. Works from the page's layout, not one store's markup, so
// it only sees what is on screen: keys still behind a "Reveal" button aren't read (and never
// revealed for you). The last expression is the result.
(() => {
  // Same shapes as find_key in keykeeper-core/src/import/table.rs.
  const DASHED = /^(?:[A-Z0-9]{4,6}-){2,4}[A-Z0-9]{4,6}$/;
  const PLAIN = /^[A-Z0-9]{15,25}$/;
  const isKey = (s) => {
    const digits = /\d/.test(s);
    const letters = /[A-Z]/.test(s);
    const steam = s.length === 17 && s.split("-").every((p) => p.length === 5);
    const masked = new Set(s.replace(/-/g, "")).size === 1; // XXXXX-XXXXX-XXXXX
    return !masked && (DASHED.test(s) ? steam || digits : PLAIN.test(s) && letters && digits);
  };
  // Buttons, labels and links around keys that are never a game's or bundle's name.
  const CHROME = /^(copy|copied|copy key|reveal|reveal key|show|show key|hide|hide key|redeem|redeem key|redeem on \w+|activate|activate on \w+|activation instructions|how to (redeem|activate)|key|keys|code|your key|your code|game key|steam key|drm:?|platform:?|download|gift|view|details|more|less|redeemed|revealed|.*\binstructions?)$/i;
  const SKIP = "script,style,noscript,template,button,select,option,nav,footer,[role=button],[aria-hidden=true]";
  const PLATFORMS = [
    [/\bsteam\b/i, "Steam"],
    [/\bgog\b/i, "GOG"],
    [/\bepic\b/i, "Epic"],
    [/\b(ubisoft|uplay)\b/i, "Ubisoft"],
    [/\b(origin|ea ?app)\b/i, "EA"],
    [/\bbattle\.?net\b/i, "Battle.net"],
  ];
  const STORES = {
    "greenmangaming.com": "Green Man Gaming",
    "fanatical.com": "Fanatical",
    "humblebundle.com": "Humble",
    "indiegala.com": "IndieGala",
    "gamesplanet.com": "Gamesplanet",
    "gog.com": "GOG",
    "wingamestore.com": "WinGameStore",
    "gamebillet.com": "GameBillet",
    "voidu.com": "Voidu",
    "2game.com": "2game",
    "dlgamer.com": "DLGamer",
    "chrono.gg": "Chrono.gg",
    "itch.io": "itch.io",
  };

  const visible = (el) => !el.checkVisibility || el.checkVisibility({ visibilityProperty: true });
  const clean = (s) => s.replace(/\s+/g, " ").trim();

  /** Every element showing nothing but a key, with the key: text, or a read-only box's value. */
  const found = [];
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const s = clean(n.data).toUpperCase();
    const el = n.parentElement;
    if (s.length >= 15 && isKey(s) && !el.closest("script,style,noscript,template") && visible(el)) {
      if (!found.some((f) => f.el === el)) found.push({ el, key: s });
    }
  }
  for (const el of document.querySelectorAll("input, textarea")) {
    const s = clean(el.value ?? "").toUpperCase();
    if (isKey(s) && visible(el)) found.push({ el, key: s });
  }
  const keyEls = found.map((f) => f.el);
  const keysIn = (el) => keyEls.filter((k) => el.contains(k)).length;

  /** The key's row: the largest box around it holding no other key and not much else. */
  function rowOf(el) {
    let row = el;
    while (row.parentElement && row.parentElement !== document.body
      && keysIn(row.parentElement) === 1 && clean(row.parentElement.textContent).length < 400) {
      row = row.parentElement;
    }
    return row;
  }

  /** Text pieces inside `root` (in page order) that could be a name. */
  function names(root) {
    const out = [];
    const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let n = w.nextNode(); n; n = w.nextNode()) {
      const s = clean(n.data).replace(/:$/, "");
      const el = n.parentElement;
      if (s.length < 2 || s.length > 200 || !/\p{L}/u.test(s) || CHROME.test(s)) continue;
      if (isKey(s.toUpperCase()) || el.closest(SKIP)) continue;
      if (/^(\$|£|€)\s?\d|^\d+([.,]\d+)?\s?(\$|£|€)$/.test(s)) continue; // a price
      if (!visible(el)) continue;
      out.push({ text: s, node: n });
    }
    return out;
  }
  const before = (a, b) => !!(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);

  /** The DRM shown around `root`: a logo's alt or title, a class name, or text. */
  function platformIn(root) {
    const hints = [];
    const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let n = w.nextNode(); n; n = w.nextNode()) hints.push(n.data); // textContent runs words together
    for (const el of root.querySelectorAll("img, svg, [title], [aria-label], [class]")) {
      hints.push(el.getAttribute("alt"), el.getAttribute("title"), el.getAttribute("aria-label"),
        el.getAttribute("class"), el.getAttribute("src")?.split("/").pop());
    }
    const all = hints.filter(Boolean).join(" ").replace(/[_-]/g, " ");
    return PLATFORMS.find(([re]) => re.test(all))?.[1] ?? null;
  }

  const rows = keyEls.map(rowOf);
  const keys = found.map(({ el, key }, i) => {
    const row = rows[i];
    // The game: the first name in its row, else the nearest one above it.
    let name = names(row)[0]?.text;
    let group = row.parentElement;
    while (group && group !== document.body && rows.filter((r) => group.contains(r)).length < 2) {
      group = group.parentElement;
    }
    if (!name) {
      const above = names(group ?? document.body).filter((n) => before(n.node, el));
      name = above.at(-1)?.text;
    }
    // The bundle: rows sharing a box under a title, like a bundle's key list under its name. The
    // title can't be inside another item that has keys (that's a neighbouring bundle's name).
    let bundle = null;
    let region = row;
    if (group && group !== document.body) {
      const first = rows.find((r) => group.contains(r));
      for (let up = group, level = 0; up && up !== document.body && level < 3; up = up.parentElement, level++) {
        const item = (n) => [...up.children].find((c) => c.contains(n.node));
        const title = names(up).find((n) => before(n.node, first)
          && !rows.some((r) => item(n).contains(r))
          && !n.node.parentElement.closest("h1")); // the page's own title
        if (title) {
          bundle = title.text;
          region = up;
          break;
        }
      }
    }
    if (bundle === name) bundle = null;
    const platform = platformIn(row) ?? (region !== row ? platformIn(region) : null);
    return { name: name ?? "", key, platform, bundle };
  });

  const host = location.hostname.replace(/^www\./, "");
  const store = Object.entries(STORES).find(([h]) => host === h || host.endsWith("." + h))?.[1];
  return { url: location.href, source: store ?? null, keys };
})();
