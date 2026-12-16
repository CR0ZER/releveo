# Fiche technique 1 — Récurrences, hausses de prix, montants inhabituels

> Branche `feat/ia-recurrences` (étape 7, v2.0). **Statut : codée** (branche `feat/ia-recurrences`, 16/12/2026), à calibrer au banc sur tes données. Écarts avec la fiche : section 10.
> Méthode : [IA_LOCALE.md, section 8](../IA_LOCALE.md). Les seuils chiffrés ci-dessous sont des **valeurs de départ**, validées le 16/12/2026, à calibrer au banc d'essai.

## 0. Ce que disent tes données (banc du 16/12/2026)

| Constat | Conséquence pour cette fiche |
|---|---|
| 245 opérations analysables, **5 mois** (juin → octobre 2026), un compte porte 98 % des opérations | Une récurrence mensuelle n'a que **3 à 5 occurrences**. Les récurrences annuelles sont indétectables pour l'instant. |
| **91 %** des opérations ont un tiers ; 29 tiers vus ≥ 3 fois, 11 ≥ 6 fois, 3 ≥ 12 fois | On regroupe **par tiers** d'abord. Peu de tiers ont assez de points pour des statistiques robustes. |
| 29 % ont un libellé de la banque ; 62 libellés différents pour 72 | Le libellé brut ne se répète jamais tel quel : il faut le **normaliser** (dates et références retirées) pour s'en servir comme clé de secours. |
| Calcul : 5 ms de chargement | Le coût n'est pas un sujet. |

## 1. Le problème, formalisé

**Entrée** : la base des analyses (`History::analysed` : hors annulées, rappels, en attente, virements, comptes exclus), les échéances existantes, la date du jour.

**Sorties** :
1. **Récurrences** : des groupes d'opérations qui reviennent à intervalle régulier, avec leur rythme, leur profil de montant, leur prochaine date attendue et une confiance.
2. **Changements de prix** d'une récurrence à montant fixe : « 10,99 € → 11,99 € (+9 %) ».
3. **Montants inhabituels** : une opération dont le montant s'écarte nettement de ce qu'on voit d'habitude chez ce tiers, et un **total mensuel de catégorie** nettement au-dessus de l'habitude.

