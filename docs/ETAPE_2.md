# Étape 2 — Tes données dans Releveo

> Plan détaillé, rédigé le 28/11/2026. Fait suite au [plan général](PLAN.md).

## Le but

À la fin de l'étape 2 :
- **tout ton historique HomeBank est dans Releveo** : comptes, opérations, catégories, tiers, tags, règles, échéances, budget ;
- **le solde de chaque compte est identique au centime** à celui de HomeBank, et on le vérifie ensemble ;
- **l'écran Relevés affiche tes vrais mois** à la place des données d'exemple, en lecture seule : la frise, les totaux, les catégories et le registre de chaque mois.

La saisie et la modification (pointer, catégoriser, créer une opération) arrivent à l'étape 3. Les imports OFX, QIF et CSV arrivent à l'étape 4.

## Ce dont j'ai besoin de toi

| Quand | Quoi |
|---|---|
| **Avant de commencer** | Une **copie** de ton fichier HomeBank `.xhb`, posée dans `private/` à la racine du projet. Ce dossier est ignoré par git : le fichier ne quittera jamais ton PC et n'ira jamais sur GitHub |
| À la fin | 10 minutes pour comparer, compte par compte, les soldes de HomeBank et de Releveo |

Je lirai ton fichier pour en comprendre la structure exacte. Je n'en recopierai aucune donnée dans le code, les tests ou les messages de commit : les tests utiliseront un petit fichier `.xhb` **fictif** écrit à la main.

## Déroulé

L'étape est découpée en **deux branches**, chacune avec sa PR, que tu valides avant le merge.

### Branche 1 — `feat/modele-donnees` : le modèle de données

**1. Le schéma de la base** (migration SQLite n° 2)

| Table | Contenu |
|---|---|
| `currencies` | Devises : code ISO, symbole, format, taux de change |
| `accounts` | Comptes : nom, type, groupe, établissement, numéro, devise, solde initial, découvert autorisé, plafond, clôturé, exclusions (budget, rapports, résumé), notes |
| `payees` | Tiers, avec leur catégorie et leur moyen de paiement par défaut, et un indicateur « masqué » |
| `categories` | Catégories sur 2 niveaux (`parent_id`), sens dépense ou revenu, indicateur « masquée » |
| `tags` | Tags |
| `transactions` | Opérations : compte, date, **montant en centimes**, type (dépense, revenu, virement), statut (aucun, pointée, rapprochée, rappel, annulée), indicateur « en attente », moyen de paiement, numéro, tiers, catégorie, mémo, drapeau de couleur, lien vers l'autre moitié d'un virement |
| `splits` | Ventilations d'une opération : catégorie, montant, mémo |
| `transaction_tags` | Lien entre opérations et tags |
| `statements` | **Relevés mensuels** : compte, mois, date d'import, date de rapprochement, solde de fin du relevé. C'est ce qui alimente la frise (états ● ◐ ○) |
| `templates` | Modèles et opérations planifiées : tous les champs d'une opération, plus la récurrence (tous les N jours, semaines, mois ou années ; « le dernier vendredi » ; gestion du week-end ; nombre limite d'insertions) |
| `assignment_rules` | Règles d'affectation : texte ou regex, champ cherché (mémo ou tiers), montant, sensibilité à la casse, ordre, et pour chaque affectation (tiers, catégorie, paiement, tags) le mode « désactivé », « si vide » ou « écraser » |
| `budgets` | Budget par catégorie et par mois, **avec l'année** (amélioration par rapport à HomeBank, dont le budget est le même chaque année) |

Des champs sont prévus dès maintenant pour l'IA de la V2 : **libellé bancaire brut conservé**, **origine de la catégorie** (manuelle, règle, import, IA) et **niveau de confiance**.

Des **index** sont ajoutés sur ce qui sera filtré tout le temps : compte + date, catégorie, tiers, statut.

**2. Le cœur métier** (`releveo-core`, testé sans interface)
- Les types du domaine : compte, opération, statut, type d'opération, ventilation, récurrence…
- **Les 4 soldes** d'un compte : rapproché, pointé, aujourd'hui, futur. Les opérations « rappel » et « annulée » sont exclues.
- **Les totaux d'un mois** : entrées, sorties et résultat, hors virements internes. Les ventilations sont comptées dans leurs propres catégories.
- **Les dépenses par catégorie** d'un mois, et la moyenne sur 12 mois.
- **L'état d'un mois** : rapproché si toutes ses opérations le sont, en cours sinon, en attente s'il est vide.
- **Des tests sur chaque cas limite** : virement entre deux comptes, ventilation, opération annulée, rappel, compte clôturé, solde initial.

