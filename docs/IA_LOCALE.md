# Intégration de l'IA 100 % locale

> Proposition du 28/11/2026, **mise à jour le 13/12/2026** (décisions validées) : l'IA légère devient **intégrée à l'app et active par défaut**, sans le mot « IA » dans l'interface ; l'**IA complète** passe en **v3**, après une phase de conception (sections 5, 7 et 9). Méthode de travail pour l'IA : section 8. Aucune donnée ne quitte le PC.
> Les modèles cités sont les meilleurs candidats publics à cette date. On les départagera par un **banc d'essai sur tes vraies données** avant de figer le choix (voir section 6).

---

## 1. Ta machine

| Composant | Mesuré | Ce que ça permet |
|---|---|---|
| GPU | **NVIDIA RTX 5070, 12 Go de VRAM** (Blackwell) | Modèles de langage jusqu'à environ 12-14 milliards de paramètres en 4 bits, avec de la marge pour le contexte |
| CPU | **AMD Ryzen 7 8745HX**, 8 cœurs / 16 threads | Petits modèles (embeddings, classification) sur le CPU en quelques millisecondes |
| RAM | **32 Go** | Confortable : l'app, le modèle et Windows tiennent ensemble |
| Disque | 248 Go libres sur C: | 6 à 10 Go de modèles, aucun souci |

C'est une **tour fixe** : pas de contrainte de batterie ni de chauffe. Le gros modèle reste quand même **chargé à la demande**, puis **déchargé après un délai d'inactivité réglable**, pour rendre les 12 Go de VRAM aux jeux et aux autres applications.

---

## 2. Architecture en 3 étages

Chaque étage ne sert que là où il est utile. L'app fonctionne parfaitement **sans** l'étage 3.

```
┌──────────────────────────────────────────────────────────────┐
│  Étage 3 — Modèle de langage local (GPU, chargé à la demande)│
│  chat, nettoyage de libellés, import CSV/PDF, bilans         │
│  → llama-server (llama.cpp) lancé par l'app, en local        │
├──────────────────────────────────────────────────────────────┤
│  Étage 2 — Catégorisation (CPU, intégrée)                    │
│  catégorisation intelligente, tiers similaires               │
│  → vecteurs de libellés en Rust pur ; modèle ONNX en option  │
├──────────────────────────────────────────────────────────────┤
│  Étage 1 — Algorithmes classiques (Rust pur, instantané)     │
│  récurrences, anomalies, prévision, suggestions de budget    │
└──────────────────────────────────────────────────────────────┘
                 ▲ tout passe par le cœur Rust + SQLite
```

---

## 3. Les modèles retenus

### Étage 2 : embeddings (CPU)

| Rôle | Modèle | Taille | Pourquoi |
|---|---|---|---|
| **Par défaut** | `multilingual-e5-small` | ~120 M de paramètres, ~120 Mo | La référence éprouvée, multilingue (français inclus), très rapide sur CPU |
| Alternative | `jina-embeddings-v5-text-small` | ~0,6 Md de paramètres | Annoncé meilleur modèle de moins de 1 Md (MTEB multilingue, février 2026), mais 5× plus lourd |

Exécution : crate Rust **`ort`** (ONNX Runtime), ou **`fastembed-rs`** qui l'enveloppe. Pas de GPU, pas de serveur : quelques millisecondes par libellé.

**Proposé le 13/12/2026, à trancher dans la fiche technique de la catégorisation** : par défaut, une représentation **lexicale** des libellés (n-grammes de caractères pondérés TF-IDF, en Rust pur, aucun fichier à télécharger) avec les plus proches voisins. Les libellés bancaires sont courts et pleins de codes (`CB LECLERC 12/11`), un terrain où cette méthode est solide. Le modèle d'embeddings (~120 Mo en int8, plus ~15 Mo pour ONNX Runtime) ne s'ajoute, en téléchargement facultatif, **que si le banc d'essai montre un gain net**, en particulier au démarrage, quand l'historique est vide : un modèle sémantique sait qu'une « pharmacie » va dans Santé sans l'avoir jamais vu.

### Étage 3 : modèle de langage (GPU)

