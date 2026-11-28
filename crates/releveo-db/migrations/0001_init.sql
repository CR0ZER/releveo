-- Migration 0001 : métadonnées du portefeuille.
-- Le schéma métier complet (comptes, opérations, catégories…) arrive à l'étape 2.

CREATE TABLE meta (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
) STRICT;

INSERT INTO meta (key, value) VALUES ('created_at', strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
