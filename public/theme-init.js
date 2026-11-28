// Applique le thème avant le premier affichage, pour éviter un flash blanc.
// Script externe (et non en ligne) pour respecter la politique de sécurité (CSP).
(() => {
  const t = localStorage.getItem("releveo.theme");
  const dark =
    t === "dark" || (t !== "light" && matchMedia("(prefers-color-scheme: dark)").matches);
  if (dark) document.documentElement.classList.add("dark");
})();
