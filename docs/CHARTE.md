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

## Couleurs

| Nom | Hex | Rôle dans le logo | Rôle dans l'app |
|---|---|---|---|
| **Bleu nuit** | `#1E3A8A` | Fond de l'icône, « Rele » | Couleur principale en thème clair (boutons, élément actif) |
| **Bleu** | `#3B82F6` | « veo » sur fond clair | Couleur principale en thème sombre, anneau de focus |
| **Bleu ciel** | `#93C5FD` | Petits points de l'icône, « veo » sur fond sombre | Accent et focus en thème sombre |
| **Blanc** | `#FFFFFF` | Gros points de l'icône | Cartes en thème clair |
| **Fond nuit** | `#0F172A` | Fond du logo sombre | Fond de l'app en thème sombre |

Neutres de l'interface : texte `#111827`, texte secondaire `#4B5563`, bordures `#E5E7EB`, fond clair `#F8FAFC`.

Montants : revenus en vert (`#047857` clair, `#34D399` sombre), dépenses en rouge (`#B91C1C` clair, `#FCA5A5` sombre). Les deux se distinguent aussi par la luminosité, pas seulement par la teinte.

Toutes les couleurs sont définies en variables CSS dans `src/styles/index.css` (thèmes clair et sombre).

## Typographie

| Police | Usage | Licence |
|---|---|---|
| **Lexend** SemiBold (600), approche −3 % | Logo, titres (`font-display`) | OFL (Google Fonts) |
| **Inter** | Texte de l'interface et montants (chiffres tabulaires : classe `tabular`) | OFL |

Les deux polices sont **embarquées dans l'app** (paquets `@fontsource-variable`) : rien n'est chargé depuis Internet.

> Inter pour le texte courant est un choix de l'interface, pas de la charte du logo : elle est plus compacte que Lexend pour les tableaux denses et ses chiffres s'alignent en colonnes. À changer si tu préfères tout en Lexend.
