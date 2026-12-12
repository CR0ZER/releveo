#!/usr/bin/env node
/*
 * Captures d'écran du README, prises sur le portefeuille VITRINE de l'aperçu
 * (`?apercu=vitrine`, entièrement inventé), jamais sur de vraies données.
 *
 *   1. lancer l'interface seule : `npm run dev` (port 1420)
 *   2. `node scripts/captures.mjs` (ou `node scripts/captures.mjs releves analyse`)
 *
 * Pilote Microsoft Edge sans fenêtre par le protocole DevTools : chaque écran
 * est capturé en 1440 × 900 (résolution × 2), puis posé dans une fenêtre aux
 * coins arrondis avec une ombre, sur fond transparent (lisible sur GitHub en
 * clair comme en sombre). Résultat : docs/captures/*.webp.
 */
import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";

const APP = "http://localhost:1420";
const OUT = resolve("docs/captures");
const EDGE = "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe";
const PORT = 9333;
const W = 1440;
const H = 900;
const SCALE = 2;
const PAD = 36; // marge autour de la fenêtre, pour l'ombre

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/* --- Écrans ------------------------------------------------------------- */

// Petits outils exécutés dans la page : cliquer un bouton par son texte,
// en l'attendant jusqu'à 10 s.
const helpers = `
  window.__btn = async (text) => {
    for (let i = 0; i < 100; i++) {
      const all = [...document.querySelectorAll('button,[role=tab],[role=radio],a')];
      const el = all.find((b) => b.textContent.trim() === text)
        ?? all.find((b) => b.textContent.trim().startsWith(text));
      if (el) return el.click();
      await new Promise((r) => setTimeout(r, 100));
    }
    throw new Error('bouton introuvable : ' + text);
  };
  window.__select = (label, value) => {
    const el = document.querySelector('select[aria-label="' + label + '"]');
    if (!el) throw new Error('liste introuvable : ' + label);
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(el, value);
    el.dispatchEvent(new Event('change', { bubbles: true }));
  };
  window.__fill = (suffix, value) => {
    const el = document.querySelector('[role=dialog] input[id$="-' + suffix + '"]');
    if (!el) throw new Error('champ introuvable : ' + suffix);
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(el, value);
    for (const type of ['input', 'change', 'blur'])
      el.dispatchEvent(new Event(type, { bubbles: true }));
  };
`;

// Soldes du compte courant de la vitrine, pour remplir le rapprochement.
const vitrine = JSON.parse(readFileSync(resolve("src/dev/vitrine.json"), "utf8"));
const euros = (cents) =>
  (cents / 100).toLocaleString("fr-FR", { minimumFractionDigits: 2 }).replace(/\s/g, " ");
const reconciled = euros(vitrine.accounts[0].balanceReconciled);
const bank = euros(vitrine.bankCheck.bankBalance);

const SHOTS = [
  { name: "releves", path: "/", theme: "light" },
  { name: "releves-sombre", path: "/", theme: "dark" },
  {
    name: "rapprochement",
    path: "/",
    theme: "light",
    run: [
      `__btn("Rapprocher un relevé")`,
      `__fill("startOn", "2026-10-31")`,
      `__fill("startBalance", "${reconciled}")`,
      `__fill("endOn", "2026-11-30")`,
      `__fill("endBalance", "${bank}")`,
    ],
    wait: 1500,
  },
  {
    name: "import",
    path: "/",
    theme: "light",
    run: [`__btn("Importer un relevé")`],
    wait: 1500,
  },
  { name: "tableau-de-bord", path: "/tableau-de-bord", theme: "light" },
  { name: "analyse", path: "/analyse", theme: "light" },
  {
    name: "solde",
    path: "/analyse",
    theme: "light",
    run: [`__btn("Solde")`, `__select("Compte", "")`, `__select("Période", "all")`],
    height: 640,
  },
  { name: "budget", path: "/budget", theme: "light" },
];

/* --- Protocole DevTools ------------------------------------------------- */

async function connect(wsUrl) {
  const ws = new WebSocket(wsUrl);
  await new Promise((ok, ko) => {
    ws.onopen = ok;
    ws.onerror = ko;
  });
  let id = 0;
  const pending = new Map();
  ws.onmessage = (m) => {
    const msg = JSON.parse(m.data);
    if (msg.id && pending.has(msg.id)) {
      const { ok, ko } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) ko(new Error(msg.error.message));
      else ok(msg.result);
    }
  };
  const send = (method, params = {}) =>
    new Promise((ok, ko) => {
      pending.set(++id, { ok, ko });
      ws.send(JSON.stringify({ id, method, params }));
    });
  return { send, close: () => ws.close() };
}

async function evaluate(cdp, expression) {
  const r = await cdp.send("Runtime.evaluate", { expression, awaitPromise: true });
  if (r.exceptionDetails) {
    throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
  }
  return r.result.value;
}

async function load(cdp, url) {
  await cdp.send("Page.navigate", { url });
  for (let i = 0; i < 50; i++) {
    await sleep(100);
    if ((await evaluate(cdp, "document.readyState")) === "complete") break;
  }
}

/* --- Capture ------------------------------------------------------------ */

