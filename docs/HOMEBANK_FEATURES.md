# Inventaire complet des fonctionnalités de HomeBank

> Source : documentation officielle de HomeBank 5.10 (manuel en ligne complet, page « Features », notes de version 4.5 → 5.10.4).
> Recherche faite le 28/11/2026. Dernière version de HomeBank à cette date : **5.10.4 (12/11/2026)**.
>
> Légende des priorités pour notre app :
> - **[MVP]** indispensable pour remplacer HomeBank au quotidien
> - **[V1]** important, à livrer rapidement après le MVP
> - **[+]** secondaire ou de niche, à faire plus tard (ou jamais)

---

## 1. Fichier / portefeuille (« Wallet »)

Le portefeuille est le premier niveau de données. Chez HomeBank, c'est un fichier `.xhb` (XML).

- [ ] **[MVP]** Créer, ouvrir, enregistrer, « enregistrer sous », fermer un portefeuille
- [ ] **[MVP]** Liste des fichiers récents (avec bouton pour la vider)
- [ ] **[MVP]** Ouvrir automatiquement le dernier fichier au démarrage
- [ ] **[MVP]** **Import d'un fichier HomeBank `.xhb`**, notre propre besoin de migration
- [ ] **[V1]** « Revenir » : recharger la dernière version enregistrée
- [ ] **[V1]** Avertissement en cas de modifications non enregistrées à la fermeture
- [ ] **[MVP]** Propriétés du portefeuille : titre ou nom du propriétaire (affiché dans le titre de la fenêtre)
- [ ] **[V1]** Sauvegardes :
  - copie de la version précédente à chaque enregistrement (`.xhb~`)
  - sauvegarde automatique **une fois par jour** (`.bak`) dans un dossier dédié
  - nombre de sauvegardes à conserver, configurable
  - menu « Restaurer une sauvegarde »
- [ ] **[+]** Statistiques du fichier (nombre de comptes, d'opérations, etc.)
- [ ] **[+]** **Anonymiser** le fichier : remplace tous les libellés (pratique pour partager un fichier dans un rapport de bug)
- [ ] **[+]** Écran d'accueil au premier lancement (créer un compte vierge, ouvrir le fichier d'exemple, etc.)
- [ ] **[+]** Glisser-déposer un `.xhb` sur la fenêtre pour l'ouvrir

> Note pour nous : avec SQLite, « enregistrer » devient automatique. Il faut quand même garder les sauvegardes quotidiennes et une forme d'annulation.

---

## 2. Comptes

### Types de compte (classement purement visuel, sans comportement particulier)
- [ ] **[MVP]** Banque, Courant, Épargne, Espèces, Actif, Carte de crédit, Passif (dette)

### Champs d'un compte
- [ ] **[MVP]** Nom, type, **groupe** (texte libre pour organiser la liste), établissement (banque), numéro de compte
- [ ] **[MVP]** **Solde initial** (solde avant la première opération)
- [ ] **[MVP]** Devise du compte
- [ ] **[MVP]** Compte **clôturé** (masqué et exclu des rapports)
- [ ] **[V1]** Site web du compte (bouton « ouvrir le site »)
- [ ] **[V1]** Notes libres
- [ ] **[V1]** **Seuil de découvert** et **solde maximum / plafond de crédit**, avec un avertissement en rouge quand ils sont dépassés
- [ ] **[V1]** Modèle d'opération par défaut (pré-remplit chaque nouvelle opération du compte)
- [ ] **[V1]** Options d'exclusion :
  - exclure du résumé des comptes
  - « hors total » dans le résumé (affiché à part)
  - exclure du budget
  - exclure de tous les rapports
- [ ] **[+]** **Numérotation automatique des chèques** : deux chéquiers par compte, le numéro suivant est pré-rempli quand l'opération est une dépense payée par chèque

