-- Une règle peut faire d'une opération un virement vers un autre compte : la
-- contrepartie est reliée si elle existe déjà, sinon créée.
ALTER TABLE assignment_rules ADD COLUMN transfer_account_id INTEGER
    REFERENCES accounts (id) ON DELETE SET NULL;
