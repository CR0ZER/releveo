// Prépare une version de Releveo depuis ce PC, sans GitHub Actions :
//   1. construit l'installeur et le signe avec la clé des mises à jour ;
//   2. écrit `latest.json`, le fichier que l'app lit pour savoir s'il y a du nouveau ;
//   3. avec `--brouillon`, crée la version en BROUILLON sur GitHub (invisible
//      tant qu'elle n'est pas publiée à la main depuis la page des releases).
//
// La clé privée n'est jamais dans le dépôt. Par défaut :
//   %USERPROFILE%\.tauri\releveo.key  (ou la variable TAURI_SIGNING_PRIVATE_KEY)
// Le mot de passe de la clé : variable TAURI_SIGNING_PRIVATE_KEY_PASSWORD, sinon
// il est demandé pendant la construction.
//
// Usage : npm run release            (construit et prépare)
//         npm run release -- --brouillon

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const REPO = "CR0ZER/releveo";
const root = join(import.meta.dirname, "..");
const conf = JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8"));
const version = conf.version;
const tag = `v${version}`;

const env = { ...process.env };
if (!env.TAURI_SIGNING_PRIVATE_KEY) {
  const key = join(homedir(), ".tauri", "releveo.key");
  if (!existsSync(key)) {
    console.error(`Clé de signature introuvable : ${key}`);
    console.error("Crée-la avec : npx tauri signer generate -w " + key);
    process.exit(1);
  }
  env.TAURI_SIGNING_PRIVATE_KEY = key;
}

console.log(`Construction de Releveo ${version}…`);
execFileSync("npx", ["tauri", "build", "--config", "src-tauri/tauri.release.conf.json"], {
  cwd: root,
  env,
  stdio: "inherit",
  shell: true,
});

const dir = join(root, "target/release/bundle/nsis");
const installer = `Releveo_${version}_x64-setup.exe`;
const signature = readFileSync(join(dir, `${installer}.sig`), "utf8").trim();
const latest = {
  version,
  notes: `Releveo ${version}`,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature,
      url: `https://github.com/${REPO}/releases/download/${tag}/${installer}`,
    },
  },
};
writeFileSync(join(dir, "latest.json"), JSON.stringify(latest, null, 2) + "\n");
console.log(`\nPrêt dans ${dir} : ${installer} et latest.json`);

if (process.argv.includes("--brouillon")) {
  execFileSync(
    "gh",
    [
      "release",
      "create",
      tag,
      join(dir, installer),
      join(dir, "latest.json"),
      "--repo",
      REPO,
      "--draft",
      "--title",
      `Releveo ${version}`,
      "--notes",
      `Releveo ${version}`,
    ],
    { cwd: root, stdio: "inherit" },
  );
  console.log(`\nBrouillon ${tag} créé : relis-le et publie-le depuis la page des releases.`);
} else {
  console.log("Pour créer le brouillon sur GitHub : npm run release -- --brouillon");
}
