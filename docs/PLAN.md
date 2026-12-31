# Plan de travail — Releveo

> Application de bureau Windows de gestion de comptes personnels, qui remplace HomeBank.
> Documents liés : [HOMEBANK_FEATURES.md](HOMEBANK_FEATURES.md) (inventaire des fonctionnalités) · [IA_LOCALE.md](IA_LOCALE.md) (IA locale) · [CHARTE.md](CHARTE.md) (charte graphique).
> Rédigé le 28/11/2026.

---

## Méthode de travail

- **Une branche par fonctionnalité** (`feat/…`, `fix/…`). `main` n'est jamais cassée.
- À la fin de chaque fonctionnalité, je te **présente** le résultat : ce qui a été fait, captures ou démo, tests passés. Une Pull Request GitHub est possible si tu veux relire le code.
- **Tu valides, puis je merge** dans `main`. Sans validation, pas de merge.
- La documentation et les petites corrections vont directement sur `main`.
- La **logique métier est testée automatiquement** (soldes, imports, récurrences, règles…). Avant chaque push, une vérification locale automatique (`npm run verify`) contrôle formatage, lint et tests ; la CI GitHub ne se lance qu'à la main, faute de quota gratuit.
- **Aucune donnée financière réelle dans le dépôt** : `*.xhb`, `*.db`, `*.ofx`, `*.qif` et `*.csv` bancaires sont ignorés par git. Les tests utilisent des données fictives.

---

## Étape 0 — Préparer ton PC ✅ fait

Constaté sur ta machine : Git ✅, WebView2 ✅ (v158), **Rust ❌, Node.js ❌, outils de compilation C++ ❌**.