**3. L'accès à la base** (`releveo-db`)
- Les requêtes : lister les comptes avec leurs soldes, les mois avec leurs totaux, les opérations d'un mois, les catégories d'un mois.
- Toutes les écritures d'un import se font dans **une seule transaction SQLite** : soit tout passe, soit rien n'est écrit.
- Les tests tournent sur une base en mémoire.

**4. Les commandes exposées à l'interface**
- `accounts()`, `months(account?)`, `month_detail(month, account?)`, `wallet_stats()`.
- Les types TypeScript sont régénérés automatiquement (tauri-specta).

### Branche 2 — `feat/import-xhb` : l'import HomeBank

**1. Comprendre ton fichier**

Le `.xhb` est un fichier XML. D'après la documentation de HomeBank, on y trouve :
- les propriétés du portefeuille ;
- les devises ;
- les comptes ;
- les tiers, les catégories (avec leur budget), les tags ;
- les règles d'affectation ;
- les modèles et les échéances ;
- les opérations.

Points délicats à confirmer sur ton fichier :
- **Les dates sont des numéros de jour** (comptés depuis l'an 1), pas des dates lisibles.
- **Les montants sont des nombres à virgule** (`-12.5`, parfois `12.300000000000001`) : il faut les arrondir proprement au centime.
- **Les ventilations sont codées dans une seule ligne** avec un séparateur (catégories, montants, mémos).
- **Les virements** relient deux opérations par une clé commune.
- **Les statuts et les options** sont codés en nombres et en bits : chaque valeur sera vérifiée.

J'écrirai la correspondance exacte dans `docs/FORMAT_XHB.md`, pour pouvoir la relire plus tard.

**2. Le lecteur** (`releveo-import`)
- Lecture du XML (crate `quick-xml`), conversion des dates et des montants (en centimes, avec arrondi testé).
- Le résultat est une structure intermédiaire indépendante de la base, ce qui la rend facile à tester.
- **Tolérant** : un élément inconnu ou abîmé est signalé dans le rapport, il ne fait pas échouer tout l'import.
- Des tests sur un `.xhb` fictif qui couvre chaque cas : ventilation, virement, devise étrangère, opération annulée, rappel, échéance « dernier vendredi du mois », règle en regex…

**3. L'écriture en base**
- Tout passe dans une seule transaction.
- Les identifiants HomeBank sont convertis en identifiants Releveo, et l'identifiant d'origine est gardé pour la traçabilité.
- Un **relevé mensuel** est créé pour chaque compte et chaque mois qui contient des opérations. Un mois est marqué rapproché si toutes ses opérations le sont.
- **Sécurité** : l'import refuse d'écrire dans une base qui contient déjà des données. Pour recommencer pendant les essais, un bouton « Réinitialiser la base » sera ajouté dans les Réglages, avec confirmation et sauvegarde préalable.

**4. Le rapport de vérification**

Il s'affiche juste après l'import :
- le **nombre d'éléments** importés, par type ;
- **pour chaque compte, les 4 soldes** à comparer avec HomeBank, qui les affiche aussi ;
- les **anomalies** détectées : ventilation dont la somme ne correspond pas au montant, virement sans sa contrepartie, catégorie introuvable… Aucune n'est corrigée en silence.

**5. L'interface**
- Sur l'écran d'accueil vide : **« Importer depuis HomeBank »** ouvre la fenêtre de choix de fichier, puis affiche une progression, puis le rapport.
- **L'écran Relevés passe sur tes vraies données** :
  - la frise affiche tes mois réels, avec leurs résultats et leurs états ;
  - les totaux et les dépenses par catégorie avec leur vraie moyenne ;
  - le registre du mois ;
  - le choix du compte.

  Tout est en lecture seule à cette étape.
- Les données d'exemple sont supprimées du code.

## Comment on valide

1. Tu lances l'import de ton `.xhb`.
2. On compare le rapport avec HomeBank, compte par compte : **les 4 soldes doivent être identiques au centime**.
3. On vérifie quelques mois au hasard dans la frise : totaux, opérations, catégories.
4. On contrôle une ventilation, un virement et une échéance.

Si un écart apparaît, je trouve la cause et je corrige avant de te présenter la PR.

## Ce qui est hors de l'étape 2

- Modifier une opération, pointer, catégoriser : **étape 3**.
- Importer un relevé OFX, QIF ou CSV : **étape 4**.
- Graphiques d'analyse et budget : **étape 5**.

## Questions qui se poseront en cours de route

- **Devises** : si tu as des comptes dans une autre devise que l'euro, je les importe avec leur devise et le taux du fichier.
- **Comptes clôturés** : je les importe, masqués par défaut.
- **Très vieux historique** : tout est importé, quelle que soit l'ancienneté.
