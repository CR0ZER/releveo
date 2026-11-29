-- Import de relevés bancaires (OFX, puis QIF et CSV).

-- Compte à la banque associé à un compte Releveo (reconnu au prochain import).
ALTER TABLE accounts ADD COLUMN bank_ref TEXT;

-- Date du solde indiqué par la banque (closing_balance), pour le comparer au
-- solde pointé à cette date.
ALTER TABLE statements ADD COLUMN closing_on TEXT;

-- Recherche des doublons par identifiant de la banque.
CREATE INDEX transactions_bank_ref ON transactions (account_id, bank_ref)
    WHERE bank_ref IS NOT NULL;
