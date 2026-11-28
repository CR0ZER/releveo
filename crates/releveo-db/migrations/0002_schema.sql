-- Migration 0002 : schéma complet du portefeuille (étape 2).
--
-- Conventions :
--   * montants en centimes (INTEGER), jamais en nombres à virgule ;
--   * dates au format ISO 'AAAA-MM-JJ' (TEXT), mois au format 'AAAA-MM' ;
--   * énumérations stockées en texte lisible, vérifiées par CHECK ;
--   * external_id : identifiant d'origine (clé HomeBank…), pour la traçabilité.

CREATE TABLE currencies (
    id              INTEGER PRIMARY KEY,
    iso_code        TEXT    NOT NULL,
    name            TEXT    NOT NULL,
    symbol          TEXT    NOT NULL,
    symbol_prefix   INTEGER NOT NULL DEFAULT 0 CHECK (symbol_prefix IN (0, 1)),
    decimal_char    TEXT    NOT NULL DEFAULT ',',
    group_char      TEXT    NOT NULL DEFAULT ' ',
    frac_digits     INTEGER NOT NULL DEFAULT 2,
    -- Taux par rapport à la devise de base (1 pour la devise de base).
    rate            REAL    NOT NULL DEFAULT 1,
    rate_updated_on TEXT,
    is_base         INTEGER NOT NULL DEFAULT 0 CHECK (is_base IN (0, 1)),
    external_id     TEXT
) STRICT;

CREATE UNIQUE INDEX currencies_one_base ON currencies (is_base) WHERE is_base = 1;

CREATE TABLE accounts (
    id                 INTEGER PRIMARY KEY,
    name               TEXT    NOT NULL,
    kind               TEXT    NOT NULL CHECK (kind IN
                           ('bank', 'cash', 'asset', 'credit_card', 'liability', 'checking', 'savings')),
    group_name         TEXT,
    institution        TEXT,
    number             TEXT,
    currency_id        INTEGER NOT NULL REFERENCES currencies (id),
    initial_balance    INTEGER NOT NULL DEFAULT 0,
    overdraft_limit    INTEGER,
    max_balance        INTEGER,
    closed             INTEGER NOT NULL DEFAULT 0 CHECK (closed IN (0, 1)),
    exclude_summary    INTEGER NOT NULL DEFAULT 0 CHECK (exclude_summary IN (0, 1)),
    exclude_budget     INTEGER NOT NULL DEFAULT 0 CHECK (exclude_budget IN (0, 1)),
    exclude_reports    INTEGER NOT NULL DEFAULT 0 CHECK (exclude_reports IN (0, 1)),
    last_reconciled_on TEXT,
    website            TEXT,
    notes              TEXT,
    position           INTEGER NOT NULL DEFAULT 0,
    external_id        TEXT
) STRICT;

CREATE TABLE categories (
    id            INTEGER PRIMARY KEY,
    parent_id     INTEGER REFERENCES categories (id) ON DELETE CASCADE,
    name          TEXT    NOT NULL,
    kind          TEXT    NOT NULL DEFAULT 'expense' CHECK (kind IN ('expense', 'income')),
    hidden        INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
    -- Toujours afficher dans le budget, même sans montant prévu.
    budget_forced INTEGER NOT NULL DEFAULT 0 CHECK (budget_forced IN (0, 1)),
    external_id   TEXT
) STRICT;

CREATE INDEX categories_parent ON categories (parent_id);

CREATE TABLE payees (
    id                  INTEGER PRIMARY KEY,
    name                TEXT    NOT NULL,
    default_category_id INTEGER REFERENCES categories (id) ON DELETE SET NULL,
    default_payment     TEXT,
    hidden              INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
    notes               TEXT,
    external_id         TEXT
) STRICT;

CREATE TABLE tags (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE,
    external_id TEXT
) STRICT;