Commandes à lancer dans PowerShell, une par une :

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```
```powershell
winget install Rustlang.Rustup
```
```powershell
winget install OpenJS.NodeJS.LTS
```
```powershell
winget install GitHub.cli
```

⚠️ **Smart App Control** (Windows 11) doit être **désactivé** : il bloque tous les petits programmes que cargo compile pendant le build (erreur `os error 4551`). Réglage : *Sécurité Windows → Contrôle des applications et du navigateur → Paramètres de Smart App Control*.

Ensuite, **redémarre le PC** pour que les chemins soient pris en compte. Je vérifierai moi-même que tout répond (`rustc`, `cargo`, `node`, `npm`) avant de commencer.

En parallèle : fais une **copie de ton fichier HomeBank `.xhb`** (il servira à l'étape 2 et restera hors du dépôt).

---

## Étape 1 — Fondations · branche `feat/squelette` ✅ terminée (PR #1, #2)

**But** : une app qui démarre, propre, avec toute l'architecture en place.

### Architecture du dépôt
```
releveo/
├── src/                     # Interface React + TypeScript
│   ├── components/          # Composants (shadcn/ui personnalisés)
│   ├── features/            # Un dossier par domaine : comptes, opérations, rapports…
│   ├── lib/                 # Appels au cœur Rust (bindings générés), utilitaires
│   └── routes/              # Pages
├── src-tauri/               # Coquille Tauri : fenêtre, commandes exposées à l'UI
├── crates/
│   ├── releveo-core/        # Logique métier pure Rust (modèle, soldes, règles…), testable sans UI
│   ├── releveo-db/          # SQLite : schéma, migrations, requêtes
│   └── releveo-import/      # Imports : .xhb, OFX/QFX, QIF, CSV
├── docs/                    # Documentation (les .md actuels y seront rangés)
└── .github/workflows/       # Intégration continue
```

Séparer le cœur Rust de la coquille Tauri permet de tester toute la logique sans lancer l'app. Cela prépare aussi l'IA, qui appellera ces mêmes fonctions.

### Choix techniques
| Sujet | Choix |
|---|---|
| App | Tauri 2 |
| Interface | React 19 + TypeScript + Vite |
| Style | Tailwind CSS + shadcn/ui, thème clair et sombre |
| Navigation | TanStack Router |
| Données côté UI | TanStack Query (cache, rechargement) |
| Tableaux | TanStack Table + virtualisation |
| Graphiques | Recharts (ECharts si besoin de plus) |
| Lien Rust ↔ TypeScript | **tauri-specta** : les types TypeScript sont **générés depuis le Rust**, donc aucun décalage possible entre les deux |
| Base de données | SQLite (rusqlite, embarqué) + migrations versionnées |
| Montants | Entiers en **centimes** (`i64`), jamais de nombres à virgule |
| Qualité | rustfmt, clippy, ESLint, Prettier ; tests `cargo test` + Vitest |
| CI | GitHub Actions sur Windows |

### Livrables
- [x] Projet Tauri + React initialisé, qui démarre
- [x] Les 3 crates Rust créés et branchés
- [x] Base SQLite créée automatiquement dans `%APPDATA%\com.releveo.desktop\releveo.db`, migrations en place
- [x] Bindings TypeScript générés automatiquement
- [x] **Coquille visuelle** : barre latérale (comptes), zone principale, barre de titre, thème clair/sombre, palette de commandes `Ctrl+K`
- [x] Charte visuelle de base : couleurs, typographie, espacements, couleurs dépense/revenu
- [x] `.gitignore` qui protège les données financières
- [x] CI GitHub : lint + tests + build
- [x] README : comment lancer le projet

**Présentation** : je te montre l'app vide qui démarre et le thème. Tu valides le style avant qu'on construise dessus.

---

## Étape 2 — Modèle de données + import HomeBank · `feat/modele-donnees`, puis `feat/import-xhb` ✅ terminée (PR #3, #4 ; soldes vérifiés identiques à HomeBank)

**But** : tes vraies données dans Releveo, avec des soldes **identiques au centime** à ceux de HomeBank.

- [x] Schéma complet de la base : portefeuille, devises, comptes, tiers, catégories (2 niveaux), tags, opérations, ventilations, virements liés, modèles et planifications, règles d'affectation, budget, filtres favoris
- [x] Champs prévus dès maintenant pour l'IA : **libellé brut conservé**, **origine de la catégorie** (manuelle, règle, IA) et sa confiance
- [x] Calcul des **4 soldes** (rapproché, pointé, aujourd'hui, futur), testé automatiquement
- [x] **Lecteur `.xhb`** : analyse de la structure à partir de ton fichier, puis import complet
- [x] **Rapport de vérification** après import : nombre d'éléments importés et soldes par compte, à comparer avec HomeBank
- [x] Tests avec un `.xhb` fictif (le fichier d'exemple de HomeBank ou un fichier généré)

**Présentation** : on compare ensemble les soldes de chaque compte entre HomeBank et Releveo.

---

## Étape 3 — MVP, utilisation au quotidien ✅ terminée (PR #5 à #8)

Construite autour de ta façon de travailler : un relevé par mois, pointé ligne par ligne, puis rapproché.

- [x] **Relevés** : frise des mois, parcours du relevé (à catégoriser, à pointer, rapprocher), registre du mois, dépenses par catégorie
- [x] **Pointage par sélection**, à la manière de HomeBank : clic, Ctrl, Maj, flèches, total de la sélection, clic droit, raccourcis (P, Entrée, Suppr, N)
- [x] **Rapprochement** de la sélection, opérations rapprochées verrouillées ; un mois n'est rapproché que si toutes ses opérations le sont
- [x] **Saisie** : ajouter, modifier, supprimer une opération, tiers retrouvé avec sa catégorie et son paiement par défaut
- [x] **Référentiels** : catégories (2 niveaux), tiers et tags ; créer, renommer, masquer, fusionner, supprimer ce qui ne sert pas
- [x] **Comptes** : créer, modifier, ranger, clôturer, supprimer un compte vide ; partir de zéro sans HomeBank
- [x] **Sauvegardes** : copie automatique quotidienne (10 gardées depuis la PR #20, remplacée à chaque fermeture), copie manuelle, restauration après sauvegarde de l'état actuel

Reporté à l'étape 4 (bloc `feat/saisie-avancee`) : saisie des **ventilations** et des **virements**, **édition multiple**, **recherche** dans les opérations.

---

## Étape 4 — MVP, le relevé du mois en quelques minutes ✅ terminée (PR #9 à #13)

**But** : ton rituel mensuel devient « importer l'OFX, vérifier, rapprocher ». Releveo reconnaît les doublons, catégorise tout seul ce qu'il connaît, et attend les échéances prévues.

Dans cet ordre, parce que chaque bloc profite du précédent :

| Branche | Contenu |
|---|---|
| `feat/import-bancaire` | Import **OFX/QFX** d'abord (format des banques françaises), puis QIF et CSV avec **mappeur de colonnes** mémorisé par banque. Compte reconnu tout seul (numéro du compte dans le fichier). **Aperçu avant import** : nouvelles lignes, doublons écartés (identifiant de transaction, sinon date + montant + libellé), opérations déjà saisies à la main retrouvées et reliées au lieu d'être dupliquées. **Solde de fin du relevé** conservé et comparé au solde pointé dans le parcours du relevé. Libellé brut de la banque conservé. **Reprise d'un historique Microsoft Money** (pour tes parents) par son export QIF : dates à la française ou à l'américaine, ventilations, virements entre comptes. En attente d'un export réel de leur Money |
| `feat/regles` | Écran des règles d'affectation (celles de HomeBank sont déjà importées) : texte, regex, montant ; « si vide » ou « écraser » ; ordre. Appliquées à l'import et à la demande sur une sélection. **« Créer une règle à partir de cette opération »** au clic droit, avec l'aperçu des opérations concernées |
| `feat/planifiees` | Page **Échéances** : modèles et opérations récurrentes (déjà importés de HomeBank), « dernier vendredi du mois », report du week-end, insertion au démarrage, retards. À l'import, une ligne qui correspond à une échéance attendue la remplace au lieu de s'y ajouter |
| `feat/saisie-avancee` | Reste de l'étape 3 : saisie des **ventilations** et des **virements**, **édition multiple** (catégorie, tiers, statut sur toute une sélection), **recherche** dans les opérations |

Avancement : **étape 4 terminée**.
- PR #9, import OFX : aperçu, doublons, opérations reliées, devinettes de tiers et de catégorie, solde de la banque comparé au solde pointé, colonne Description dans le registre.
- PR #10, import QIF et CSV : QIF des banques, de Quicken et de Microsoft Money (plusieurs comptes, catégorie du fichier reprise) ; CSV avec correspondance des colonnes retenue par banque ; pas de doublon au réimport.
- PR #11, règles : liste ordonnée dans les réglages, fenêtre avec aperçu en direct des opérations concernées, « Créer une règle… » au clic droit sur une opération, « Appliquer les règles » sur une sélection.
- PR #12, échéances : création (y compris depuis une opération), « le dernier vendredi du mois », report du week-end, nombre de fois ; ajout au registre à l'ouverture ; à l'import, une ligne remplace l'échéance attendue. Tu n'en as pas dans HomeBank et ne comptes pas t'en servir : la page reste pour d'autres utilisateurs.
- PR #13, saisie avancée : ventilations et virements entre comptes (saisie et modification, l'autre moitié arrive « à pointer » sur son compte), modification de plusieurs opérations, recherche dans toutes les opérations.
- Reste pour Money : l'essai sur un vrai export des parents.
- Idées pour les règles, pas demandées pour l'instant : montant approximatif (« entre 38 € et 42 € »), condition sur le compte, catégorie modifiable dans l'aperçu de l'import.


---

## Étape 5 — MVP, analyse, puis bascule

| Branche | Contenu |
|---|---|
| `feat/vue-annuelle` | **Les comptes à l'année** : les 12 mois côte à côte, pour un compte ou pour tous. Pour chaque mois : entrées, sorties, épargne du mois, solde de fin ; soldes de début et de fin d'année. Tableau des catégories par mois, avec le total et la moyenne de l'année. Année précédente ou suivante d'un clic, comparaison avec l'année d'avant, un mois cliqué ouvre son relevé |
| `feat/tableau-de-bord` | Accueil : soldes, donut des dépenses, évolution mensuelle, échéances à venir |
| `feat/filtres` | Filtre avancé (inclure/exclure par compte, catégorie, tiers, tag, statut, montant, texte), périodes prédéfinies |
| `feat/statistiques` | Rapport Statistiques : par catégorie, tiers, tag, mois… ; tableau, barres, donut ; exploration des sous-catégories ; détail des opérations |
| `feat/budget` | Budget par catégorie (mensuel ou par mois), **par année** (amélioration par rapport à HomeBank), rapport budget avec la ligne « hors budget » |
| `feat/export` | **Porte de sortie**, avant d'arrêter HomeBank : export **CSV** (toutes les opérations ou le filtre en cours, séparateur et format des montants au choix, lisible par Excel), **QIF** (repris par la plupart des logiciels de comptes), **XHB** (portefeuille HomeBank complet, vérifié par un aller-retour : export puis réimport donnent les mêmes soldes au centime). Choix du **dossier des sauvegardes** (OneDrive, clé USB) pour une copie hors du PC |
| `feat/installeur` | Installeur Windows (`.exe`), icône, **mises à jour automatiques** via les releases GitHub |

Avancement :
- PR #14, vue annuelle : dans Relevés, bouton « Année ». Bilan signé de l'année en tête, soldes au 1er janvier et en fin de période ; mois par mois (entrées, sorties, bilan) ; catégories mois par mois avec sous-catégories à déplier et écart avec l'année d'avant. Montants sans signe, en vert léger pour l'argent qui rentre et en orange léger pour celui qui sort. Version allégée à ta demande (pas de moyennes ni de solde mois par mois).

- PR #15, tableau de bord : deuxième onglet (Relevés reste la page d'ouverture). Soldes du jour, mois en cours (bilan, boutons « à catégoriser » et « à pointer » qui ouvrent le relevé filtré, où est parti l'argent), bilan des 12 derniers mois en barres, échéances à venir s'il y en a. Graphique fait maison, sans librairie ; une librairie (Recharts) sera envisagée pour les statistiques et les rapports de la v1.0.

- PR #16, filtre avancé : la page Analyse filtre les opérations (période, comptes, catégories, tiers, sens, statut, montant, texte, virements) et donne leurs totaux ; un clic ouvre l'opération dans son mois. Une ventilation ne compte que pour ses lignes de la catégorie filtrée. Pas de filtre par tag pour l'instant.

- PR #17, statistiques : bloc Répartition sur la page Analyse (catégories avec sous-catégories, tiers, mois ; sorties ou entrées ; un clic resserre le filtre). Barres plutôt que donut. Liste des opérations repliée par défaut.
- PR #18, hors plan : barres de défilement aux couleurs de l'app (clair et sombre).

- PR #19, budget : par catégorie principale de dépense, par mois ou par an (réparti sur 12 mois), vues Mois et Année (trait « où tu devrais en être »), hors budget, montant proposé d'après la moyenne des 12 derniers mois. Tu n'en avais pas dans HomeBank et ne comptes pas forcément t'en servir.

- PR #20, export : HomeBank (.xhb, tout le portefeuille, vérifié par un aller-retour au centime, y compris sur une copie de tes vraies données), QIF par compte, CSV pour Excel (tout depuis les Réglages, ou le filtre en cours depuis Analyse ; point-virgule et virgule décimale, sans choix de format pour rester simple). Dossier des sauvegardes au choix (OneDrive, clé USB), avec repli sur le dossier par défaut si la clé est débranchée. À ta demande, la copie automatique du jour est remplacée à chaque fermeture (elle contient tout le travail de la journée) et 10 jours sont gardés au lieu de 30.

- PR #21, installeur et mises à jour : installeur NSIS en français, sans droits administrateur, qui garde les données à la désinstallation. Mises à jour signées (ta clé, rangée hors du dépôt) depuis les releases GitHub : bandeau « nouvelle version », sauvegarde avant installation, recherche et réglage dans À propos. GitHub Actions étant indisponible, la publication se fait en local : `npm run release`, puis `npm run release -- --brouillon` crée la version en brouillon, publiée à la main. Pas de certificat de signature Windows (payant) : avertissement SmartScreen à la première installation seulement.

**v0.1.0 publiée le 1er décembre 2026**, puis **v0.1.1** le 2 décembre pour tester la mise à jour automatique : bandeau, sauvegarde, installation et redémarrage fonctionnent. **Étape 5 terminée.**

### Retours d'usage, après la v0.1

- PR #22, règle de virement : une règle peut faire d'une opération un virement vers un autre compte ; l'opération inverse déjà présente est reliée, sinon créée (pas de doublon à l'import du relevé de l'autre compte). Publiée en **v0.2.0**.
- PR #23, rapprochement par relevé : bouton principal « Rapprocher un relevé » (dates et soldes de début et de fin, entrées et sorties de la période, contrôle croisé, pistes pour un écart : en trop, mauvais sens, chiffres inversés, manquante ou datée hors du relevé, doublon), puis rapprochement de toute la période. « Importer un relevé » devient le bouton secondaire ; le bouton Catégoriser / Pointer disparaît. Publiée en **v0.3.0**.
- PR #24, interrupteur **Mois | Année** dans Relevés, à la place du bouton « Année » : en mode Année, la frise montre les années, et les totaux, les opérations et les catégories (comparées à l'année précédente) passent à l'année. Le tableau des 12 mois de la PR #14 est supprimé (doublon avec Analyse). Publiée en **v0.3.0**.
- PR #25, correctif : l'ancien solde du rapprochement est celui de sa date (solde en fin de journée, comme sur le relevé), le relevé couvre les jours suivants ; les fenêtres ne dépassent plus de l'écran quand l'app n'est pas en plein écran. Publiée en **v0.3.1**.
- PR #26, démarrage : quand la base vient d'une version plus récente de Releveo, l'app s'ouvre quand même sur un écran « Mets Releveo à jour » (installer la mise à jour, ou télécharger la dernière version) ; la base n'est pas touchée. Toute autre erreur d'ouverture est aussi expliquée. Publiée en **v0.3.2**.

🎉 **Fin du MVP : tu peux arrêter HomeBank.** Publication de la **v0.1.0**.

---

## Versions

| Version | Contenu |
|---|---|
| **v0.1.0** | Fin du MVP (étape 5) : Releveo remplace HomeBank |
| **v1.0** | Étape 6 : le reste des fonctionnalités de HomeBank, **sans IA** ✅ publiée le 13/12/2026 |
| **v2.0** | Étape 7 : l'**IA légère** (statistiques en Rust, sans le mot « IA » dans l'interface), intégrée et active par défaut |
| **v3** | Étape 8 : l'**IA complète** (modèle de langage), après une phase de conception, téléchargée à la demande |
| **après** | Étape 9 : **langues et devises** (anglais, multi-devises) |

**Principe** (décidé le 30/11/2026, revu le 13/12/2026) : l'installeur reste léger. L'**IA légère** est intégrée à l'app et active par défaut, avec un interrupteur pour la couper : rien à télécharger, elle tourne sur tout PC sous Windows 11. Dans l'interface, elle ne s'appelle pas « IA » mais **« Veille »**, un onglet à part (décidé le 16/12/2026), et elle ne modifie rien sans que l'utilisateur le voie. L'**IA complète** est une mise à niveau que l'utilisateur demande lui-même dans Réglages → IA : l'app vérifie d'abord que le PC peut la faire tourner, puis télécharge et installe tout elle-même, en local. Rien de lourd n'est téléchargé tant qu'on ne l'a pas demandé.

---

## Étape 6 — v1.0, sans IA

Le reste des fonctionnalités **[V1]** de l'inventaire, regroupé le 08/12/2026 en 6 branches (en restant simple) :
1. **Rapports** : vue **Solde** dans Analyse (courbe d'un compte ou de tous, jours sous le découvert en rouge) ; répartition **dans le temps** par intervalle (semaine, mois, trimestre, année), **cumulée**, et **comparaison** entrées/sorties. La **prévision** du solde est reportée à l'IA légère (v2.0, voir `IA_LOCALE.md`). ✅ PR #27, #28.
2. **Registre** : **drapeaux** de couleur et filtre, statut **« en attente »** (approuver ou rejeter), **détecteur de doublons**, **vérification du sens des catégories**. ✅ PR #29.
3. **Virements** : **contrepartie existante** proposée à la saisie, outil **« Vérifier les virements »**. ✅ PR #30.
4. **Filtres favoris** et **export des rapports** (CSV, PDF, avec ou sans les montants). ✅ PR #32.
5. ~~**Multi-devises**~~ : déplacé à l'étape 9, avec la traduction (décidé le 12/12/2026 : tout est en euros, et l'app n'existe qu'en français).
6. **Préférences** manquantes (moyens de paiement masqués, période par défaut…) ; import et export CSV des catégories, tiers et budget. ✅ PR #34.

En plus, venus de l'usage : de **vrais boutons** pour toutes les actions (PR #31) ; le **mode discret** dans Relevés, qui floute les soldes (PR #33).

**Finitions de l'application**, juste avant la v1.0 (décidé le 12/12/2026) : des **infobulles personnalisées** partout, à la place des infobulles natives de Windows (`title`). ✅ PR #35.

Puis le **README complet** pour la sortie de la v1.0 : captures d'écran (portefeuille d'exemple fictif, jamais les vrais comptes), téléchargement et installation (avertissement SmartScreen), fonctionnalités, données locales et sauvegardes, feuille de route (IA présentée comme à venir et optionnelle), section « Publier une version ». ✅ PR #36 : portefeuille vitrine inventé (`?apercu=vitrine`), captures refaites par `scripts/captures.mjs`, bannière et bouton de téléchargement faits avec Claude Design.

**Étape 6 terminée.** 🎉 **v1.0.0 publiée le 13 décembre 2026** ; la mise à jour automatique depuis la 0.3.2 fonctionne.

### Retours d'usage, après la v1.0

- **Reprise de Microsoft Money** (décembre 2026, d'après un vrai export QIF) : un fichier par compte, importés l'un après l'autre. Nom du compte et solde initial lus dans le fichier, compte créé depuis la fenêtre d'import, tiers, catégories, virements, ventilations et statuts repris ; un deuxième import n'ajoute rien. Bouton « Choisir un export Money » à l'écran de départ.
- **Catégories de départ** (la liste française de HomeBank) pour qui commence sans import : ajoutées avec le premier compte, ou à la demande dans Réglages → Catégories quand la liste est vide.

## Étape 7 — v2.0, l'IA légère

Voir [IA_LOCALE.md](IA_LOCALE.md). Intégrée à l'app, active par défaut, sur le processeur, rien à télécharger. Chaque branche d'IA commence par une **fiche technique** discutée avec toi avant tout code, et finit par des résultats chiffrés (méthode : section 8 d'IA_LOCALE.md).

| # | Branche | Contenu | Fiche technique |
|---|---|---|---|
| 1 | `feat/ia-socle` | Crate `releveo-ai`, lecture de l'historique, **banc d'essai** (commande lancée par toi sur une sauvegarde de ta base, qui n'affiche que des statistiques agrégées). L'interrupteur, les tables des suggestions et le calcul en arrière-plan arrivent avec la première fonctionnalité qui les utilise : pas de migration ni de code sans usage | — |
| 2 | `feat/ia-recurrences` | Récurrences, changements de prix, montants inhabituels | [Fiche 1](fiches/01-recurrences.md), à discuter |
| 3 | `feat/ia-prevision` | Prévision de fin de mois avec fourchette, retour de la prévision dans l'onglet Solde | Oui |
| 4 | `feat/ia-categorisation` | Catégorisation par plus proches voisins avec niveau de confiance, apprentissage continu, règles proposées, fusion de tiers | Oui |
| 5 | `feat/ia-budget` | Budget suggéré | Oui |

## Étape 8 — v3, l'IA complète

D'abord une **phase de conception** à part entière (voir la section 9 d'[IA_LOCALE.md](IA_LOCALE.md)) : ce qu'elle fait, comment elle interagit, ses droits sur les comptes, l'infrastructure. Déjà posé (13/12/2026) :
- **Exigence** : le chat répond en détail et sans erreur sur l'utilisation de l'app, à partir d'une documentation ultra détaillée, découpée par écran et par fonction. « Sans erreur » est **vérifié par le code** : chaque citation de la réponse doit se retrouver telle quelle dans les passages fournis au modèle, sinon la réponse est rejetée. Un jeu de 100 à 200 questions, avec un taux de réussite minimum, sert de barrière avant chaque version.
- **Contrainte** : l'IA complète doit tourner sur un PC de **16 Go de RAM** ; viser plus limiterait énormément le public. Cible : 16 Go de RAM et une carte graphique, avec un modèle qui tient pour l'essentiel en mémoire vidéo.
- **Piste** : les modèles à mélange d'experts (MoE), mais seulement des MoE compacts : ils réduisent le calcul, pas la mémoire, et les gros (un 30B-A3B ≈ 17 Go) sortent du cadre des 16 Go.

Les points ci-dessous sont des pistes à revoir à ce moment-là.

- **Vérification du PC** : RAM, processeur (AVX2), carte graphique et mémoire vidéo, espace disque. Verdict par niveau : compatible, possible mais lent, ou non compatible, avec la raison et la configuration minimale. Un niveau incompatible n'est pas proposé.
- **Installateur intégré** : écran d'avertissement (ce que ça fait, taille, temps estimé, tout reste en local, licences), téléchargement avec progression, pause et reprise, **empreinte SHA-256 de chaque fichier fixée dans l'app** (tout autre fichier est refusé), bouton « Désinstaller l'IA ». Il sert aussi au modèle d'embeddings facultatif, si le banc d'essai de la catégorisation l'a retenu.
- Moteur **llama-server** téléchargé dans la bonne version (NVIDIA, AMD, Intel ou processeur seul), modèle de langage local (≈ 6 à 8 Go), choisi au dernier moment par le banc d'essai.
- Nettoyage des libellés, import CSV universel, **chat avec outils typés**, simulations « et si… », bilan mensuel. Chaque brique a sa fiche technique.
- Ensuite, import de relevés **PDF**.

## Étape 9 — Langues et devises, après l'IA

Décidé le 12/12/2026 : le multi-devises n'a de sens qu'avec une interface traduite. Les deux vont ensemble, la traduction d'abord.
- **Interface traduite**, au moins en anglais ; choix de la langue dans Réglages.
- **Formats** selon la langue : dates, séparateur décimal, symbole de la devise avant ou après.
- **Multi-devises** complet : devise du portefeuille au choix, taux de change mis à jour en ligne, virements entre deux devises.

D'ici là, une seule précaution : pas de devise écrite « en dur » dans le nouveau code.

## Plus tard

- Les fonctionnalités **[+]** si elles te manquent (coût des véhicules, module crédit, « qui me doit quoi »…).

---

## Ce dont j'ai besoin de toi

| Quand | Quoi |
|---|---|
| **Maintenant** | Installer les outils de l'étape 0, puis redémarrer |
| Étape 1 | Valider le style visuel de la coquille |
| Étape 2 | Une copie de ton `.xhb` (elle reste sur ton PC, jamais dans git) et 5 minutes pour comparer les soldes |
| À chaque fonctionnalité | Tester et valider, pour que je merge |
| Étape 4 | Un fichier OFX de ta banque dans `private/` : j'en lis **uniquement la structure**, jamais le contenu, comme pour le `.xhb` |
| Import Money | Un export QIF du Money de tes parents (Fichier > Exporter, « Loose QIF »), et la version de Money. Même règle : structure seulement |
