# Direction UI / UX — Releveo

> Version 2 du 28/11/2026, après ton retour sur la première proposition. Complète la [charte graphique](CHARTE.md).

## Le sujet, tel que tu l'utilises

- **Le rythme est mensuel.** Une fois par mois, la banque envoie le relevé du mois précédent. Tu **importes le fichier OFX du mois entier**, puis tu le passes en revue. Tu ne saisis pas au jour le jour.
- **Le travail principal de l'app** est donc d'accompagner ce **rituel du relevé** :
  1. importer le fichier ;
  2. catégoriser ce que l'app n'a pas reconnu ;
  3. pointer ;
  4. rapprocher avec le solde du relevé.

  Ensuite, l'app doit dire comment ce mois se compare aux autres.
- **L'unité de l'app est le mois**, pas le jour. Le nom le dit d'ailleurs : *relevé*.

Ce qui a changé par rapport à la version 1 :
- le calendrier par jour **disparaît** : il ne sert à rien pour un import mensuel ;
- la barre latérale **disparaît** au profit d'une navigation en haut et d'une **frise des mois**.

## L'élément signature : la frise des relevés

En haut de l'écran Relevés court une frise des 12 derniers mois. C'est à la fois **la navigation et la vue d'ensemble de l'année**. Chaque mois montre :
- une **barre de solde** : vers le haut en sarcelle si tu as gagné plus que dépensé, vers le bas en orange sinon. Les mois en déficit sautent aux yeux ;
- son **état**, avec les points du logo :
  - `●` rapproché (mois terminé) ;
  - `◐` en cours de traitement ;
  - `○` relevé pas encore importé.

Un clic ouvre le mois. Toute l'audace visuelle est mise là ; le reste est calme.

## L'écran d'un mois

```
┌ ▣ Releveo   Relevés  Analyse  Budget  Échéances        ⌕ Rechercher  Ctrl K   ⚙   ─ ▢ ✕ ┐
├────────────────────────────────────────────────────────────────────────────────────────┤
│  déc. jan. fév. mars avr. mai juin juil. août sept. oct. [nov.] déc.                    │ ← frise
│   ▂    ▃   ▁    ▅    ▂   ▄   ▃    ▇     ▂    ▃     ▄     ▆    ·                         │   (barres de solde)
│   ●    ●   ●    ●    ●   ●   ●    ●     ●    ●     ●     ◐    ○                         │   (états)
├────────────────────────────────────────────────────────────────────────────────────────┤
│  Novembre 2026                                           [ Catégoriser 3 opérations ]  │ ← titre en Lexend
│  +385,49 € ce mois   Entrées 2 524,20 €   Sorties 2 138,71 €                            │
│  ① Importé ✓   ② Catégoriser (3)   ③ Pointer (12)   ④ Rapprocher                       │ ← parcours du relevé
│                                                                                        │
│  Compte courant  2 140,52 €    Espèces  85,00 €    Livret A  9 050,00 €    …           │ ← comptes du mois
│ ┌ Opérations de novembre ────────────────────────┐   Où est parti l'argent            │
│ │ [Toutes] [À catégoriser 3] [À pointer 12]  ⌕   │   Logement   ███████▏| 915 €        │ ← barres + repère
│ │ ○ 28 nov.  Supermarché    Courses     −38,90 € │   Alimentation ████▌ |  487 €       │   de moyenne
│ │ …                                              │   Transport  ███|     307 €         │
│ └────────────────────────────────────────────────┘                                     │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Le parcours du relevé** est une vraie séquence, donc il est numéroté. Le bouton principal propose toujours **l'étape suivante** (« Catégoriser 3 opérations », puis « Pointer 12 opérations », puis « Rapprocher avec le relevé »).
- **Où est parti l'argent** compare chaque catégorie du mois à **ta moyenne sur 12 mois** (un trait vertical). On voit tout de suite ce qui dérape ce mois-ci.
- Le contenu est aligné à gauche ; les montants sont alignés à droite sur leurs chiffres.

## La barre du haut et les boutons de fenêtre

- Une seule barre de 48 px : logo, **onglets** (Relevés, Analyse, Budget, Échéances), recherche `Ctrl+K`, menu réglages. On la saisit pour déplacer la fenêtre et on double-clique pour l'agrandir.
- **Les boutons de fenêtre sont dessinés par l'app** dans le même style que le reste : traits fins, coins arrondis, une petite pastille au survol. « Fermer » se teinte en rouge au survol, pour qu'on ne le confonde jamais. Ils ne copient plus l'aspect de Windows.
- Supprimer la barre latérale libère ~240 px pour le registre, qui est l'écran où tu passes le plus de temps.

## Couleurs (inchangées)

| Nom | Hex | Rôle |
|---|---|---|
| **Encre** | `#0E1B3D` | Texte principal |
| **Bleu nuit** | `#1E3A8A` | Marque, onglet actif, mois sélectionné |
| **Bleu ciel** | `#93C5FD` | Accents doux, états en sombre |
| **Papier** | `#F4F6FA` | Fond de l'app |
| **Revenu** | `#0F766E` | Sarcelle : montants positifs, mois excédentaires |
| **Dépense** | `#C2410C` | Orange brûlé : montants négatifs, mois déficitaires, dépassements |

## Typographie (inchangée)

- **Lexend** : titres (le nom du mois en grand) et montants isolés.
- **Instrument Sans** : texte et tableaux, avec des chiffres tabulaires.

Aucun libellé en majuscules ; tout en casse de phrase.

## Principes

1. **Le mois d'abord.** Tout écran répond à « où en est ce relevé, et comment se compare ce mois ».
2. **L'étape suivante est toujours visible.** L'app te guide dans le rituel du relevé sans que tu aies à réfléchir.
3. **Le clavier partout** : `Ctrl+K`, filtres, pointage.
4. **Une seule animation** : la frise se dessine à l'ouverture. Les autres mouvements répondent à une action. Tout se coupe si Windows demande de réduire les animations.
5. **Les mots de l'utilisateur** : « Importer le relevé », « Pointer », « Rapprocher ».

## Relecture du plan (ce que j'ai écarté)

- *Écarté* : un **tableau de bord générique** (cartes « Solde / Entrées / Sorties » côte à côte). *Remplacé par* : le titre du mois en grand avec son résultat, puis le parcours du relevé, qui dit quoi faire.
- *Écarté* : des **onglets de navigation dans une barre latérale**. *Remplacés par* : onglets dans la barre de titre et frise des mois, qui navigue dans le temps.
- *Écarté* : un **graphique en camembert** des catégories. *Remplacé par* : des barres horizontales avec le repère de ta moyenne, plus faciles à comparer.

## Limites connues

- Les boutons de fenêtre étant dessinés par l'app, Windows 11 n'affiche plus le menu d'ancrage au survol du bouton agrandir. `Win+Z` et le glisser vers les bords de l'écran fonctionnent toujours.
- **Données d'exemple** pour l'instant, signalées comme telles. Seul novembre est détaillé.