CREATE TABLE transactions (
    id                  INTEGER PRIMARY KEY,
    account_id          INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    date                TEXT    NOT NULL,
    amount              INTEGER NOT NULL,
    status              TEXT    NOT NULL DEFAULT 'none' CHECK (status IN
                            ('none', 'cleared', 'reconciled', 'remind', 'void')),
    -- « En attente » : à approuver ou rejeter, hors des soldes en attendant.
    pending             INTEGER NOT NULL DEFAULT 0 CHECK (pending IN (0, 1)),
    payment             TEXT    NOT NULL DEFAULT 'none' CHECK (payment IN
                            ('none', 'credit_card', 'check', 'cash', 'bank_transfer', 'internal_transfer',
                             'debit_card', 'standing_order', 'electronic_payment', 'deposit', 'fee',
                             'direct_debit', 'mobile_phone')),
    number              TEXT,
    payee_id            INTEGER REFERENCES payees (id) ON DELETE SET NULL,
    category_id         INTEGER REFERENCES categories (id) ON DELETE SET NULL,
    memo                TEXT,
    -- Libellé brut de la banque, conservé tel quel (nettoyage et IA plus tard).
    raw_label           TEXT,
    -- D'où vient la catégorie, et avec quelle confiance (pour l'IA).
    category_source     TEXT CHECK (category_source IN ('manual', 'rule', 'import', 'ai')),
    category_confidence REAL CHECK (category_confidence BETWEEN 0 AND 1),
    flag                TEXT CHECK (flag IN ('red', 'orange', 'yellow', 'green', 'blue', 'purple')),
    -- L'autre moitié d'un virement interne.
    transfer_id         INTEGER REFERENCES transactions (id) ON DELETE SET NULL,
    -- Identifiant fourni par la banque (FITID d'un fichier OFX), pour les doublons.
    bank_ref            TEXT,
    external_id         TEXT,
    created_at          TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

CREATE INDEX transactions_account_date ON transactions (account_id, date);
CREATE INDEX transactions_date ON transactions (date);
CREATE INDEX transactions_category ON transactions (category_id);
CREATE INDEX transactions_payee ON transactions (payee_id);
CREATE INDEX transactions_transfer ON transactions (transfer_id);

CREATE TABLE splits (
    id             INTEGER PRIMARY KEY,
    transaction_id INTEGER NOT NULL REFERENCES transactions (id) ON DELETE CASCADE,
    position       INTEGER NOT NULL,
    category_id    INTEGER REFERENCES categories (id) ON DELETE SET NULL,
    amount         INTEGER NOT NULL,
    memo           TEXT,
    UNIQUE (transaction_id, position)
) STRICT;

CREATE INDEX splits_category ON splits (category_id);

CREATE TABLE transaction_tags (
    transaction_id INTEGER NOT NULL REFERENCES transactions (id) ON DELETE CASCADE,
    tag_id         INTEGER NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (transaction_id, tag_id)
) STRICT, WITHOUT ROWID;

-- Relevé mensuel d'un compte : alimente la frise (rapproché / en cours / en attente).
CREATE TABLE statements (
    id              INTEGER PRIMARY KEY,
    account_id      INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    month           TEXT    NOT NULL CHECK (month GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]'),
    source          TEXT    NOT NULL CHECK (source IN ('homebank', 'ofx', 'qif', 'csv', 'manual')),
    imported_at     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    reconciled_at   TEXT,
    -- Solde de fin indiqué par la banque sur le relevé, s'il est connu.
    closing_balance INTEGER,
    UNIQUE (account_id, month)
) STRICT;

-- Modèles d'opération ; ceux qui ont scheduled = 1 sont des échéances.
CREATE TABLE templates (
    id                  INTEGER PRIMARY KEY,
    account_id          INTEGER REFERENCES accounts (id) ON DELETE CASCADE,
    transfer_account_id INTEGER REFERENCES accounts (id) ON DELETE SET NULL,
    amount              INTEGER NOT NULL DEFAULT 0,
    status              TEXT    NOT NULL DEFAULT 'none' CHECK (status IN
                            ('none', 'cleared', 'reconciled', 'remind', 'void')),
    payment             TEXT    NOT NULL DEFAULT 'none',
    payee_id            INTEGER REFERENCES payees (id) ON DELETE SET NULL,
    category_id         INTEGER REFERENCES categories (id) ON DELETE SET NULL,
    memo                TEXT,
    flag                TEXT CHECK (flag IN ('red', 'orange', 'yellow', 'green', 'blue', 'purple')),
    scheduled           INTEGER NOT NULL DEFAULT 0 CHECK (scheduled IN (0, 1)),
    next_date           TEXT,
    every               INTEGER NOT NULL DEFAULT 1 CHECK (every >= 1),
    unit                TEXT    NOT NULL DEFAULT 'month' CHECK (unit IN ('day', 'week', 'month', 'year')),
    -- « Le dernier vendredi » : ordinal 1..4 ou -1 (dernier) + jour de la semaine 1..7 (lundi = 1).
    ordinal             INTEGER CHECK (ordinal IN (-1, 1, 2, 3, 4)),
    weekday             INTEGER CHECK (weekday BETWEEN 1 AND 7),
    weekend             TEXT    NOT NULL DEFAULT 'possible' CHECK (weekend IN ('possible', 'before', 'after')),
    -- Nombre d'insertions restantes ; NULL = sans limite.
    remaining           INTEGER CHECK (remaining >= 0),
    external_id         TEXT
) STRICT;

CREATE TABLE template_splits (
    id          INTEGER PRIMARY KEY,
    template_id INTEGER NOT NULL REFERENCES templates (id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    category_id INTEGER REFERENCES categories (id) ON DELETE SET NULL,
    amount      INTEGER NOT NULL,
    memo        TEXT,
    UNIQUE (template_id, position)
) STRICT;

CREATE TABLE template_tags (
    template_id INTEGER NOT NULL REFERENCES templates (id) ON DELETE CASCADE,
    tag_id      INTEGER NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (template_id, tag_id)
) STRICT, WITHOUT ROWID;

-- Règles d'affectation automatique, évaluées dans l'ordre de `position`.
CREATE TABLE assignment_rules (
    id             INTEGER PRIMARY KEY,
    position       INTEGER NOT NULL,
    pattern        TEXT    NOT NULL,
    field          TEXT    NOT NULL DEFAULT 'memo' CHECK (field IN ('memo', 'payee')),
    is_regex       INTEGER NOT NULL DEFAULT 0 CHECK (is_regex IN (0, 1)),
    case_sensitive INTEGER NOT NULL DEFAULT 0 CHECK (case_sensitive IN (0, 1)),
    -- Condition supplémentaire optionnelle : montant exact.
    amount         INTEGER,
    payee_id       INTEGER REFERENCES payees (id) ON DELETE SET NULL,
    payee_mode     TEXT    NOT NULL DEFAULT 'off' CHECK (payee_mode IN ('off', 'if_empty', 'overwrite')),
    category_id    INTEGER REFERENCES categories (id) ON DELETE SET NULL,
    category_mode  TEXT    NOT NULL DEFAULT 'off' CHECK (category_mode IN ('off', 'if_empty', 'overwrite')),
    payment        TEXT,
    payment_mode   TEXT    NOT NULL DEFAULT 'off' CHECK (payment_mode IN ('off', 'if_empty', 'overwrite')),
    notes          TEXT,
    external_id    TEXT
) STRICT;

CREATE TABLE assignment_rule_tags (
    rule_id INTEGER NOT NULL REFERENCES assignment_rules (id) ON DELETE CASCADE,
    tag_id  INTEGER NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (rule_id, tag_id)
) STRICT, WITHOUT ROWID;

-- Budget par catégorie, par année et par mois (montant signé : négatif = dépense).
CREATE TABLE budgets (
    category_id INTEGER NOT NULL REFERENCES categories (id) ON DELETE CASCADE,
    year        INTEGER NOT NULL,
    month       INTEGER NOT NULL CHECK (month BETWEEN 1 AND 12),
    amount      INTEGER NOT NULL,
    PRIMARY KEY (category_id, year, month)
) STRICT, WITHOUT ROWID;
