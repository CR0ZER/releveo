<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/readme/banner-dark.svg">
    <img src="assets/brand/readme/banner-light.svg" alt="Releveo, tes comptes personnels tenus sur ton PC" width="100%">
  </picture>
</p>

<p align="center">
  Une application Windows pour tenir ses comptes, pensée pour le rituel du mois :<br>
  importer le relevé de la banque, vérifier, rapprocher.
</p>

<p align="center">
  <a href="https://github.com/CR0ZER/releveo/releases/latest">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/brand/readme/download-dark.svg">
      <img src="assets/brand/readme/download-light.svg" alt="Télécharger Releveo pour Windows" width="320">
    </picture>
  </a>
  <br>
  <sub>Gratuit et libre, sous licence MIT</sub>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/captures/releves-sombre.webp">
    <img src="docs/captures/releves.webp" alt="Le relevé de novembre dans Releveo : la frise des mois, le parcours du relevé (importé, catégoriser, pointer, rapprocher), les opérations du mois et la répartition des dépenses.">
  </picture>
</p>

<p align="center"><sub>Toutes les captures montrent un portefeuille inventé.</sub></p>

---

## Le relevé du mois, en quelques minutes

Chaque mois suit le même parcours, affiché en haut de la page : **importer** le relevé, **catégoriser** ce qui reste, **pointer**, puis **rapprocher**. Releveo dit où tu en es et ce qui manque.

- **Import des relevés bancaires** : OFX et QFX, QIF (banques, Quicken, Microsoft Money) et CSV, avec une correspondance des colonnes retenue pour chaque banque. Le compte est reconnu tout seul.
- **Aucun doublon** : une opération déjà saisie à la main est retrouvée et reliée, une échéance attendue est remplacée par la ligne de la banque.
- **Règles** : le libellé de la banque donne le tiers et la catégorie. Une règle se crée d'un clic droit sur une opération, avec l'aperçu de tout ce qu'elle touchera.
- **Rapprochement par relevé** : tu recopies l'ancien et le nouveau solde, Releveo fait le contrôle croisé. S'il y a un écart, il propose des pistes : opération en trop, montant dans le mauvais sens, chiffres inversés, doublon, opération manquante.

<table>
  <tr>
    <td width="50%"><img src="docs/captures/import.webp" alt="Import du relevé OFX de novembre : 4 opérations nouvelles et 25 déjà saisies, reliées sans doublon."></td>
    <td width="50%"><img src="docs/captures/rapprochement.webp" alt="Rapprochement du relevé : les soldes de la banque et de Releveo correspondent, 29 opérations à rapprocher."></td>
  </tr>
  <tr>
    <td align="center"><sub>Le relevé de la banque arrive sans doublon</sub></td>
    <td align="center"><sub>Les soldes de la banque et de Releveo, comparés</sub></td>
  </tr>
</table>

## Où va ton argent

**Analyse** filtre toutes tes opérations (période, comptes, catégories, tiers, montant, texte) et les répartit par catégorie, par tiers ou dans le temps, semaine par semaine jusqu'à l'année. Les filtres se gardent en favoris, et les rapports s'exportent en CSV ou en PDF, avec ou sans les montants.

<p align="center">
  <img src="docs/captures/analyse.webp" alt="Analyse des 12 derniers mois : entrées, sorties, bilan, et la répartition des dépenses par catégorie.">
</p>

La vue **Solde** trace la courbe d'un compte ou de tous, et signale les jours passés sous le découvert autorisé.

<p align="center">
  <img src="docs/captures/solde.webp" alt="Courbe du solde de tous les comptes sur quinze mois.">
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/captures/tableau-de-bord.webp" alt="Tableau de bord : soldes du jour, mois en cours, bilan des 12 derniers mois et échéances à venir."></td>
    <td width="50%"><img src="docs/captures/budget.webp" alt="Budget de novembre : dépensé par catégorie, reste ou dépassement, et dépenses hors budget."></td>
  </tr>
  <tr>
    <td align="center"><sub><strong>Tableau de bord</strong> : le mois en cours et les douze derniers</sub></td>
    <td align="center"><sub><strong>Budget</strong> par mois ou à l'année, avec le hors budget</sub></td>
  </tr>
</table>

## Et aussi

- **Échéances** : loyer, salaire, abonnements, avec des récurrences comme « le dernier vendredi du mois » et le report du week-end.
- **Ventilations** sur plusieurs catégories, **virements** entre comptes reliés des deux côtés.
- **Vérifier** : doublons probables, catégories dans le mauvais sens, virements sans contrepartie.
- **Drapeaux** de couleur, opérations **en attente** à approuver, **vue Année** dans les relevés.
- **Mode discret** : les soldes sont floutés, pour ouvrir ses comptes sans tout montrer.
- **Clavier** : pointer (`P`), modifier (`Entrée`), ajouter (`N`), importer (`I`), et la palette `Ctrl K` pour aller partout.
- **Thème** clair ou sombre, ou celui de Windows.

## Tu viens de HomeBank ?

Releveo reprend ton fichier `.xhb` en entier : comptes, opérations, catégories, tiers, tags, règles, échéances et budget. Un rapport compare les soldes de chaque compte, **identiques au centime** à ceux de HomeBank.

**Depuis Microsoft Money**, exporte chaque compte en QIF (Fichier, puis Exporter) et importe les fichiers l'un après l'autre : opérations, soldes, catégories, tiers et virements entre comptes sont repris.

La porte reste ouverte dans l'autre sens : Releveo exporte tout ton portefeuille au format HomeBank (vérifié par un aller-retour), en QIF par compte et en CSV pour Excel.

## Tes données restent chez toi

