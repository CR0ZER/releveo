# Releveo

Application de bureau Windows pour gérer ses comptes personnels : une alternative moderne à HomeBank. Les données restent sur le PC.

> **[Télécharger la dernière version](https://github.com/CR0ZER/releveo/releases/latest)** (Windows 11, 64 bits). Suite prévue : voir le [plan de travail](docs/PLAN.md).

## Documentation

- [Plan de travail](docs/PLAN.md)
- [Inventaire des fonctionnalités de HomeBank](docs/HOMEBANK_FEATURES.md)
- [IA locale](docs/IA_LOCALE.md)
- [Charte graphique](docs/CHARTE.md)
- [Direction UI / UX](docs/DESIGN.md)

## Technologies

Tauri 2 · Rust · React 19 + TypeScript · Tailwind CSS + shadcn/ui · TanStack Router & Query · SQLite

## Organisation du dépôt

```
src/                  Interface React
  components/         Composants (ui/ = shadcn, layout/, brand/)
  features/           Une page ou un domaine par dossier
  hooks/              Hooks React partagés
  lib/                Utilitaires ; bindings.ts = types générés depuis le Rust
  routes/             Navigation
src-tauri/            Coquille Tauri (fenêtre, commandes exposées à l'interface)
crates/
  releveo-core/       Logique métier (montants, soldes, règles…), testée sans interface
  releveo-db/         Base SQLite : migrations et requêtes
  releveo-import/     Imports : HomeBank (.xhb), OFX, QIF, CSV
assets/brand/         Logo et icône (SVG)
docs/                 Documentation
```

## Développement

### Prérequis (Windows)

- [Rust](https://rustup.rs/) (chaîne MSVC)
- [Node.js](https://nodejs.org/) LTS
- Visual Studio Build Tools, charge de travail « Développement desktop en C++ »
- WebView2 (déjà présent sur Windows 11)
- ⚠️ **Smart App Control doit être désactivé** : il bloque les programmes que cargo compile (erreur `os error 4551`). Voir *Sécurité Windows → Contrôle des applications et du navigateur*.

### Commandes

```powershell
npm install          # dépendances de l'interface
npm run app          # lance l'application en mode développement
npm run check        # interface : types, lint, format, tests
cargo test           # Rust : tests (régénère aussi src/lib/bindings.ts)
npm run verify       # tout vérifier (interface + Rust + bindings)
npx tauri build      # installeur Windows dans target/release/bundle/
```

### Vérification avant chaque push

`npm install` active un hook git (`.githooks/pre-push`) qui lance `npm run verify` avant chaque `git push` : types, lint, format et tests de l'interface, format, clippy et tests Rust, bindings à jour. Si une étape échoue, le push est annulé.

Cette vérification locale remplace la CI GitHub, qui ne se lance que manuellement (quota gratuit de GitHub Actions épuisé). En cas d'urgence : `git push --no-verify`.

### Données

La base de l'application est créée dans `%APPDATA%\com.releveo.desktop\releveo.db`.

Aucune donnée financière réelle ne doit entrer dans le dépôt : le `.gitignore` bloque les fichiers `.xhb`, `.db`, `.ofx`, `.qif`, `.csv` et `.pdf`. Le dossier `private/` est ignoré et sert à poser tes fichiers de test personnels.

### Méthode de travail

Une branche par fonctionnalité, une Pull Request, la vérification locale au vert, puis merge dans `main` après validation. `main` n'est jamais cassée.

## Licence

[MIT](LICENSE)
