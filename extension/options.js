const api = globalThis.browser ?? chrome;
const code = document.getElementById("code");

api.storage.local.get("code").then((s) => { code.value = s.code ?? ""; });
document.querySelector("form").addEventListener("submit", async (e) => {
  e.preventDefault();
  await api.storage.local.set({ code: code.value.trim() });
  const r = await api.runtime.sendMessage({ path: "/hello" });
  document.getElementById("status").textContent = r.text;
});