### Gestion des comptes
- [ ] **[MVP]** Ajouter, modifier, supprimer (suppression possible seulement si le compte n'a aucune opération)
- [ ] **[MVP]** Réordonner les comptes (le premier s'ouvre par défaut)
- [ ] **[V1]** Recherche rapide dans la liste
- [ ] **[V1]** Masquer temporairement les comptes clôturés
- [ ] **[V1]** Raccourci « Modifier le compte » depuis le résumé principal

---

## 3. Les 4 soldes

HomeBank calcule quatre soldes pour chaque compte et pour le total, et on peut afficher ou masquer chacun d'eux :

- [ ] **[MVP]** **Rapproché** : uniquement les opérations rapprochées (doit égaler le dernier relevé bancaire)
- [ ] **[MVP]** **Pointé** : rapprochées + pointées
- [ ] **[MVP]** **Aujourd'hui** : toutes les opérations jusqu'à aujourd'hui, quel que soit leur statut
- [ ] **[MVP]** **Futur** : toutes les opérations, y compris celles datées dans le futur
- [ ] **[V1]** Les opérations « Rappel » et « Annulée » sont exclues des soldes (option pour inclure les rappels)

---

## 4. Opérations (transactions)

### Champs d'une opération
- [ ] **[MVP]** **Type** fort : Dépense / Revenu / Virement interne
- [ ] **[MVP]** Date (saisie rapide : jour seul, jour/mois, calendrier, flèches haut/bas pour changer le jour, +Maj pour le mois, +Ctrl+Maj pour l'année)
- [ ] **[MVP]** Montant, avec **calcul en ligne** (`12.50+3.20`, évalué de gauche à droite chez HomeBank ; nous pourrons faire un vrai calcul avec priorités)
- [ ] **[MVP]** Compte (ainsi que compte source et compte cible pour un virement)
- [ ] **[MVP]** **Moyen de paiement** : aucun, carte de crédit, chèque, espèces, virement bancaire, carte de débit, ordre permanent, paiement électronique, dépôt, frais bancaires, prélèvement, paiement mobile
- [ ] **[MVP]** **Numéro / Info** : numéro de chèque, date de valeur, identifiant de carte, etc.
- [ ] **[MVP]** Tiers (bénéficiaire ou payeur), créé à la volée s'il n'existe pas
- [ ] **[MVP]** Catégorie (format `Catégorie:Sous-catégorie`), créée à la volée ; la liste montre d'abord les catégories du bon sens (dépense ou revenu)
- [ ] **[MVP]** Mémo (avec autocomplétion sur les X derniers jours, configurable)
- [ ] **[MVP]** **Tags** (plusieurs par opération, axe d'analyse supplémentaire)
- [ ] **[V1]** **Drapeaux de couleur** (6 : rouge, orange, jaune, vert, bleu, violet), avec raccourcis clavier et filtre rapide

### Statuts
- [ ] **[MVP]** Aucun
- [ ] **[MVP]** **Pointé** (la banque l'a enregistrée)
- [ ] **[MVP]** **Rapproché** (vérifié sur le relevé)
- [ ] **[V1]** **Rappel** : reste toujours visible et n'est compté nulle part. Sert à suivre l'argent prêté ou emprunté, ou une facture à payer
- [ ] **[V1]** **Annulée** (void) : ignorée partout
- [ ] **[V1]** **En attente** (pending) : opération « fantôme » à approuver ou rejeter. Elle apparaît :
  - à l'import (si l'option est cochée)
  - quand on saisit une opération datée avant le dernier rapprochement
  - quand on saisit une opération datée de plus de X jours (90 par défaut)
  - elle est signalée par une icône d'alerte sur le compte, une barre d'avertissement, un filtre « Non approuvées » et un menu Approuver/Rejeter

### Ventilation (split)
- [ ] **[MVP]** Répartir une opération sur plusieurs catégories (jusqu'à 60 lignes), chaque ligne ayant catégorie, mémo et montant
- [ ] **[MVP]** Indicateur « reste à ventiler / dépassement / entièrement ventilé »
- [ ] **[V1]** Réordonner les lignes par glisser-déposer
- [ ] Contrainte : un virement interne ne peut pas être ventilé

### Virements internes
- [ ] **[MVP]** Opération liée des deux côtés : la modification d'un côté se répercute de l'autre (sauf date et statut, qui restent indépendants par défaut)
- [ ] **[V1]** Option pour synchroniser aussi la date et/ou le statut
- [ ] **[V1]** **Recherche d'une contrepartie existante** à la création : opération de signe opposé à ±X jours (±10 % si les devises diffèrent), avec un score de correspondance ; on choisit « Utiliser la sélection » ou « Créer nouvelle »
- [ ] **[V1]** Virement entre devises différentes (second montant dans la devise cible, pré-rempli si un taux est connu)
- [ ] **[V1]** Outil « Vérifier les virements internes » (cohérence de chaque compte)

### Saisie
- [ ] **[MVP]** Boutons « Ajouter » (vide les champs, garde ou non la date) et « Ajouter et garder » (conserve tout) pour enchaîner les saisies
- [ ] **[MVP]** **Hériter** : nouvelle opération pré-remplie depuis une opération existante
- [ ] **[MVP]** Remplissage depuis un **modèle**, avec un sélecteur listant modèles et opérations planifiées
- [ ] **[MVP]** Tiers avec catégorie et moyen de paiement **par défaut**, appliqués automatiquement s'ils sont vides
- [ ] **[V1]** Message de confirmation « opération ajoutée » (5 s)
- [ ] **[V1]** Copier / coller des opérations, et « coller à la date du jour »
- [ ] **[V1]** **Édition multiple** : modifier un champ sur plusieurs opérations à la fois (les champs sont pré-remplis avec les valeurs communes)
- [ ] **[V1]** Créer un modèle ou une règle d'affectation depuis les opérations sélectionnées
- [ ] **[V1]** Supprimer une ou plusieurs opérations
- [ ] **[+]** Ouvrir une opération verrouillée en lecture seule

---

## 5. Registre (liste des opérations d'un compte)

- [ ] **[MVP]** Registre d'un compte, et registre **« Toutes les opérations »** (tous comptes confondus)
- [ ] **[MVP]** Colonne **solde courant** (visible quand le tri est par date)
- [ ] **[MVP]** Tri sur toutes les colonnes ; ordre des opérations d'un même jour manuel (monter/descendre) ou automatique (montant décroissant)
- [ ] **[MVP]** Colonnes réordonnables et masquables (configuration réutilisée dans toutes les autres listes d'opérations)
- [ ] **[MVP]** **Recherche rapide** multi-termes : insensible à la casse, sous-chaînes, ordre indifférent, guillemets pour une expression exacte, montants cherchés aussi comme texte
- [ ] **[MVP]** **Filtres rapides** : période, drapeau (dont « sans drapeau »), type (dépense, revenu, « hors virements »), statut (non catégorisées, non rapprochées, non approuvées), réinitialiser
- [ ] **[MVP]** Barre d'info : nombre d'opérations ; pour une sélection, nombre, **somme, moyenne, revenus, dépenses**
- [ ] **[MVP]** Raccourcis clavier pour changer le statut (pointer, rapprocher, remettre à aucun)
- [ ] **[V1]** Icônes « ajoutée / modifiée » pendant la session
- [ ] **[V1]** Fond coloré pour les opérations futures ; montants colorés (dépense, revenu, alerte)
- [ ] **[V1]** Affichage forcé des opérations futures sur X jours
- [ ] **[V1]** Option « masquer les rapprochées » par défaut
- [ ] **[V1]** Libellé « – catégorie requise – » si le compte fait partie du budget et que l'opération n'a pas de catégorie
- [ ] **[V1]** **Verrouillage des opérations rapprochées** (activé par défaut, interrupteur dans le registre)
- [ ] **[V1]** Menu contextuel (clic droit) avec toutes les actions
- [ ] **[V1]** **Détecteur de doublons** : marque les doublons potentiels (même montant, date ± écart)
- [ ] **[V1]** **Vérification du signe des catégories** (dépense classée dans une catégorie de revenu, etc.)
- [ ] **[V1]** Lancer les règles d'affectation automatique sur le compte
- [ ] **[V1]** Export du compte en **QIF**, **CSV** et **PDF** (impression)
- [ ] **[+]** **Énergie vitale** : affiche chaque dépense en heures de travail (« 2h15 »), à partir d'un taux horaire saisi dans les propriétés
- [ ] **[+]** Convertir un compte en euro (outil « Euro minor »)

---

## 6. Rapprochement bancaire

HomeBank n'a **pas d'assistant dédié** : on filtre sur « non rapprochées », on coche ligne par ligne et on surveille le solde rapproché.

- [ ] **[MVP]** Pointer et rapprocher rapidement (clavier et clic)
- [ ] **[MVP]** Date du dernier rapprochement par compte (affichée dans l'infobulle)
- [ ] **[V1]** 💡 *Amélioration possible* : un vrai **assistant de rapprochement** (saisir le solde de début et de fin du relevé, cocher, afficher l'écart en direct, valider)

---

## 7. Opérations planifiées et modèles

### Modèles
- [ ] **[MVP]** Modèles d'opération réutilisables (tous les champs, y compris drapeaux et ventilation)
- [ ] **[MVP]** Créer un modèle depuis une ou plusieurs opérations existantes

### Planification (récurrence)
- [ ] **[MVP]** Activer la planification sur un modèle
- [ ] **[MVP]** Prochaine date d'insertion (mise à jour automatiquement)
- [ ] **[MVP]** Récurrence : tous les X jours, semaines, mois ou années
- [ ] **[V1]** Récurrence avancée : « le premier, deuxième, troisième, quatrième ou dernier lundi… dimanche, ou jour » du mois
- [ ] **[V1]** Gestion du **week-end** : peu importe, avancer avant, ou reporter après
- [ ] **[V1]** Arrêter après X insertions
- [ ] **[MVP]** **Insertion automatique au démarrage** (option). Une opération n'est insérée que si l'échéance est atteinte, qu'elle a un compte et que son montant n'est pas nul ; les montants variables restent donc manuels
- [ ] **[V1]** **Mode du planificateur** (« date maximale d'insertion ») :
  - à échéance (jusqu'à aujourd'hui)
  - jour de paie (tous les X du mois)
  - en avance de X jours
- [ ] **[MVP]** Liste des prochaines échéances sur l'écran principal, avec les **retards** signalés (nombre, jusqu'à 10 puis « +10 »)
- [ ] **[MVP]** Actions sur une ou plusieurs lignes : **Passer** (skip), **Modifier et insérer**, **Insérer**
- [ ] **[V1]** Filtre de la liste : ce mois-ci, le mois prochain, 30, 60 ou 90 jours, jusqu'à la date maximale, tout (les retards restent toujours visibles)
- [ ] **[+]** Copier ou imprimer la liste

---

## 8. Catégories

- [ ] **[MVP]** Catégories sur **2 niveaux** (catégorie et sous-catégorie)
- [ ] **[MVP]** Type de catégorie : dépense ou revenu
- [ ] **[MVP]** Ajouter, modifier, supprimer (supprimer une catégorie supprime aussi ses sous-catégories)
- [ ] **[MVP]** **Déplacer / Fusionner** une catégorie dans une autre
- [ ] **[V1]** **Masquer** une catégorie obsolète des listes déroulantes, sans la supprimer
- [ ] **[V1]** Compteurs d'utilisation (opérations, tiers, modèles, règles)
- [ ] **[V1]** Supprimer les catégories inutilisées
- [ ] **[V1]** Recherche rapide ; filtre dépense ou revenu
- [ ] **[V1]** Import et export CSV de la liste

## 9. Tiers (bénéficiaires et payeurs)

- [ ] **[MVP]** Ajouter, modifier, supprimer ; **déplacer / fusionner**
- [ ] **[MVP]** **Catégorie et moyen de paiement par défaut**
- [ ] **[V1]** Masquer, compteurs d'utilisation, supprimer les inutilisés, recherche rapide
- [ ] **[V1]** Notes sur le tiers
- [ ] **[V1]** Import et export CSV

## 10. Tags

- [ ] **[MVP]** Ajouter, modifier, supprimer, déplacer / fusionner
- [ ] **[V1]** Import et export CSV

---

## 11. Règles d'affectation automatique

- [ ] **[MVP]** Condition : texte cherché dans le **mémo** ou dans le **tiers**
- [ ] **[MVP]** Options : **sensible à la casse**, **expression régulière**
- [ ] **[V1]** Condition supplémentaire optionnelle sur le **montant**
- [ ] **[MVP]** Actions : affecter un **tiers**, une **catégorie**, un **moyen de paiement**, des **tags**
- [ ] **[MVP]** Pour chaque action : désactivé, **seulement si le champ est vide**, ou **écraser**
- [ ] **[MVP]** **Ordre des règles** (évaluées dans l'ordre de la liste), avec monter, descendre et « déplacer à la position X »
- [ ] **[V1]** Notes sur la règle ; dupliquer une règle ; recherche rapide ; tri sur toutes les colonnes
- [ ] **[V1]** Alerte visuelle sur les espaces au début ou à la fin du texte
- [ ] **[MVP]** Déclenchement **après chaque import**, ou manuellement sur un compte
- [ ] **[V1]** Créer des règles en masse depuis des opérations sélectionnées

---

## 12. Import et export

### Import
- [ ] **[MVP]** Formats : **OFX/QFX** (recommandé), **QIF**, **CSV**
- [ ] **[MVP]** Import de **plusieurs fichiers à la fois**, y compris par glisser-déposer
- [ ] **[MVP]** Assistant en étapes : fichiers, puis réglages par compte, puis confirmation
- [ ] **[MVP]** Choix du compte cible : nouveau compte, nouveau compte global (fusion de plusieurs fichiers), compte existant, ou ignorer
- [ ] **[MVP]** **Détection automatique du compte cible** (numéro de compte OFX, puis nom, puis nom de fichier)
- [ ] **[MVP]** Cocher ou décocher chaque opération (tout, aucune, inverser)
- [ ] **[MVP]** **Détection des doublons** :
  - OFX : identifiant `FITID` identique
  - sinon : date, montant, mémo, numéro, tiers et catégorie identiques
  - **opérations similaires déjà présentes** dans le compte cible (même montant, date ± écart réglable)
- [ ] **[V1]** Import en statut « en attente »
- [ ] **[MVP]** Après l'import : **appliquer les valeurs par défaut des tiers** et **lancer les règles d'affectation**
- [ ] **[V1]** Options : ordre des dates (j-m-a, m-j-a, a-m-j), mémo et tiers en casse « phrase »
- [ ] **[V1]** Options OFX : que faire du champ `NAME` (ignorer, mémo, tiers) et du champ `MEMO` (ignorer, ajouter à info, mémo ou tiers)
- [ ] **[V1]** Options QIF : importer les mémos, inverser mémo et tiers
- [ ] **[V1]** Séparateur CSV : tabulation, virgule, point-virgule, espace
- [ ] 💡 *Amélioration possible* : le CSV de HomeBank impose **son propre format** (il faut retravailler le fichier de la banque dans un tableur). Nous pouvons proposer un **mappeur de colonnes** qui s'adapte à n'importe quel CSV bancaire et mémorise le mapping par banque.

### Export
- [ ] **[V1]** Tout le portefeuille en QIF
- [ ] **[V1]** Un compte en QIF, CSV (avec colonne statut et lignes de ventilation en option) ou PDF
- [ ] **[V1]** Résultats et détails des rapports : copier dans le presse-papier ou exporter en CSV
- [ ] **[V1]** Budget, catégories, tiers et tags en CSV

---

## 13. Budget

- [ ] **[MVP]** Budget **par catégorie** (et sous-catégorie)
- [ ] **[MVP]** Montant **identique chaque mois** ou **différent par mois** (janvier → décembre)
- [ ] **[MVP]** Budget de dépenses **et** de revenus
- [ ] **[V1]** Vue « tableau » (toutes les catégories × 12 mois, édition dans les cellules)
- [ ] **[V1]** « Forcer le suivi » d'une catégorie même sans budget
- [ ] **[V1]** Comptes exclus du budget
- [ ] **[V1]** Effacer une ligne, effacer tout ; import et export CSV
- [ ] **[V1]** Option : ne pas compter comme « hors budget » les sous-catégories sans budget dont le parent en a un
- [ ] Limite de HomeBank : le budget est **global** (le même chaque année ; pour changer d'une année à l'autre, il faut passer par l'export et l'import CSV).
  💡 *Amélioration possible* : un budget **par année ou par mois réel**, avec report du reste (style « enveloppes »).

---

## 14. Rapports et analyses

### Écran principal (tableau de bord)
- [ ] **[MVP]** **Résumé des comptes**, groupé par type, groupe ou établissement, avec les 4 soldes (colonnes configurables) et un total général
- [ ] **[MVP]** Infobulle par compte : dernier rapprochement, marge avant découvert, marge avant le plafond
- [ ] **[MVP]** **Graphique « Total »** (donut) : top X des dépenses par catégorie, tiers ou compte ; ou solde par compte ou groupe de comptes
- [ ] **[MVP]** **Graphique « Temps »** : dépenses et/ou revenus par mois ; solde par compte, groupe ou global
- [ ] **[V1]** Option « montant brut » : signe de l'opération au lieu du signe de la catégorie
- [ ] **[MVP]** Listes du bas : **planifiées**, **futures**, **rappels**
- [ ] **[V1]** Afficher ou masquer chaque bloc ; période et nombre X configurables

### Rapport Statistiques (le principal)
- [ ] **[MVP]** Vue par : **catégorie, sous-catégorie, tiers, tag, compte, groupe de comptes, mois, semestre, année**
- [ ] **[MVP]** Mode **Total** (dépenses, revenus ou solde ; tri par montant) et mode **Temps** (par jour, semaine, mois, trimestre, semestre ou année)
- [ ] **[MVP]** Affichage en **tableau**, **barres**, **donut**, **barres empilées**, **barres empilées 100 %**
- [ ] **[V1]** **Exploration (drill-down)** des catégories vers leurs sous-catégories, en cliquant sur le graphique ou la légende, avec un fil d'Ariane
- [ ] **[V1]** Mode « solde » quand la vue est par compte
- [ ] **[V1]** Colonne de pourcentage
- [ ] **[MVP]** **Liste détaillée** des opérations de l'élément sélectionné
- [ ] **[V1]** Inclure ou non les virements internes (exclus par défaut)
- [ ] **[V1]** **Prévision de trésorerie** à partir des opérations planifiées (style pointillé et ombré, sur X mois)
- [ ] **[V1]** Zoom horizontal sur le graphique

### Rapport Tendance dans le temps
- [ ] **[V1]** Évolution d'un ou plusieurs comptes, catégories, tiers ou tags (sélection multiple)
- [ ] **[V1]** Intervalle : jour, semaine, mois, trimestre, année ; mode **cumulé**
- [ ] **[V1]** Tableau et courbes ; afficher les périodes vides

### Rapport Solde
- [ ] **[V1]** Évolution du solde d'un ou plusieurs comptes (tableau et courbe)
- [ ] **[V1]** **Mise en évidence des jours sous le découvert** (en rouge, avec le compte « 2/28 sous −500 € »)
- [ ] **[V1]** Option d'inclure les virements entre les comptes sélectionnés

### Rapport Budget
- [ ] **[MVP]** Dépensé, budget, écart et **taux de réalisation** par catégorie
- [ ] **[MVP]** Ligne **« Hors budget »** pour repérer les fuites
- [ ] **[V1]** Mode Total ou mode Temps (mois par mois)
- [ ] **[V1]** Filtre : dépenses et revenus, dépenses seules, revenus seuls ; « seulement les dépassements » ; « jusqu'à aujourd'hui »
- [ ] **[V1]** Graphique en **barres empilées**

### Rapport Coût des véhicules
- [ ] **[+]** Une catégorie par véhicule ; dans le mémo des pleins : `d=92458` (compteur), `v=45.23` (plein complet), `v~15.41` (plein partiel)
- [ ] **[+]** Résultats : kilométrage, consommation (L/100 km), coût du carburant, autres coûts, coût total, coût aux 100 km, prix moyen au litre
- [ ] **[+]** Unités en miles et gallons ; véhicule par défaut
- [ ] 💡 *Amélioration possible* : de **vrais champs** (kilométrage, litres) plutôt qu'une syntaxe cachée dans le mémo

### Commun à tous les rapports
- [ ] **[MVP]** Sélecteur de période riche : jour, semaine, quinzaine, mois, trimestre, année (passé, présent, futur) ; X derniers jours ; 12 derniers mois ; « 30 jours autour » ; dates libres
- [ ] **[MVP]** **Filtre complet** (voir section 15)
- [ ] **[V1]** **Filtres favoris** enregistrés par portefeuille (enregistrer sous, renommer, supprimer)
- [ ] **[V1]** Infobulle qui récapitule les filtres actifs
- [ ] **[V1]** Impression ou export PDF des graphiques
- [ ] **[V1]** **Palettes de couleurs** pour les graphiques (8 au choix)
- [ ] **[V1]** **Exercice fiscal** configurable (date de début)

---

## 15. Filtre avancé (registre et rapports)

Chaque section peut être activée ou désactivée, en mode **Inclure** ou **Exclure** :

- [ ] **[MVP]** **Date** (toujours active)
- [ ] **[MVP]** **Type** : dépense, revenu, virement sortant, virement entrant
- [ ] **[MVP]** **Statut** : aucun, pointé, rapproché
- [ ] **[MVP]** **Comptes**, **tiers**, **catégories**, **tags**, **moyens de paiement** (listes à cocher avec tout, aucun, inverser)
- [ ] **[MVP]** **Montant** min et max
- [ ] **[MVP]** **Texte** dans le mémo ou l'info (sensible à la casse en option)
- [ ] **[V1]** Toujours afficher : rappels, annulées, ajoutées, modifiées

---

## 16. Devises

- [ ] **[V1]** **Multi-devises** : une devise de base et une devise par compte
- [ ] **[V1]** Ajout depuis la liste ISO 4217, ou **devise personnalisée** (crypto, devise disparue)
- [ ] **[V1]** Taux de change avec date de mise à jour ; **mise à jour en ligne** (API frankfurter.app par défaut, ou fixer.io avec une clé), au démarrage en option
- [ ] **[V1]** Format par devise (symbole avant ou après, séparateur décimal et de milliers, nombre de décimales)
- [ ] **[+]** « Euro minor » : afficher les montants dans une seconde devise (ancien franc, par exemple) et convertir un compte

---

## 17. Préférences

- [ ] **[MVP]** Langue de l'interface ; format de date
- [ ] **[MVP]** Thème clair ou sombre
- [ ] **[V1]** Couleurs : dépense, revenu, alerte, fond des opérations futures ; colorer les montants ou non
- [ ] **[V1]** Lignes de grille dans les listes
- [ ] **[V1]** Taille de police
- [ ] **[V1]** **Moyens de paiement** : réordonner et masquer ceux qu'on n'utilise pas
- [ ] **[V1]** Période par défaut du registre et des rapports
- [ ] **[V1]** Options du registre : futur sur X jours, masquer les rapprochées, tri des opérations d'un même jour
- [ ] **[V1]** Sécurité : verrouiller les rapprochées ; « en attente » pour les opérations saisies avant le dernier rapprochement ou il y a plus de X jours
- [ ] **[V1]** Saisie : garder la dernière date, autocomplétion du mémo sur X jours, afficher la liste des modèles en modification
- [ ] **[V1]** Virements : toujours afficher la recherche de contrepartie, écart de dates, synchroniser date et statut
- [ ] **[V1]** Options d'import (voir section 12)
- [ ] **[V1]** Options des rapports : nombre d'éléments dans le donut, détails visibles par défaut, colonne %, inclure les virements
- [ ] **[V1]** Prévision : activer, nombre de mois
- [ ] **[V1]** Sauvegardes : activer, nombre à conserver
- [ ] **[V1]** Dossiers par défaut : portefeuilles, sauvegardes, import, export
- [ ] **[+]** Écran de démarrage (splash), jeux d'icônes

---

## 18. Ergonomie générale

- [ ] **[MVP]** Navigation complète au clavier, raccourcis partout, Échap pour fermer
- [ ] **[MVP]** Sélection multiple (Maj et Ctrl) dans les listes
- [ ] **[MVP]** Autocomplétion des tiers et des catégories dès les premières lettres
- [ ] **[V1]** Largeur des colonnes mémorisée ; double-clic sur l'en-tête pour l'ajuster au contenu
- [ ] **[V1]** **Fenêtres multiples** (comparer deux comptes ou deux rapports côte à côte). Dans une app moderne, on peut le faire avec des onglets ou un écran partagé.
- [ ] **[+]** Impression des listes

---

## 19. Cas d'usage que HomeBank gère « à la main » (sans fonction dédiée)

Ce sont des pistes pour faire **mieux** que HomeBank :

- 💡 **Prêt immobilier ou crédit** : HomeBank conseille un compte « Passif » et des opérations planifiées, puis l'import du tableau d'amortissement en CSV. *Nous pourrions proposer un module crédit qui génère le tableau d'amortissement à partir du capital, du taux, de la durée et de l'assurance.*
- 💡 **Argent prêté ou emprunté** : HomeBank utilise le statut « Rappel ». L'auteur évoque une synthèse sur l'écran principal qu'il n'a jamais faite. *Nous pourrions afficher une vue « Qui me doit quoi » par tiers.*
- 💡 **Rapprochement** : pas d'assistant (voir section 6).
- 💡 **Budget annuel différent** : passe par l'import et l'export CSV (voir section 13).
- 💡 **CSV bancaire** : format imposé (voir section 12).

---

## 20. Format `.xhb` à importer (pour la migration)

Le fichier est un XML qui contient : propriétés du portefeuille, devises, comptes, tiers, catégories (avec budget), tags, règles d'affectation, modèles et planifications, et opérations (avec ventilations, tags, drapeaux, statut, liaison des virements).
→ À analyser précisément à partir de **ton propre fichier `.xhb`** au moment de coder l'import.

---
