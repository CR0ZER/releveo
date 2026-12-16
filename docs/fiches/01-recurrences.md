# Fiche technique 1 — Récurrences, hausses de prix, montants inhabituels

> Branche `feat/ia-recurrences` (étape 7, v2.0). **Statut : à discuter** (16/12/2026). Aucun code avant ton accord.
> Méthode : [IA_LOCALE.md, section 8](../IA_LOCALE.md). Les seuils chiffrés ci-dessous sont des **valeurs de départ**, à calibrer au banc d'essai.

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
3. **Montants inhabituels** : une opération dont le montant s'écarte nettement de ce qu'on voit d'habitude chez ce tiers.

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
- **Taux d'alerte** : montants inhabituels et changements de prix par mois.
- Tu regardes aussi la liste dans l'app : c'est le seul jugement « vrai / faux » possible, et il reste chez toi.

Comme toujours, le banc n'affiche que des chiffres agrégés.

## 6. Cas d'échec connus

| Cas | Traitement |
|---|---|
| Prélèvement décalé par un week-end ou un jour férié | Tolérance de ±4 jours en mensuel, jour habituel par la médiane |
| Courses dans le même magasin chaque semaine | Rythme irrégulier, rejeté par le seuil de 75 %. S'il passe : récurrence « variable », voir la question 2 |
| Deux abonnements chez le même tiers | Séparation des montants (2.2) |
| Hausse de prix | Écart < 25 % : la série n'est pas coupée, et le changement est signalé (2.5) |
| Abonnement résilié | État « arrêtée », plus de prochaine date |
| Tiers absent | Clé de secours sur le libellé normalisé |
| Libellé normalisé trop générique (« CB », « PRLV SEPA ») | Clé ignorée si elle a moins de 3 lettres utiles ; à vérifier au banc |
| Historique trop court | Pas de récurrence sous 3 occurrences ; un message dit pourquoi quand la liste est vide |

## 7. Coût

Tri et regroupement en O(n log n), puis des statistiques sur de petits groupes. Moins de **5 ms** pour ton historique et moins de **50 ms** pour 50 000 opérations, mémoire négligeable. Le calcul se fait **à la demande**, dans un fil à part : à l'ouverture de l'écran concerné et après un import.

## 8. Ce que l'app en fait (à trancher avec toi)

Tu ne te sers pas des échéances : « créer une échéance ? » ne peut pas être la seule sortie. Proposition :
- **Une liste des dépenses récurrentes** : tiers, rythme, montant, prochaine date, coût mensuel et annuel, avec le total (« tes récurrences : 412 € par mois »). Pour chacune : « Ce n'est pas une récurrence », et « Créer une échéance » pour ceux qui en utilisent.
- **Des signalements** : changement de prix, montant inhabituel, nouvelle récurrence repérée, récurrence arrêtée.
- **La prévision (fiche 2)** s'appuiera sur ces récurrences.

## 9. Questions pour toi

1. **Seuils** : 3 occurrences minimum, 75 % d'écarts réguliers, ±4 jours en mensuel, coupure des montants à 25 %, z modifié > 3,5 avec 30 % et 10 € minimum. Des objections avant calibrage ?
2. **Récurrences « variables » fréquentes** (courses hebdomadaires régulières) : les **afficher** comme récurrences, ou les garder **en coulisse** pour la prévision et ne montrer que les récurrences à montant fixe ou presque ?
3. **Montants inhabituels** : on s'en tient au niveau du tiers (proposé), ou on ajoute plus tard les **totaux mensuels par catégorie** (« Restaurants : 240 € ce mois-ci contre 110 € d'habitude ») ? Ces totaux sont utiles, mais peu fiables avec 5 mois.
4. **Où l'afficher** : un onglet dans Analyse, une carte dans le Tableau de bord, ou les deux ? Et le nom de l'ensemble (« IA » et « Suggestions » sont écartés) ?
5. **Confiance** : afficher le score à l'utilisateur (pastille), ou seulement s'en servir pour trier et filtrer (par exemple, ne rien montrer sous 0,6) ?