| Rôle | Modèle | VRAM (4 bits) | Points forts | Points faibles |
|---|---|---|---|---|
| **Favori** | **Qwen3.5-9B** (Apache 2.0, mars 2026) | ~6 Go + contexte | Appels d'outils annoncés très bons (BFCL-V4 : 66,1), multimodal natif, rapide | Taux d'hallucination élevé sur les questions de culture générale. Sans gravité chez nous : les chiffres viennent toujours des outils, jamais de sa mémoire |
| **Challenger** | **Gemma 4 12B** (Google, Apache 2.0) | ~7-8 Go + contexte | Appels d'outils natifs, **vision** (lecture de PDF ou d'images), plus de 140 langues, très bon en français | Un peu plus lourd et plus lent que le 9B ; sur une tour, c'est sans importance |
| Mode léger | Qwen3.5-4B ou Gemma 4 E4B | ~3 Go | Laisse presque toute la VRAM libre (pour utiliser l'IA pendant un jeu, par exemple) | Moins fiable pour le chat complexe |

Vitesse attendue sur la RTX 5070 : **de l'ordre de 50 à 100 tokens/s** pour un modèle de 9-12 Md en 4 bits (ce sont des estimations publiées, à mesurer). Une réponse de chat arrive donc en 1 à 3 secondes.

### Lecture de relevés PDF (optionnel)

1. **PDF « texte »** (la majorité des relevés téléchargés depuis la banque) : on extrait le texte directement (crate `pdfium-render`), sans IA, puis le modèle de langage le structure en opérations.
2. **PDF scanné ou photo** : **Gemma 4 12B** lit l'image directement. Autre piste : **PaddleOCR-VL** (0,9 Md, pris en charge par llama.cpp) fait l'OCR, puis le modèle de langage structure le résultat.

---

## 4. Les fonctionnalités, une par une

### Étage 1 : sans modèle (Rust pur)

| Fonctionnalité | Comment | Exemple |
|---|---|---|
| **Détection des récurrences** | Regroupement par tiers et montant proche, puis analyse des intervalles (7, 14, 30, 365 jours…) | « Netflix, 13,49 € tous les 5 du mois : créer une opération planifiée ? » |
| **Alertes d'anomalies** | Écart à la médiane du tiers ou de la catégorie (score robuste), en plus des doublons | « EDF : 142 € ce mois-ci contre 89 € en moyenne (+60 %) » |
| **Abonnement qui augmente** | Comparaison des 3 dernières échéances d'une récurrence | « Spotify est passé de 10,99 € à 11,99 € » |
| **Prévision de fin de mois réaliste** | Opérations planifiées, plus la moyenne de tes dépenses variables par catégorie à ce stade du mois | « Fin novembre estimée à +340 € (fourchette : +180 € à +460 €) » |
| **Prévision du solde** (onglet Solde d'Analyse) | Les opérations déjà saisies et les échéances (déjà calculées en Rust, `balance_history`), plus les récurrences détectées, en pointillé après aujourd'hui. Avec un **historique minimum** (3 occurrences pour une récurrence) et un message clair s'il manque | Courbe prévue sur 3, 6 ou 12 mois, jours prévus sous le découvert |
| **Suggestions de budget** | Médiane des 12 derniers mois par catégorie, arrondie | « Courses : 287 €/mois en moyenne → budget proposé : 300 € » |

Décision du 08/12/2026 : la prévision du solde n'est **pas montrée avant l'IA légère** (sans échéances, elle n'était qu'une ligne plate). Plus tard, une fois les autres fonctions d'IA en place, on étudiera une vraie **prévision de séries temporelles** : prévoir les mouvements et non le solde, le récurrent prolongé tel quel, le variable lissé avec saisonnalité (Holt-Winters ou moyenne saisonnière robuste, médianes contre les achats exceptionnels), une fourchette, et au moins 6 mois d'historique. Sans modèle à télécharger.

### Étage 2 : catégorisation intelligente (embeddings)

**Principe** : chaque libellé est converti en vecteur. Pour une nouvelle opération, on cherche les opérations **les plus proches dans ton historique** (méthode des plus proches voisins) et on reprend leur catégorie et leur tiers.

- Pipeline à l'import : **règles** → **valeurs par défaut du tiers** → **embeddings** → (si rien n'est sûr) **modèle de langage**
- Chaque suggestion affiche un **niveau de confiance** :
  - ≥ 90 % : appliquée, avec une petite pastille « auto » (annulable)
  - 60–90 % : proposée, à valider d'un clic
  - < 60 % : laissée vide, ou envoyée au modèle de langage
- **Apprentissage continu** : chaque correction enrichit l'index immédiatement, sans réentraînement.
- **Règles proposées** : après 3 corrections identiques, l'app suggère « Créer la règle "SNCF" → Transport:Train ? »
- Bonus : la détection des **tiers en double** (« Amazon », « AMAZON EU SARL », « Amzn Mktp ») propose une fusion.

### Étage 3 : le modèle de langage local

Règle d'or : **le modèle ne touche jamais la base**. Il ne produit que du **JSON contraint par un schéma** (llama.cpp sait forcer la sortie à respecter un schéma JSON), que le Rust valide (`serde`) avant toute action. Toute modification passe par **ta confirmation** avec un aperçu.

| Fonctionnalité | Entrée → sortie | Exemple |
|---|---|---|
| **Nettoyage des libellés** | Libellé brut → `{ tiers, mémo }` | `PRLV SEPA FREE MOBILE XPAY 829331` → tiers « Free Mobile » |
| **Catégorisation au démarrage** | Quand l'historique est vide (premiers imports) : libellé + liste de tes catégories → `{ catégorie, confiance }` | `CB LECLERC 12/11` → Alimentation:Courses |
| **Import CSV universel** | Les 20 premières lignes du fichier → `{ séparateur, format_date, colonne_date, colonne_montant, … }`, que tu valides ; le réglage est mémorisé par banque | N'importe quel export bancaire, sans tableur |
| **Import PDF** | Texte ou image du relevé → liste d'opérations structurées → écran de validation habituel (doublons, etc.) | Relevé mensuel de la banque |
| **Chat avec outils typés** | Question → appels d'outils définis en Rust → réponse rédigée, avec graphique | « Combien en restos en 2025 comparé à 2024 ? » |
| **Simulation (« et si… »)** | Le modèle traduit la question en paramètres ; le **calcul est fait par le Rust**, le modèle explique le résultat | « Si j'achète un vélo à 1 500 € en mars, je passe à découvert ? » |
| **Bilan mensuel** | Agrégats du mois (calculés par le Rust) → court texte | « Mois correct : −12 % sur les restos, mais l'assurance auto annuelle est tombée » |
| **Actions en masse** | « Range toutes les opérations SNCF dans Transport:Train » → aperçu des 43 opérations concernées → confirmation | |

**Les outils exposés au modèle** (premier jet, tous en lecture sauf mention contraire) :

```
rechercher_operations(filtres, tri, limite)
total_par(axe: categorie|tiers|tag|compte|mois, periode, filtres)
comparer_periodes(axe, periode_a, periode_b)
solde(compte?, date)
prevision(compte?, jusqu_a, achats_hypothetiques[])
etat_budget(periode)
recurrences_detectees()
lister(categories|tiers|tags|comptes)
proposer_modification(operations[], changements)   ← n'écrit rien : renvoie un aperçu à valider
proposer_regle(condition, affectations)            ← idem
```

Avantage : le modèle **ne calcule jamais lui-même** un total ou un solde. Il choisit le bon outil, et c'est le code Rust testé qui fournit les chiffres. Le risque d'hallucination sur les montants disparaît.

---

## 5. Mise en œuvre technique

### Exécution du modèle de langage
- **`llama-server`** (llama.cpp, version CUDA) **embarqué comme « sidecar » Tauri** : l'app le lance et l'arrête elle-même. Il n'y a rien à installer à côté (contrairement à Ollama).
- Il écoute uniquement sur `127.0.0.1`, sur un port aléatoire, avec une clé générée à chaque lancement.
- Il est chargé au premier usage et **déchargé après un délai d'inactivité** (15 minutes par défaut, réglable, ou « toujours chargé »).
- S'il plante, l'app continue de tourner : il est isolé dans un processus séparé.
- Alternatives écartées :
  - **Ollama** : il faut l'installer à part, et on maîtrise moins le cycle de vie du modèle.
  - **Exécution dans le même processus** (crates `llama-cpp-2`, `tauri-plugin-llm`) : compilation CUDA plus pénible, et un plantage ferait tomber toute l'app.

### Deux niveaux : l'IA légère intégrée, l'IA complète téléchargée
Décidé le 13/12/2026 (avant, les deux niveaux étaient désactivés par défaut et téléchargés à la demande) :
- **IA légère** (v2.0) : étages 1 et 2, **dans l'app et active par défaut**, coupable par **un interrupteur** dans les réglages. Rien à télécharger : algorithmes en Rust pur et catégorisation lexicale, quelques centaines de Ko de code. Elle tourne sur n'importe quel PC qui fait tourner Windows 11. Elle reste **hors de l'installeur** si elle a besoin d'un fichier lourd (le modèle d'embeddings facultatif, voir section 3) : chaque mise à jour de Releveo télécharge l'installeur entier, qui doit rester de quelques Mo.
  - **Pas le mot « IA » dans l'interface** : ce sont des statistiques, pas un modèle. « IA » est réservé à l'IA complète. Dans l'interface, elle s'appelle **« Veille »** (décidé le 16/12/2026) : un onglet à part dans la barre du haut, avec une pastille pour les signalements pas encore vus, qui disparaît quand on coupe la fonction. « IA légère » n'est qu'un nom interne.
  - **Rien ne change dans les données sans que l'utilisateur le voie** : une catégorie devinée ne remplit qu'une case vide, à l'import, comme une règle ; elle porte une pastille « auto », s'annule d'un clic et n'écrase jamais un choix manuel. Récurrences, anomalies et budget restent des propositions : rien n'est créé sans un clic.
  - **Utilisateurs de la v1** : une carte affichée une seule fois après la mise à jour présente la nouveauté, avec l'interrupteur.
- **IA complète** (v3) : étage 3, **téléchargée à la demande** (≈ 6 à 8 Go), après la vérification du PC. Rien n'est téléchargé tant que l'utilisateur ne l'a pas demandé.
- **Vérification du PC avant tout téléchargement** : RAM totale et disponible, processeur (nombre de cœurs, AVX2), carte graphique (marque et mémoire vidéo, lues via DXGI), espace disque libre. Un petit test mesure aussi la vitesse réelle avant de proposer l'IA complète. Verdict par niveau : compatible, possible mais lent (avec le temps de réponse estimé), ou non compatible (avec la raison). Un niveau incompatible n'est pas proposé.
- **Écran d'avertissement** avant de commencer : ce que ça fait, taille exacte, temps estimé, « tout reste sur ton PC, internet ne sert qu'au téléchargement », licences des modèles.
- **Téléchargement** depuis Hugging Face (modèles ONNX et GGUF) et depuis les versions publiées de llama.cpp (moteur), avec progression, pause et reprise. **L'empreinte SHA-256 de chaque fichier est fixée dans l'app** : un fichier qui ne correspond pas est refusé, ce qui empêche d'installer autre chose que prévu.
- Le moteur est choisi selon la carte graphique : CUDA (NVIDIA), Vulkan (AMD, Intel) ou processeur seul.
- Tout est rangé dans `%APPDATA%\com.releveo.desktop\ia\`, avec un bouton **« Désinstaller l'IA »** qui libère la place.
- Une mise à jour de Releveo peut **proposer** un nouveau modèle, jamais l'imposer.

### Côté Rust
- Une crate `releveo-ai`, avec un trait `LlmClient` (client HTTP vers llama-server, API compatible OpenAI), un trait `Embedder` (ONNX) et un `ToolRegistry` (les outils ci-dessus, typés avec `serde` + `schemars`, qui génère le schéma JSON envoyé au modèle).
- Un index de vecteurs **en mémoire** : quelques dizaines de milliers d'opérations × 384 dimensions, c'est quelques dizaines de Mo, et une recherche exhaustive suffit (pas besoin de base vectorielle). Les vecteurs sont persistés dans SQLite (colonne BLOB).
- Les calculs ne bloquent jamais l'interface : ils tournent dans un fil à part, au fil des imports et des saisies (incrémental), et une fois au démarrage.

### Côté interface
- Un panneau de chat latéral (raccourci `Ctrl+K` ou `Ctrl+J`), avec la réponse en streaming, des graphiques intégrés à la réponse et des cartes « Appliquer / Annuler » pour les propositions.
- Pastilles de confiance dans le registre ; centre de « suggestions » (récurrences, anomalies, règles proposées).

---

## 6. Banc d'essai avant de figer le modèle

On choisit le modèle sur **tes données**, pas sur des classements marketing :

Le banc d'essai est une **commande Rust** lancée par toi sur une **sauvegarde** de ta base (Réglages → Sauvegardes → « Sauvegarder maintenant »), qu'il copie avant de l'ouvrir. Il n'affiche que des **statistiques et métriques agrégées**, jamais d'opérations, de noms ni de montants (un test le vérifie) : tu me transmets les chiffres, et je ne lis toujours pas tes données.

```powershell
cargo run --release -p releveo-ai --example banc -- "<sauvegarde>.db"
```

Pour l'instant, il dresse le portrait de l'historique (profondeur, part classée, tiers réguliers, libellés de la banque) ; chaque analyse y ajoutera ses métriques.

1. **Catégorisation** : 200 opérations de ton historique avec leur vraie catégorie. On mesure la précision des embeddings seuls, du modèle de langage seul, et de la combinaison.
2. **Nettoyage des libellés** : 100 libellés bruts avec le tiers attendu.
3. **Chat** : 30 questions types (totaux, comparaisons, simulations). On vérifie qu'il choisit le bon outil, avec des paramètres valides.
4. **Vitesse et VRAM** : temps de réponse, temps de chargement du modèle et mémoire utilisée.

On compare Qwen3.5-9B, Gemma 4 12B et un modèle léger. Le banc d'essai reste dans le dépôt : à chaque nouveau modèle publié, on relance et on change si c'est mieux.

---

## 7. Feuille de route

| Phase | IA livrée | Dépendances |
|---|---|---|
| **v0.1 (MVP)** | Aucune, mais un schéma de données prêt (libellé brut conservé, origine de la catégorie : manuelle, règle, IA) | — |
| **v1.0** | Aucune : l'app complète, sans IA | — |
| **v2.0** | **IA légère, intégrée et active par défaut** : étage 1 (récurrences, anomalies, prévision, budget suggéré) + étage 2 (catégorisation lexicale, fusion de tiers, règles proposées) | Aucune : Rust pur, rien à télécharger |
| **v3** | Phase de conception (section 9), puis **vérification du PC**, **installateur intégré** et **IA complète** : étage 3 (nettoyage des libellés, import CSV universel, chat avec outils, simulations, bilan mensuel). Le modèle d'embeddings facultatif passe par le même installateur, si le banc d'essai l'a retenu | llama-server + Qwen3.5-9B ou Gemma 4 12B (~6-8 Go), téléchargés à la demande |
| **v3.x** | Import de relevés PDF (texte, puis scannés) | Gemma 4 12B (vision) ou PaddleOCR-VL |

---

## 8. Méthode de travail pour l'IA

Décidée le 13/12/2026. Je code toute l'IA en Rust, comme le reste de l'app (pas de labo Python ni de travail en double). L'IA étant ton domaine, chaque brique d'IA suit trois temps :

1. **Une fiche technique avant tout code**, à discuter : le problème formalisé (entrées, sorties), les méthodes candidates et pourquoi, les variables, les métriques et le protocole d'évaluation (backtests, calibration des seuils), les cas d'échec connus, le coût en calcul et en mémoire. Je ne code qu'après ton accord.
2. **Pendant le code**, une question technique (un seuil, un choix de méthode) t'est soumise au lieu d'être tranchée seul.
3. **Après le code**, des **résultats chiffrés** : sur le portefeuille vitrine, où tout peut se montrer, et sur tes vraies données par le banc d'essai (section 6). Puis, comme d'habitude, tes tests dans l'app, ta validation et le merge.

Les briques sans choix d'IA (socle, vérification du PC, installateur) n'ont pas de fiche.

---

## 9. IA complète (v3) : à concevoir

Décidé le 13/12/2026 : l'IA complète est une **v3**, pas la suite de la v2. Avant toute fiche technique, une **phase de conception** à part entière : ce qu'on veut qu'elle fasse, comment elle interagit (panneau de chat, actions dans le registre…), **ses droits sur les comptes** (point de départ à discuter : lecture par des outils typés, toute modification proposée avec un aperçu et confirmée), l'infrastructure (vérification du PC, téléchargement, choix du modèle). Les sections 3 à 5 ci-dessus sont des pistes, pas des décisions.

Déjà acquis :
- **Exigence imposée : l'aide sur l'application.** Le chat doit répondre **en détail et sans erreur** à toute question sur l'utilisation de Releveo (où se trouve chaque élément, comment s'en servir). Il s'appuie sur une **documentation de l'app ultra détaillée**, écrite pour ça, et non sur la mémoire du modèle :
  - **« Sans erreur » est vérifié par le code**, pas promis par le modèle : chaque réponse cite les passages de la documentation sur lesquels elle s'appuie, et le code vérifie que chaque citation existe bien, telle quelle, dans les passages fournis au modèle. Une réponse dont une citation ne se retrouve pas est rejetée (nouvelle tentative, sinon « je ne trouve pas cette information dans l'aide »).
  - La documentation est **découpée par écran et par fonction**, une partie générée depuis le code (raccourcis, réglages, menus) pour qu'elle ne puisse pas mentir sur l'app.
  - Un **jeu de 100 à 200 questions** avec leurs réponses attendues, et un **taux de réussite minimum** à atteindre avant chaque version.
- **Contrainte matérielle : moins de 16 Go de RAM.** L'IA complète doit tourner sur un PC de 16 Go de RAM, la configuration courante des PC capables de faire tourner de l'IA ; viser plus limiterait énormément le public. La RAM prise par l'IA doit donc laisser la place à Windows et aux autres applications.
- **Piste à étudier : les modèles à mélange d'experts (MoE)**, qui n'activent qu'une petite partie de leurs paramètres à chaque token : moins de calcul par token, mais **tous les paramètres restent en mémoire**. Les gros MoE (un 30B-A3B pèse environ 17 Go en 4 bits) sortent donc du cadre des 16 Go ; seuls des MoE compacts, tenant pour l'essentiel en mémoire vidéo, restent candidats.

---

### Sources
- Modèles pour 12 Go de VRAM : [vdf.ai](https://vdf.ai/blog/best-local-llm-by-vram/), [runaihome](https://runaihome.com/blog/best-local-llm-12gb-vram-2026/), [modelfit — RTX 5070](https://modelfit.io/gpu/rtx-5070/)
- Qwen3.5 small : [Artificial Analysis](https://artificialanalysis.ai/articles/qwen3-5-small-models), [Hugging Face — Qwen3.5-2B](https://huggingface.co/Qwen/Qwen3.5-2B), [VentureBeat](https://venturebeat.com/technology/alibabas-small-open-source-qwen3-5-9b-beats-openais-gpt-oss-120b-and-can-run)
- Gemma 4 : [Google Blog](https://blog.google/innovation-and-ai/technology/developers-tools/gemma-4/), [notes de version Gemma](https://ai.google.dev/gemma/docs/releases)
- Embeddings : [Jina v5](https://jina.ai/fr/news/jina-embeddings-v5-text-distilling-4b-quality-into-sub-1b-multilingual-embeddings/), [Hugging Face — Bekko](https://huggingface.co/blog/hotchpotch/bekko-embedding), [MTEB-French](https://arxiv.org/html/2405.20468v2)
- OCR local : [PaddleOCR-VL](https://insiderllm.com/guides/paddleocr-vl-local-document-ocr/), [Hugging Face — OCR open models](https://huggingface.co/blog/ocr-open-models)
- Tauri + llama-server : [docs Tauri sidecar](https://v2.tauri.app/ko/develop/sidecar/), [Liquid AI](https://docs.liquid.ai/deployment/on-device/llama-cpp/desktop.md), [DEV — Tauri + llama.cpp](https://dev.to/santoshpremi/building-a-private-ai-desktop-app-with-rust-tauri-and-llamacpp-13ha)
