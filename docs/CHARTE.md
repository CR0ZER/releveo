# Charte graphique — Releveo

> Source : canvas de design « Releveo — logos », page **Final** (28/11/2026).
> Fichiers du logo : [`assets/brand/`](../assets/brand/).

## Logo

**Symbole** : une trame de 3 × 3 points qui **grossissent en diagonale**, du coin inférieur gauche vers le coin supérieur droit. C'est l'idée d'une croissance régulière. Les trois plus gros points (en haut à droite) ressortent en blanc.

| Fichier | Usage |
|---|---|
| `icone.svg` | Icône de l'app (fond bleu nuit, coins arrondis de rayon 108/480). Source des icônes Windows (`npx tauri icon assets/brand/icone.svg`) |
| `icone-carree.svg` | Même icône, sans coins arrondis (pour les plateformes qui arrondissent elles-mêmes) |
| `symbole.svg` | Symbole seul, sans fond, sur fond clair (points bleu et bleu nuit) |
| `symbole-monochrome.svg` | Symbole d'une seule couleur (`currentColor`) : noir sur clair, blanc sur sombre |

**Logo horizontal** : l'icône suivie du mot « Releveo » en deux couleurs :

| Fond | « Rele » | « veo » |
|---|---|---|
| Clair | `#1E3A8A` bleu nuit | `#3B82F6` bleu |
| Sombre (`#0F172A`) | `#FFFFFF` blanc | `#93C5FD` bleu ciel |

Dans l'app, il est dessiné par le composant `Logo` (`src/components/brand/logo.tsx`), qui suit le thème automatiquement.

Lisibilité vérifiée de 128 px à 16 px.

**Images du README** ([`assets/brand/readme/`](../assets/brand/readme/)), faites avec Claude Design, textes vectorisés (aucune police à charger) :

| Fichier | Usage |
|---|---|
| `banner-light.svg`, `banner-dark.svg` | Bannière en tête du README (1760 × 400), selon le thème du lecteur |
| `download-light.svg`, `download-dark.svg` | Bouton « Télécharger pour Windows » (640 × 144) |
| `social-preview.png` (et sa source `.svg`) | Image des liens partagés (1280 × 640), à déposer dans *Settings → General → Social preview* sur GitHub |

## Couleurs

| Nom | Hex | Rôle dans le logo | Rôle dans l'app |
|---|---|---|---|
| **Bleu nuit** | `#1E3A8A` | Fond de l'icône, « Rele » | Couleur principale en thème clair (boutons, élément actif) |
| **Bleu** | `#3B82F6` | « veo » sur fond clair | Couleur principale en thème sombre, anneau de focus |
| **Bleu ciel** | `#93C5FD` | Petits points de l'icône, « veo » sur fond sombre | Accent et focus en thème sombre |
| **Blanc** | `#FFFFFF` | Gros points de l'icône | Cartes en thème clair |
| **Fond nuit** | `#0F172A` | Fond du logo sombre | Fond de l'app en thème sombre |

Neutres de l'interface : encre `#0E1B3D` (texte), texte secondaire `#56627E`, bordures `#E1E6EF`, papier `#F4F6FA` (fond clair).

Montants : revenus en sarcelle (`#0F766E` clair, `#2DD4BF` sombre), dépenses en orange brûlé (`#C2410C` clair, `#FB923C` sombre). Ce couple reste lisible pour les daltoniens et ne se confond pas avec le bleu de la marque.

Toutes les couleurs sont définies en variables CSS dans `src/styles/index.css` (thèmes clair et sombre).

## Typographie

| Police | Usage | Licence |
|---|---|---|
| **Lexend** SemiBold (600), approche −3 % | Logo, titres et grands montants (`font-display`) | OFL (Google Fonts) |
| **Instrument Sans** | Texte de l'interface et tableaux, avec chiffres tabulaires (classe `tabular`) pour aligner les montants | OFL |

Les deux polices sont **embarquées dans l'app** (paquets `@fontsource-variable`) : rien n'est chargé depuis Internet.

Lexend n'a pas de chiffres tabulaires : elle sert pour les montants isolés (le solde de l'Accueil), jamais pour des colonnes.

## Interface

La direction de l'interface (couleurs complètes, mise en page, principes) est décrite dans [DESIGN.md](DESIGN.md).