- **Tout est sur ton PC**, dans une base SQLite. Pas de compte à créer, pas de cloud, pas de connexion à ta banque.
- **Une seule connexion à Internet** : la recherche de mises à jour, qui n'envoie que la version de l'app. Elle se désactive dans les réglages.
- **Sauvegardes automatiques** chaque jour (dix jours gardés), dans le dossier de ton choix : OneDrive, clé USB… Une copie est faite avant chaque mise à jour et avant chaque restauration.
- **Mises à jour signées**, installées en un clic depuis l'app.

## Installer

1. Télécharge `Releveo_x.y.z_x64-setup.exe` depuis la [dernière version](https://github.com/CR0ZER/releveo/releases/latest).
2. Lance-le. Releveo n'a pas de certificat de signature Windows (payant) : la première fois, Windows affiche « Windows a protégé votre ordinateur ». Clique sur **Informations complémentaires**, puis **Exécuter quand même**.
3. L'installation se fait sans droits administrateur. Ensuite, les mises à jour arrivent toutes seules.

Désinstaller Releveo garde tes données.

## La suite

| Version | Contenu |
|---|---|
| **v1.0** | Tout ce que fait HomeBank, et le rituel du relevé |
| **v2.0** | Un mode IA **facultatif**, désactivé par défaut et entièrement local : catégorisation, récurrences, anomalies, prévision de fin de mois |
| **Ensuite** | L'IA complète, puis l'anglais et le multi-devises |

Le détail est dans le [plan de travail](docs/PLAN.md) et dans [IA locale](docs/IA_LOCALE.md).

---

## Développement

**Technologies** : Tauri 2 et Rust, React 19 et TypeScript, Tailwind CSS et shadcn/ui, TanStack Router et Query, SQLite.

```
src/                  Interface React
  components/         Composants (ui/ = shadcn, layout/, brand/)
  features/           Une page ou un domaine par dossier
  lib/                Utilitaires ; bindings.ts = types générés depuis le Rust
  dev/                Aperçu dans un navigateur, avec des portefeuilles inventés
src-tauri/            Coquille Tauri (fenêtre, commandes exposées à l'interface)
crates/
  releveo-core/       Logique métier (montants, soldes, récurrences…), testée sans interface
  releveo-db/         Base SQLite : migrations et requêtes
  releveo-import/     Imports et exports : HomeBank (.xhb), OFX, QIF, CSV
assets/brand/         Logo et icône (SVG)
docs/                 Documentation
scripts/              Vérification, publication, captures du README
```

### Prérequis (Windows)

- [Rust](https://rustup.rs/) (chaîne MSVC) et [Node.js](https://nodejs.org/) LTS
- Visual Studio Build Tools, charge de travail « Développement desktop en C++ »
- WebView2 (déjà présent sur Windows 11)
- ⚠️ **Smart App Control doit être désactivé** : il bloque les programmes que cargo compile (erreur `os error 4551`). Voir *Sécurité Windows → Contrôle des applications et du navigateur*.

### Commandes

```powershell
npm install          # dépendances de l'interface (active aussi le hook pre-push)
npm run app          # lance l'application en mode développement
npm run dev          # l'interface seule, dans un navigateur : http://localhost:1420/?apercu
npm run verify       # tout vérifier : interface, Rust, bindings
npx tauri build      # installeur Windows dans target/release/bundle/
```

- **Aperçu dans un navigateur** : `?apercu` charge le portefeuille des tests et ses cas particuliers, `?apercu=vitrine` celui des captures, `?apercu=vide` le premier lancement. Les données se régénèrent avec `cargo run -p releveo-import --example apercu_json`.
- **Captures du README** : `npm run dev`, puis `node scripts/captures.mjs`. Le script pilote Edge sans fenêtre et écrit `docs/captures/*.webp`.
- **Avant chaque push**, le hook `.githooks/pre-push` lance `npm run verify` : types, lint, format et tests de l'interface, format, clippy et tests Rust, bindings à jour. Si une étape échoue, le push est annulé. Cette vérification locale remplace la CI GitHub, qui ne se lance qu'à la main.

### Publier une version

GitHub Actions n'étant pas disponible, une version se prépare depuis le PC :

1. Sur `main`, changer le numéro de version dans `package.json`, `src-tauri/tauri.conf.json` et `Cargo.toml` (puis `npm install` et `cargo check` pour les fichiers de verrouillage), et le commiter.
2. `npm run release` construit l'installeur, le signe avec la clé des mises à jour et écrit `latest.json`. La clé n'est jamais dans le dépôt : `%USERPROFILE%\.tauri\releveo.key`, son mot de passe est demandé pendant la construction.
3. `npm run release -- --brouillon` crée la version en **brouillon** sur GitHub. Elle reste invisible jusqu'à sa publication à la main depuis la page des releases ; les apps installées la proposent ensuite d'elles-mêmes.

### Données

La base de l'application est dans `%APPDATA%\com.releveo.desktop\releveo.db`.

Aucune donnée financière réelle n'entre dans le dépôt : le `.gitignore` bloque les fichiers `.xhb`, `.db`, `.ofx`, `.qif`, `.csv` et `.pdf`, et le dossier `private/` sert aux fichiers de test personnels. Les tests et l'aperçu n'utilisent que des portefeuilles inventés.

### Documentation

[Plan de travail](docs/PLAN.md) · [Fonctionnalités de HomeBank](docs/HOMEBANK_FEATURES.md) · [Format des fichiers HomeBank](docs/FORMAT_XHB.md) · [IA locale](docs/IA_LOCALE.md) · [Charte graphique](docs/CHARTE.md) · [Direction de l'interface](docs/DESIGN.md)

## Licence

[MIT](LICENSE)
