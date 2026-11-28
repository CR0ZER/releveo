# Format des fichiers HomeBank (`.xhb`)

> Référence pour l'import (`crates/releveo-import/src/homebank`). Établie d'après la documentation de HomeBank, deux bibliothèques libres qui lisent et réécrivent ce format à l'identique ([node-xhb](https://github.com/hertzg/node-xhb), [@hertzg/xhb](https://jsr.io/@hertzg/xhb)), et la **structure** (jamais le contenu) d'un vrai fichier HomeBank 5.10.

## Généralités

- Un fichier XML : `<homebank v="…" d="…">` contient une suite d'éléments vides (`<ope … />`), sans texte.
- **Dates** : numéro de jour « julien » GLib, où **1 = 1ᵉʳ janvier de l'an 1**. Converties avec `NaiveDate::from_num_days_from_ce`.
- **Montants** : nombres décimaux écrits par un `double`, parfois avec un bruit d'arrondi (`12.300000000000001`, jusqu'à 16 décimales). Ils sont **arrondis au centime le plus proche**.
- **Clés** : chaque entité a une clé entière `key`. `0` ou un attribut absent signifie « aucun ».
- Un attribut à `0` ou vide est généralement **omis** du fichier.

## Éléments

### `<properties>`

| Attribut | Sens |
|---|---|
| `title` | Titre du portefeuille |
| `curr` | Clé de la devise de base |
| `car_category`, `auto_smode`, `auto_weekday`, `auto_nbdays`, `auto_nbmonths`, `earnbyh` | Coût des véhicules, planificateur, énergie vitale (non importés à cette étape) |

### `<cur>` (devise)

`key`, `iso`, `name`, `symb`, `syprf` (symbole avant le montant), `dchar` (séparateur décimal), `gchar` (séparateur de milliers), `frac` (décimales), `rate` (taux), `mdate` (date du taux), `flags` (2 = devise personnalisée).

### `<account>`

| Attribut | Sens |
|---|---|
| `key`, `pos`, `name` | Identité et ordre d'affichage |
| `type` | 0 aucun, 1 banque, 2 espèces, 3 actif, 4 carte de crédit, 5 passif, 6 compte courant, 7 épargne |
| `curr` | Clé de la devise |
| `flags` | bits : 2 clôturé, 16 hors résumé, 32 hors budget, 64 hors rapports (1, 4, 8 : anciens ou temporaires, ignorés) |
| `number`, `bankname`, `group`, `notes` | Numéro, établissement, groupe, notes |
| `initial` | Solde initial |
| `minimum` / `maximum` | Seuil de découvert / solde maximum (0 = aucun) |
| `rdate` | Date du dernier rapprochement |
| `cheque1`, `cheque2`, `tpl` | Chéquiers, modèle par défaut (non importés) |

### `<pay>` (tiers)

`key`, `name`, `category` (catégorie par défaut), `paymode` (paiement par défaut).

### `<cat>` (catégorie)

| Attribut | Sens |
|---|---|
| `key`, `name` | Identité ; une sous-catégorie ne porte que son propre nom |
| `parent` | Clé de la catégorie parente (0 = catégorie principale) |
| `flags` | bits : 1 sous-catégorie, 2 revenu, 4 personnalisée, 8 a un budget, 16 suivi forcé dans le budget |
| `b0` | Budget identique chaque mois |
| `b1` … `b12` | Budget de janvier … décembre |

Le budget HomeBank est le même **chaque année**. Il est importé pour chaque année couverte par les opérations, jusqu'à l'année en cours.

### `<tag>`

`key`, `name`.

### `<asg>` (règle d'affectation)

| Attribut | Sens |
|---|---|
| `key`, `pos` | Identité et ordre d'évaluation |
| `name` | Texte (ou expression régulière) cherché |
| `field` | 0 mémo, 1 tiers |
| `flags` | bits : 1 sensible à la casse, 2 affecter le tiers, 4 affecter la catégorie, 8 affecter le paiement, 256 regex, 512 écraser le tiers, 1024 écraser la catégorie, 2048 écraser le paiement |
| `payee`, `category`, `paymode`, `tags` | Valeurs à affecter |
| `amount` | Condition sur le montant (0 = aucune) |

Mode d'une affectation : non demandée → « désactivé » ; demandée → « si vide », ou « écraser » si le bit correspondant est présent.

### `<fav>` (modèle / échéance)

Mêmes champs qu'une opération (`amount`, `account`, `dst_account`, `paymode`, `st`, `flags`, `payee`, `category`, `wording`, `tags`, ventilations), plus :

| Attribut | Sens |
|---|---|
| `nextdate` | Prochaine date d'insertion |
| `every`, `unit` | Tous les N … (`unit` : 0 jour, 1 semaine, 2 mois, 3 année) |
| `limit` | Nombre d'insertions restantes (si le bit `LIMIT` est présent) |
| `weekend` | 0 possible, 1 avancer avant, 2 reporter après |
| `flags` | bits : 2 revenu, 4 échéance active, 64 chéquier 2, 128 limite active, 256 ventilée |

### `<ope>` (opération)

| Attribut | Sens |
|---|---|
| `date`, `amount`, `account` | Date, montant signé, compte |
| `st` | Statut : 0 aucun, 1 pointé, 2 rapproché, 3 rappel, 4 annulé |
| `paymode` | 0 aucun, 1 carte de crédit, 2 chèque, 3 espèces, 4 virement bancaire, 5 virement interne, 6 carte de débit, 7 ordre permanent, 8 paiement électronique, 9 dépôt, 10 frais bancaires, 11 prélèvement |
| `flags` | bits : 2 revenu, 64 chéquier 2, 256 ventilée (les autres sont anciens ou temporaires) |
| `payee`, `category` | Clés du tiers et de la catégorie |
| `wording` | Mémo |
| `info` | Numéro / information de paiement |
| `tags` | Tags séparés par des espaces |
| `dst_account`, `kxfer` | Virement interne : compte cible, et clé commune aux deux moitiés |
| `scat`, `samt`, `smem` | Ventilations : catégories, montants et mémos, chacun séparé par `\|\|` |

## Contrôles faits à l'import

Chaque écart est signalé dans le rapport, jamais corrigé en silence :
- ventilation dont la somme diffère du montant de l'opération ;
- virement dont la contrepartie est absente ou en plusieurs exemplaires ;
- référence vers un compte, une catégorie, un tiers ou une devise inexistants ;
- date ou montant illisible ;
- code inconnu (statut, type de compte, moyen de paiement), remplacé par la valeur neutre.
