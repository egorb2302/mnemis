(() => {
  const root = document.documentElement;
  const system = matchMedia("(prefers-color-scheme: dark)");
  const key = "mnemis.appearance";
  function apply(value) {
    const mode = value === "dark" || value === "system" ? value : "light";
    const dark = mode === "system" ? system.matches : mode === "dark";
    const changed = root.dataset.appearance !== mode;
    root.dataset.appearance = mode;
    root.dataset.theme = dark ? "dark" : "light";
    if (changed) document.dispatchEvent(new Event("appearancechange"));
    const meta = document.querySelector('meta[name="theme-color"]');
    if (meta) meta.content = dark ? "#0a0a0c" : "#f7f7fb";
    for (const select of document.querySelectorAll("select[data-appearance]"))
      select.value = mode;
  }
  let saved;
  try { saved = localStorage.getItem(key); } catch {}
  apply(saved);
  system.addEventListener("change", () => apply(root.dataset.appearance));
  addEventListener("storage", event => {
    if (event.key === key || event.key === null) apply(event.newValue);
  });
  document.addEventListener("change", event => {
    if (!event.target.matches("select[data-appearance]")) return;
    apply(event.target.value);
    try { localStorage.setItem(key, root.dataset.appearance); } catch {}
  });
  document.addEventListener("DOMContentLoaded", () => apply(root.dataset.appearance));
})();