async function shoot(cdp, shot) {
  const h = shot.height ?? H;
  await cdp.send("Emulation.setDeviceMetricsOverride", {
    width: W,
    height: h,
    deviceScaleFactor: SCALE,
    mobile: false,
  });
  await cdp.send("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-reduced-motion", value: "reduce" }],
  });
  // L'horloge de la page est figée au 30 novembre 2026, le « jour » du
  // portefeuille vitrine : le mois en cours est celui des données.
  const boot = `localStorage.setItem("releveo.theme", "${shot.theme}");
    localStorage.setItem("releveo.mises-a-jour.auto", "non");
    (() => {
      const RealDate = Date;
      const shift = new RealDate(2026, 10, 30, 15, 0, 0).getTime() - RealDate.now();
      class FixedDate extends RealDate {
        constructor(...args) {
          super(...(args.length ? args : [RealDate.now() + shift]));
        }
        static now() {
          return RealDate.now() + shift;
        }
      }
      window.Date = FixedDate;
    })();`;
  const { identifier } = await cdp.send("Page.addScriptToEvaluateOnNewDocument", {
    source: boot,
  });
  await load(cdp, `${APP}${shot.path}?apercu=vitrine`);
  // La page est prête quand son titre est affiché.
  for (let i = 0; i < 100; i++) {
    if (await evaluate(cdp, "!!document.querySelector('main h1')")) break;
    await sleep(100);
  }
  await sleep(800);
  await evaluate(cdp, helpers);
  for (const step of shot.run ?? []) {
    await evaluate(cdp, `(async () => { await ${step}; })()`);
    await sleep(500);
  }
  await sleep(shot.wait ?? 600);
  // Ni curseur de saisie ni anneau de focus sur l'image.
  await evaluate(cdp, "document.activeElement?.blur?.()");
  const raw = await cdp.send("Page.captureScreenshot", { format: "png" });
  await cdp.send("Page.removeScriptToEvaluateOnNewDocument", { identifier });

  // Mise en cadre : la capture dans une fenêtre arrondie, fond transparent.
  const dark = shot.theme === "dark";
  const frame = `<!doctype html><html><body style="margin:0;background:transparent">
    <div style="padding:${PAD}px">
      <img src="data:image/png;base64,${raw.data}" style="display:block;width:${W}px;height:${h}px;
        border-radius:10px;
        box-shadow:0 0 0 1px ${dark ? "rgb(255 255 255 / 0.10)" : "rgb(14 27 61 / 0.10)"},
          0 18px 40px -12px rgb(14 27 61 / 0.30), 0 4px 10px -4px rgb(14 27 61 / 0.12)">
    </div></body></html>`;
  await cdp.send("Emulation.setDeviceMetricsOverride", {
    width: W + 2 * PAD,
    height: h + 2 * PAD,
    deviceScaleFactor: SCALE,
    mobile: false,
  });
  await cdp.send("Emulation.setDefaultBackgroundColorOverride", {
    color: { r: 0, g: 0, b: 0, a: 0 },
  });
  const tree = await cdp.send("Page.getFrameTree");
  await cdp.send("Page.setDocumentContent", { frameId: tree.frameTree.frame.id, html: frame });
  await sleep(400);
  const framed = await cdp.send("Page.captureScreenshot", { format: "webp", quality: 92 });
  await cdp.send("Emulation.setDefaultBackgroundColorOverride", {});
  const file = join(OUT, `${shot.name}.webp`);
  writeFileSync(file, Buffer.from(framed.data, "base64"));
  console.log(`  ${shot.name}.webp`);
}

/* --- Lancement ---------------------------------------------------------- */

const only = process.argv.slice(2);
const shots = only.length ? SHOTS.filter((s) => only.includes(s.name)) : SHOTS;

try {
  await fetch(APP);
} catch {
  console.error(`L'interface ne répond pas sur ${APP} : lance d'abord \`npm run dev\`.`);
  process.exit(1);
}

mkdirSync(OUT, { recursive: true });
const profile = mkdtempSync(join(tmpdir(), "releveo-captures-"));
const edge = spawn(
  EDGE,
  [
    "--headless=new",
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${profile}`,
    "--hide-scrollbars",
    "--no-first-run",
    "--force-color-profile=srgb",
    "about:blank",
  ],
  { stdio: "ignore" },
);

try {
  let target;
  for (let i = 0; i < 50 && !target; i++) {
    await sleep(200);
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
      target = list.find((t) => t.type === "page");
    } catch {
      /* Edge démarre encore */
    }
  }
  if (!target) throw new Error("Edge n'a pas démarré");
  const cdp = await connect(target.webSocketDebuggerUrl);
  await cdp.send("Page.enable");
  await cdp.send("Runtime.enable");
  console.log(`Captures dans ${OUT} :`);
  for (const shot of shots) await shoot(cdp, shot);
  cdp.close();
} finally {
  // Le processus lancé passe la main à d'autres, qui tiennent le profil
  // temporaire : on arrête tous les Edge de ce profil, et eux seulement.
  edge.kill();
  spawnSync(
    "powershell",
    [
      "-NoProfile",
      "-Command",
      `Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object CommandLine -like '*${basename(profile)}*' | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }`,
    ],
    { stdio: "ignore" },
  );
  try {
    rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 500 });
  } catch {
    console.warn(`Profil temporaire laissé en place : ${profile}`);
  }
}
process.exit(0);