Tout est **recalculé à la volée** (quelques millisecondes), rien n'est stocké, sauf les choix de l'utilisateur (« ce n'est pas un abonnement », « vu ») : une liste dans la table `meta`, comme les doublons écartés de la vérification. **Pas de migration.**

## 2. Récurrences : la méthode proposée

Pas d'apprentissage : il n'y a ni étiquettes, ni volume. Une méthode **déterministe et explicable**, en quatre temps.

### 2.1 Regrouper
- Clé : `(compte, sens, tiers)`. Sans tiers : `(compte, sens, libellé normalisé)` avec la normalisation déjà utilisée par l'import (`normalize_label` : majuscules, accents retirés, **seulement les lettres**, donc sans dates ni références), sur le libellé de la banque, sinon la note. Sans rien de tout ça : ignorée.
- Le sens (sortie ou entrée) sépare un remboursement d'un prélèvement chez le même tiers.

### 2.2 Séparer les montants
Un même tiers peut porter plusieurs récurrences (une box et un forfait mobile chez le même opérateur). Dans chaque groupe, les montants sont triés et **coupés là où l'écart relatif entre deux montants voisins dépasse 25 %**. Chaque paquet est examiné séparément. 25 % laisse passer une hausse de prix ordinaire (< 20 %) sans couper la série en deux.

### 2.3 Trouver le rythme
Pour chaque paquet d'au moins 3 opérations :
- On calcule les **écarts entre dates consécutives** et leur médiane.
- La médiane est rapprochée du rythme candidat le plus proche : hebdomadaire (7 j), toutes les 2 semaines (14 j), **mensuel** (28 à 33 j), tous les 2 mois, trimestriel, semestriel, annuel.
- **Régularité** : part des écarts qui tombent dans la tolérance du rythme. Tolérance de ±3 jours en hebdomadaire, ±4 jours en mensuel (les prélèvements bougent avec les week-ends et les jours fériés), ±10 % au-delà. Un mois manquant (écart double) est toléré une fois.
- **Conditions** pour retenir une récurrence : au moins **3 occurrences**, une étendue d'au moins **2 périodes**, et **au moins 75 %** d'écarts réguliers.
- En mensuel, le **jour habituel** est la médiane des jours du mois. Il donne la prochaine date attendue.

### 2.4 Qualifier
- **Profil du montant** :
  - **fixe** : tous les montants égaux à 1 % près, hors changements de prix (2.5) ;
  - **variable** : sinon, avec la médiane et la fourchette (l'électricité, par exemple).
- **État** : **active** si la dernière occurrence date de moins d'une période plus la tolérance ; **arrêtée** sinon (un abonnement résilié, par exemple).
- **Déjà suivie** : une échéance existe déjà sur le même compte, avec le même tiers et un montant à ±10 % près. On ne la propose pas une deuxième fois.
- **Confiance**, entre 0 et 1 : produit de trois termes.
  - Nombre d'occurrences : 3 → 0,6, 4 → 0,8, 5 et plus → 1.
  - Régularité des dates : la part d'écarts réguliers.
  - Stabilité du montant : 1 si fixe, sinon 1 − coefficient de variation, plancher 0,5.

### 2.5 Changements de prix
Dans une récurrence à montant fixe : au moins **2 occurrences au même montant**, puis un **nouveau montant tenu** (à partir de la dernière occurrence), avec un écart d'au moins **1 % et 0,10 €**. On signale la hausse ou la baisse, en relatif et sur un an (« +12 € par an »).

## 3. Montants inhabituels : la méthode proposée

**Le piège avec ton historique** : une médiane et un écart robuste sur 3 à 5 points, ce n'est pas fiable. On n'alerte donc que là où il y a de quoi comparer.

- **Récurrence à montant fixe** : tout écart à ce montant, hors changement de prix tenu, est inhabituel. C'est le cas le plus sûr (« Volt Énergie : 142 € au lieu de 89 € »).
- **Tiers avec au moins 6 opérations** : **z-score modifié** (Iglewicz et Hoaglin) : `z = 0,6745 × (x − médiane) / MAD`. On alerte si `|z| > 3,5` **et** si l'écart dépasse à la fois 30 % et 10 €. Les deux garde-fous évitent d'alerter sur des cents. Si `MAD = 0` (montants identiques), seul le garde-fou relatif compte.
- **Moins de 6 opérations** : pas d'alerte.
- Seules les **sorties** sont examinées. Une rentrée inhabituelle (une prime) n'est pas un problème.

### 3.1 Totaux mensuels par catégorie (décidé le 16/12/2026)
Les totaux des catégories principales de dépense, mois par mois. **Deux méthodes, choisies selon le nombre de mois précédents** où la catégorie a des opérations :

| Mois précédents | Méthode | Alerte si |
|---|---|---|
| moins de 4 | aucune | — (pas assez de recul) |
| **4 à 7** | **Règle robuste aux petits échantillons** | le total dépasse **à la fois** le maximum de tous les mois précédents, 1,5 × leur médiane, et la médiane de **30 €** au moins |
| **8 et plus** | **z-score modifié** sur les totaux mensuels (la MAD devient assez stable) | `z > 3,5` **et** un écart d'au moins **30 %** et **30 €** par rapport à la médiane |

- Le passage d'une méthode à l'autre à **8 mois** est une valeur de départ, à vérifier au banc. Les seuils en euros gardent les petites catégories (quelques euros par mois) à l'abri des fausses alertes.
- **Mois en cours** : on compare le total **à la date du jour** avec les totaux **au même jour** des mois précédents (au 10, contre les totaux au 10), jamais avec des mois complets. Un mois terminé est comparé aux mois complets.
- Seules les hausses sont signalées.

- Objectif d'ergonomie : **au plus 1 ou 2 alertes par mois**. Au-delà, plus personne ne les lit. C'est une métrique du banc (section 5).

## 4. Alternatives écartées (et pourquoi)

| Méthode | Pourquoi pas ici |
|---|---|
| Transformée de Fourier ou autocorrélation sur la série des dates | Demande des séries longues et régulières. Avec 3 à 5 points, la médiane des écarts dit la même chose, en plus simple et plus explicable. |
| Clustering (DBSCAN) sur (jour du mois, montant) | Les paramètres sont durs à régler sur si peu de points, et le résultat est difficile à expliquer à l'utilisateur. |
| Modèle appris (classifieur « récurrent / pas récurrent ») | Aucune étiquette, trop peu de données, et pas explicable. |
| Isolation Forest ou modèles de densité pour les anomalies | Inutiles en une dimension (un montant par tiers), et instables sur de petits groupes. |

## 5. Évaluation

Il n'existe pas d'étiquettes « vraie récurrence » sur tes données. D'où deux volets.

**a. Sur données inventées, avec la vérité connue.** Le générateur de la vitrine sait ce qu'il a créé comme récurrent. On l'étend avec du bruit réaliste :
- prélèvements décalés par les week-ends ;
- un mois manquant ;
- une hausse de prix ;
- des achats ponctuels chez un tiers récurrent ;
- deux récurrences chez le même tiers ;
- un abonnement résilié.

Mesures : **précision et rappel** des récurrences, rappel des changements de prix, faux montants inhabituels. Ce volet devient des **tests automatiques**.

**b. Sur tes données, sans étiquettes, par le banc d'essai.**
- **Backtest de la prochaine occurrence** (auto-supervisé) : pour chaque mois M, on détecte sur les données jusqu'à la fin de M−1, puis on regarde si chaque récurrence active **s'est bien produite en M**, à la tolérance près.
  - On rapporte le **taux de réalisation**, l'**erreur médiane sur la date** (en jours) et l'**erreur médiane sur le montant** (en %).
  - Une récurrence inventée par l'algorithme ne se réalise pas : ce taux est une mesure indirecte de la précision.
- **Couverture** : part des sorties du mois (en nombre et en montant) expliquée par des récurrences.
- **Répartition** des récurrences par rythme, par profil de montant et par confiance.
- **Taux d'alerte** : montants inhabituels (par tiers et par total de catégorie, avec la méthode appliquée) et changements de prix, par mois.
- Tu regardes aussi la liste dans l'app : c'est le seul jugement « vrai / faux » possible, et il reste chez toi.

Comme toujours, le banc n'affiche que des chiffres agrégés.

## 6. Cas d'échec connus

| Cas | Traitement |
|---|---|
| Prélèvement décalé par un week-end ou un jour férié | Tolérance de ±4 jours en mensuel, jour habituel par la médiane |
| Courses dans le même magasin chaque semaine | Rythme irrégulier, rejeté par le seuil de 75 %. S'il passe : récurrence « variable », gardée en coulisse pour la prévision |
| Deux abonnements chez le même tiers | Séparation des montants (2.2) |
| Hausse de prix | Écart < 25 % : la série n'est pas coupée, et le changement est signalé (2.5) |
| Abonnement résilié | État « arrêtée », plus de prochaine date |
| Tiers absent | Clé de secours sur le libellé normalisé |
| Libellé normalisé trop générique (« CB », « PRLV SEPA ») | Clé ignorée si elle a moins de 3 lettres utiles ; à vérifier au banc |
| Historique trop court | Pas de récurrence sous 3 occurrences ; un message dit pourquoi quand la liste est vide |

## 7. Coût

Tri et regroupement en O(n log n), puis des statistiques sur de petits groupes. Moins de **5 ms** pour ton historique et moins de **50 ms** pour 50 000 opérations, mémoire négligeable. Le calcul se fait dans un fil à part, au démarrage (pour la pastille de l'onglet Veille), après un import ou une saisie, et à l'ouverture de Veille.

## 8. Ce que l'app en fait

Décidé le 16/12/2026 :
- **Les récurrences à montant fixe (ou presque) s'affichent en liste** : les abonnements (box, streaming, assurance, salle de sport…), avec tiers, rythme, montant, prochaine date, coût mensuel et annuel, et le total (« tes abonnements : 412 € par mois »). Pour chacune : « Ce n'est pas un abonnement », et « Créer une échéance » pour ceux qui utilisent les échéances.
- **Les récurrences variables et fréquentes** (courses de la semaine…) restent **en coulisse** : elles servent à la prévision (fiche 2), sans être affichées.
- **Des signalements** : changement de prix, montant inhabituel (tiers et total de catégorie), nouvel abonnement repéré, abonnement arrêté.
- **Un onglet à part, « Veille »**, dans la barre du haut, pour ne pas surcharger les écrans existants : en haut les **signalements** récents, en dessous la **liste des abonnements**. Une **pastille** sur le nom de l'onglet donne le nombre de signalements pas encore vus. Couper la fonction dans les réglages fait disparaître l'onglet. La prévision reste dans l'onglet Solde d'Analyse.
- **Signalements vus** : chaque signalement a une clé stable (type, groupe, mois ou date), et la liste des clés déjà vues est gardée dans la table `meta`, comme les choix « ce n'est pas un abonnement ». Toujours pas de migration.
- **Le score de confiance est affiché**, en pourcentage dans une pastille (« confiance 80 % »), avec une infobulle qui dit pourquoi (« 5 occurrences, dates régulières, montant fixe ») : l'utilisateur voit ce que fait l'app et où elle en est.

## 9. Questions

Tranchées le 16/12/2026 :
1. **Seuils** : gardés tels quels pour démarrer (3 occurrences, 75 % d'écarts réguliers, ±4 jours en mensuel, coupure des montants à 25 %, z modifié > 3,5 avec 30 % et 10 €), calibrage au banc. Avec 3 à 5 occurrences, 75 % oblige tous les écarts à être réguliers : voulu, mieux vaut rater une récurrence que d'en inventer une.
2. **Récurrences** : montant fixe affichées en liste, variables en coulisse pour la prévision (section 8).
3. **Montants inhabituels** : par tiers **et** par total mensuel de catégorie, avec deux méthodes selon le recul (section 3.1).
4. **Où l'afficher** : un onglet à part, **« Veille »**, avec une pastille pour les signalements pas encore vus (section 8). Son nom est aussi celui de l'ensemble, dans les réglages.
5. **Confiance** : affichée (section 8).

## 10. Ce qui a changé au codage

- **Occurrences trop différentes du montant fixe** : la séparation des montants (2.2) les écartait de la série, si bien qu'une facture de 142 € au lieu de 89 € n'était jamais vue comme une anomalie de l'abonnement. Une fois une récurrence mensuelle à montant fixe trouvée, les opérations du même groupe qui tombent à la date attendue d'un mois sans occurrence sont rattachées à la série comme **occurrences au montant inhabituel**.
- **Rythme mensuel calé sur le calendrier** : le jour habituel est celui qui minimise la distance totale aux dates (médiane circulaire, robuste aux fins de mois), puis une seule opération par mois est gardée, la plus proche. Un achat ponctuel au même montant chez le même tiers ne casse donc pas la série.
- **Date de référence** : les analyses raisonnent à la date de la dernière opération de chaque compte, pas à la date du jour. Un relevé pas encore importé ne fait pas croire que tous les abonnements se sont arrêtés.
- **Pas de fil à part** : le calcul complet prend moins de 1 ms sur la vitrine (525 opérations). Il est fait à la demande par la commande `veille`, recalculée après chaque import ou saisie.
- **Signalements « récents »** : ceux des 62 derniers jours avant la date de référence. Un abonnement n'est « nouveau » que si sa 3e occurrence est récente et sa première a moins de 120 jours : pas d'avalanche au premier calcul.
