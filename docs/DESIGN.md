# Direction UI / UX — Releveo

> Proposition du 28/11/2026. Complète la [charte graphique](CHARTE.md), qui fixe le logo et ses couleurs.

## Le sujet

- **Quoi** : un logiciel de comptes personnels, sur une tour Windows, pour une seule personne qui tient ses comptes sérieusement depuis des années (venant de HomeBank).
- **Son travail principal** : savoir en un coup d'œil **où j'en suis** (soldes, fin de mois, ce qui arrive), puis **saisir, pointer et vérifier** des opérations vite, au clavier.
- **Le vocabulaire du sujet** : le *relevé* bancaire (d'où le nom), les lignes d'un registre, le *pointage* (la petite marque qu'on fait à côté de chaque ligne vérifiée), les jours du mois.

## L'idée qui rend Releveo reconnaissable

Le logo est une **trame de points qui grossissent**. On en fait le langage visuel de l'app, là où il porte une information. Ce n'est pas une décoration.

1. **Le calendrier en points** (élément signature de l'Accueil) : chaque jour du mois est un point dont la **taille est proportionnelle aux dépenses du jour**. Un mois se lit comme une trame : les gros points sautent aux yeux (courses, loyer), les jours calmes restent minuscules. Les jours à venir montrent en **cercles creux** les opérations planifiées. C'est le logo, animé par tes propres données.
2. **Le pointage en points** : le statut d'une opération est un point qui se remplit, comme la marque au crayon sur un relevé.
   - `○` aucun
   - `◐` pointé (la banque l'a enregistrée)
   - `●` rapproché (vérifié sur le relevé)

   Un clic le fait avancer.

Toute l'audace est mise là. Le reste est calme et discipliné.

## Couleurs

| Nom | Hex | Rôle |
|---|---|---|
| **Encre** | `#0E1B3D` | Texte principal en thème clair : un bleu-noir d'encre, pas un gris |
| **Bleu nuit** | `#1E3A8A` | Marque, élément actif, gros points du calendrier |
| **Bleu ciel** | `#93C5FD` | Petits points, accents doux |
| **Papier** | `#F4F6FA` | Fond de l'app : un blanc légèrement froid, comme un relevé |
| **Revenu** | `#0F766E` | Sarcelle : montants positifs |
| **Dépense** | `#C2410C` | Orange brûlé : montants négatifs, dépassements |

Les revenus et les dépenses s'opposent en **bleu-vert et orange** plutôt qu'en vert et rouge. Le couple reste lisible pour les daltoniens, il diffère aussi en luminosité, et il ne se confond pas avec le bleu de la marque.

En thème sombre, le fond est le **bleu nuit profond de la charte** (`#0F172A`), jamais du noir.

## Typographie

| Police | Rôle |
|---|---|
| **Lexend** (celle du logo) | Titres et **gros montants**. Les euros sont en grand et les centimes plus petits et plus clairs : le montant devient un élément graphique |
| **Instrument Sans** | Texte et tableaux : plus étroite que Lexend, nette dans les listes denses, chiffres tabulaires pour aligner les colonnes |

Échelle de tailles : 12 · 13 · 15 (texte) · 18 · 24 · 32 · 56 (solde principal).

Règles :
- jamais de libellés en MAJUSCULES espacées ;
- pas de surtitre au-dessus des titres ;
- tout en casse de phrase.

## Mise en page

**Une seule surface.** La barre de titre Windows disparaît. La barre latérale monte jusqu'en haut de la fenêtre, avec le logo à la place de la petite icône. La zone de titre est intégrée à la page : on peut la saisir pour déplacer la fenêtre, et on double-clique pour l'agrandir. Les boutons réduire, agrandir et fermer sont dessinés par l'app, aux dimensions et emplacements de Windows. « Fermer » devient rouge au survol, comme partout sous Windows.

```
┌──────────────┬────────────────────────────────────────────────┬──┬──┬──┐
│ ▣ Releveo    │ Accueil                    [⌕ Rechercher Ctrl K]│ ─│ ▢│ ✕│ ← zone de titre (déplaçable)
│              ├────────────────────────────────────────────────┴──┴──┴──┤
│ ⌂ Accueil    │                                                          │
│ ≡ Opérations │  Patrimoine            12 480,35 €                       │
│ ↻ Planifiées │                        +312 € depuis le 1er novembre     │
│ ◔ Budget     │                                                          │
│ ▥ Rapports   │  ┌ Novembre ───────────────────┐  ┌ À venir ──────────┐  │
│              │  │ L  M  M  J  V  S  D         │  │ lun. 1 déc. Loyer │  │
│ Comptes      │  │ ·  •  ●  ·  ⬤  •  ·         │  │ mar. 2 déc. Box   │  │
│ Courant 2 140│  │ •  ·  ⬤  •  ·  ○  ○         │  └───────────────────┘  │
│ Livret A 9 0…│  └─────────────────────────────┘                         │
│              │  Dernières opérations                                    │
│ ⚙ Réglages ◐ │  ○ 27 nov. Supermarché     Courses        −64,20 €      │
└──────────────┴──────────────────────────────────────────────────────────┘
```

- Le contenu est **aligné à gauche** sur une colonne de lecture. Les montants sont **alignés à droite** sur leurs chiffres.
- Les comptes de la barre latérale affichent leur **solde** : c'est l'information qu'on cherche le plus souvent.
- Le registre est une **liste continue groupée par jour** (un en-tête de jour qui reste visible au défilement), et non des cartes. On lit un relevé, pas un tableau de bord.

## Principes

1. **L'information d'abord.** Chaque trait, point ou bordure dit quelque chose : statut, montant, jour. On n'ajoute rien de décoratif.
2. **Le clavier partout.** `Ctrl+K` pour tout, la navigation dans les listes, et le pointage sans souris.
3. **Une seule animation qui compte** : à l'ouverture de l'Accueil, les points du mois apparaissent jour après jour. Les autres mouvements répondent à une action (pointer, ouvrir). Tout se coupe si Windows demande de réduire les animations.
4. **Les états vides donnent la marche à suivre.** Un écran vide dit quoi faire ensuite.
5. **Les mots de l'utilisateur.** « Pointer », « Rapprocher », « Fin de mois estimée » ; jamais de jargon technique.

## Ce que j'ai écarté (relecture du plan)

- *Écarté* : le tableau de bord en **cartes identiques avec ombres** et un gros chiffre en dégradé, réflexe classique d'une app de finance. *Remplacé par* : un solde typographique (Lexend, centimes en retrait) et le calendrier en points comme pièce maîtresse.
- *Écarté* : **Inter** pour le texte, la police par défaut de toutes les interfaces. *Remplacée par* **Instrument Sans**, plus étroite et plus personnelle, avec des chiffres tabulaires (à vérifier au rendu).
- *Écarté* : **vert et rouge** pour les montants. *Remplacés par* sarcelle et orange brûlé (voir plus haut).
- *Écarté* : les **libellés en majuscules** (« COMPTES ») de la première version. *Remplacés par* la casse de phrase.

## Limites connues

- Avec une barre de titre personnalisée, Windows 11 n'affiche plus le menu des **dispositions d'ancrage** au survol du bouton agrandir. `Win + Z` et le glisser vers les bords de l'écran fonctionnent toujours.
- Les écrans Accueil et Opérations utilisent pour l'instant des **données d'exemple**, signalées comme telles. Ils seront branchés sur tes vraies données aux étapes 2 et 3.
