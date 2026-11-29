//! Gestion des référentiels : catégories, tiers et tags (créer, renommer,
//! fusionner, masquer, supprimer).

use releveo_core::model::{CategoryKind, Id, Payment};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use specta::Type;

use crate::write::{NewCategory, NewPayee, Writer};
use crate::{DbError, Result};

fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(DbError::Invalid(message.into()))
}

fn clean_name(name: &str, what: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return invalid(format!("le nom {what} ne peut pas être vide"));
    }
    if name.contains(':') {
        return invalid("le caractère « : » est réservé (il sépare catégorie et sous-catégorie)");
    }
    Ok(name.to_owned())
}

// --- Lectures --------------------------------------------------------------------

/// Une catégorie dans l'écran de gestion.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CategoryAdmin {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    #[specta(type = Option<specta_typescript::Number>)]
    pub parent_id: Option<Id>,
    pub name: String,
    pub full_name: String,
    pub kind: String,
    pub hidden: bool,
    /// Opérations et lignes de ventilation qui l'utilisent directement.
    pub usage: u32,
    /// Utilisations ailleurs : tiers, règles, modèles, budget.
    pub other_usage: u32,
    pub children: u32,
}

/// Un tag dans l'écran de gestion.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TagAdmin {
    #[specta(type = specta_typescript::Number)]
    pub id: Id,
    pub name: String,
    pub usage: u32,
}

pub(crate) fn categories_admin(conn: &Connection) -> Result<Vec<CategoryAdmin>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.parent_id, c.name,
                CASE WHEN p.id IS NULL THEN c.name ELSE p.name || ':' || c.name END AS full_name,
                c.kind, c.hidden,
                (SELECT COUNT(*) FROM transactions t WHERE t.category_id = c.id)
                  + (SELECT COUNT(*) FROM splits s WHERE s.category_id = c.id),
                (SELECT COUNT(*) FROM payees x WHERE x.default_category_id = c.id)
                  + (SELECT COUNT(*) FROM assignment_rules r WHERE r.category_id = c.id)
                  + (SELECT COUNT(*) FROM templates m WHERE m.category_id = c.id)
                  + (SELECT COUNT(*) FROM template_splits ms WHERE ms.category_id = c.id)
                  + (SELECT COUNT(*) FROM budgets b WHERE b.category_id = c.id),
                (SELECT COUNT(*) FROM categories k WHERE k.parent_id = c.id)
         FROM categories c LEFT JOIN categories p ON p.id = c.parent_id
         ORDER BY full_name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(CategoryAdmin {
            id: r.get(0)?,
            parent_id: r.get(1)?,
            name: r.get(2)?,
            full_name: r.get(3)?,
            kind: r.get(4)?,
            hidden: r.get(5)?,
            usage: r.get(6)?,
            other_usage: r.get(7)?,
            children: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub(crate) fn tags_admin(conn: &Connection) -> Result<Vec<TagAdmin>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.name,
                (SELECT COUNT(*) FROM transaction_tags x WHERE x.tag_id = t.id)
         FROM tags t ORDER BY t.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(TagAdmin {
            id: r.get(0)?,
            name: r.get(1)?,
            usage: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Modification d'un tiers dans l'écran de gestion.
#[derive(Debug, Clone)]
pub struct PayeeEdit {
    pub name: String,
    pub hidden: bool,
    pub default_category_id: Option<Id>,
    pub default_payment: Option<Payment>,
}

// --- Écritures ---------------------------------------------------------------------

impl Writer<'_> {
    fn category(&self, id: Id) -> Result<(Option<Id>, String)> {
        self.tx
            .query_row(
                "SELECT parent_id, kind FROM categories WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| DbError::Invalid("catégorie introuvable".into()))
    }

    fn category_name_taken(&self, parent: Option<Id>, name: &str, except: Id) -> Result<bool> {
        Ok(self.tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM categories
             WHERE parent_id IS ?1 AND name = ?2 COLLATE NOCASE AND id <> ?3)",
            params![parent, name, except],
            |r| r.get(0),
        )?)
    }

    /// Crée une catégorie, ou une sous-catégorie (qui prend le sens de sa parente).
    pub fn create_category(
        &self,
        name: &str,
        parent_id: Option<Id>,
        kind: CategoryKind,
    ) -> Result<Id> {
        let name = clean_name(name, "d'une catégorie")?;
        let kind = match parent_id {
            Some(parent) => {
                let (grand_parent, parent_kind) = self.category(parent)?;
                if grand_parent.is_some() {
                    return invalid("une sous-catégorie ne peut pas avoir de sous-catégorie");
                }
                parent_kind.parse().unwrap_or(kind)
            }
            None => kind,
        };
        if self.category_name_taken(parent_id, &name, 0)? {
            return invalid(format!("la catégorie « {name} » existe déjà"));
        }
        self.insert_category(&NewCategory {
            parent_id,
            name,
            kind,
            hidden: false,
            budget_forced: false,
            external_id: None,
        })
    }

    /// Renomme une catégorie, la masque ou l'affiche, et change son sens
    /// (dépense ou revenu, appliqué aussi à ses sous-catégories).
    pub fn update_category(
        &self,
        id: Id,
        name: &str,
        hidden: bool,
        kind: CategoryKind,
    ) -> Result<()> {
        let name = clean_name(name, "d'une catégorie")?;
        let (parent, _) = self.category(id)?;
        if self.category_name_taken(parent, &name, id)? {
            return invalid(format!(
                "la catégorie « {name} » existe déjà : fusionne-les plutôt"
            ));
        }
        self.tx.execute(
            "UPDATE categories SET name = ?2, hidden = ?3 WHERE id = ?1",
            params![id, name, hidden],
        )?;
        if parent.is_none() {
            self.tx.execute(
                "UPDATE categories SET kind = ?2 WHERE id = ?1 OR parent_id = ?1",
                params![id, kind.as_str()],
            )?;
        }
        Ok(())
    }

    /// Fusionne une catégorie dans une autre : tout ce qui utilisait `from`
    /// (opérations, ventilations, tiers, règles, modèles, budget, sous-catégories)
    /// passe sur `into`, puis `from` est supprimée.
    pub fn merge_categories(&self, from: Id, into: Id) -> Result<()> {
        if from == into {
            return invalid("choisis une autre catégorie que celle à fusionner");
        }
        let (_, _) = self.category(from)?;
        let (into_parent, _) = self.category(into)?;
        let children: i64 = self.tx.query_row(
            "SELECT COUNT(*) FROM categories WHERE parent_id = ?1",
            [from],
            |r| r.get(0),
        )?;
        if into_parent == Some(from) {
            return invalid("impossible de fusionner une catégorie dans sa propre sous-catégorie");
        }
        if children > 0 && into_parent.is_some() {
            return invalid(
                "une catégorie qui a des sous-catégories ne se fusionne que dans une catégorie principale",
            );
        }
        for sql in [
            "UPDATE transactions SET category_id = ?2 WHERE category_id = ?1",
            "UPDATE splits SET category_id = ?2 WHERE category_id = ?1",
            "UPDATE payees SET default_category_id = ?2 WHERE default_category_id = ?1",
            "UPDATE assignment_rules SET category_id = ?2 WHERE category_id = ?1",
            "UPDATE templates SET category_id = ?2 WHERE category_id = ?1",
            "UPDATE template_splits SET category_id = ?2 WHERE category_id = ?1",
            // Le budget de la catégorie cible est gardé s'il existe déjà pour ce mois.
            "INSERT OR IGNORE INTO budgets (category_id, year, month, amount)
                 SELECT ?2, year, month, amount FROM budgets WHERE category_id = ?1",
            "UPDATE categories SET parent_id = ?2 WHERE parent_id = ?1",
        ] {
            self.tx.execute(sql, params![from, into])?;
        }
        self.tx
            .execute("DELETE FROM budgets WHERE category_id = ?1", [from])?;
        self.tx
            .execute("DELETE FROM categories WHERE id = ?1", [from])?;
        Ok(())
    }

    /// Supprime une catégorie inutilisée et sans sous-catégorie.
    pub fn delete_category(&self, id: Id) -> Result<()> {
        let (usage, children): (i64, i64) = self.tx.query_row(
            "SELECT (SELECT COUNT(*) FROM transactions WHERE category_id = ?1)
                  + (SELECT COUNT(*) FROM splits WHERE category_id = ?1)
                  + (SELECT COUNT(*) FROM payees WHERE default_category_id = ?1)
                  + (SELECT COUNT(*) FROM assignment_rules WHERE category_id = ?1)
                  + (SELECT COUNT(*) FROM templates WHERE category_id = ?1)
                  + (SELECT COUNT(*) FROM template_splits WHERE category_id = ?1),
                    (SELECT COUNT(*) FROM categories WHERE parent_id = ?1)",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if children > 0 {
            return invalid("supprime ou fusionne d'abord ses sous-catégories");
        }
        if usage > 0 {
            return invalid("cette catégorie est utilisée : fusionne-la dans une autre plutôt");
        }
        self.tx
            .execute("DELETE FROM budgets WHERE category_id = ?1", [id])?;
        self.tx
            .execute("DELETE FROM categories WHERE id = ?1", [id])?;
        Ok(())
    }

    fn payee_name_taken(&self, name: &str, except: Id) -> Result<bool> {
        Ok(self.tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM payees WHERE name = ?1 COLLATE NOCASE AND id <> ?2)",
            params![name, except],
            |r| r.get(0),
        )?)
    }

    /// Crée un tiers.
    pub fn create_payee(&self, name: &str) -> Result<Id> {
        let name = clean_name(name, "d'un tiers")?;
        if self.payee_name_taken(&name, 0)? {
            return invalid(format!("le tiers « {name} » existe déjà"));
        }
        self.insert_payee(&NewPayee {
            name,
            ..Default::default()
        })
    }

    /// Renomme un tiers, le masque, change sa catégorie et son paiement par défaut.
    pub fn update_payee(&self, id: Id, e: &PayeeEdit) -> Result<()> {
        let name = clean_name(&e.name, "d'un tiers")?;
        if self.payee_name_taken(&name, id)? {
            return invalid(format!(
                "le tiers « {name} » existe déjà : fusionne-les plutôt"
            ));
        }
        let changed = self.tx.execute(
            "UPDATE payees SET name = ?2, hidden = ?3, default_category_id = ?4,
                 default_payment = ?5 WHERE id = ?1",
            params![
                id,
                name,
                e.hidden,
                e.default_category_id,
                e.default_payment.map(Payment::as_str)
            ],
        )?;
        if changed == 0 {
            return invalid("tiers introuvable");
        }
        Ok(())
    }

    /// Fusionne un tiers dans un autre (doublons « AMAZON EU » / « Amazon »).
    pub fn merge_payees(&self, from: Id, into: Id) -> Result<()> {
        if from == into {
            return invalid("choisis un autre tiers que celui à fusionner");
        }
        for sql in [
            "UPDATE transactions SET payee_id = ?2 WHERE payee_id = ?1",
            "UPDATE assignment_rules SET payee_id = ?2 WHERE payee_id = ?1",
            "UPDATE templates SET payee_id = ?2 WHERE payee_id = ?1",
        ] {
            self.tx.execute(sql, params![from, into])?;
        }
        self.tx
            .execute("DELETE FROM payees WHERE id = ?1", [from])?;
        Ok(())
    }

    /// Supprime des tiers inutilisés ; renvoie le nombre supprimé. Les tiers
    /// utilisés sont ignorés.
    pub fn delete_unused_payees(&self, ids: &[Id]) -> Result<usize> {
        let mut deleted = 0;
        for id in ids {
            deleted += self.tx.execute(
                "DELETE FROM payees WHERE id = ?1
                   AND NOT EXISTS (SELECT 1 FROM transactions WHERE payee_id = ?1)
                   AND NOT EXISTS (SELECT 1 FROM assignment_rules WHERE payee_id = ?1)
                   AND NOT EXISTS (SELECT 1 FROM templates WHERE payee_id = ?1)",
                [id],
            )?;
        }
        Ok(deleted)
    }

    fn tag_name(&self, name: &str, except: Id) -> Result<String> {
        let name = name.trim();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return invalid("un tag est un seul mot, sans espace (utilise un tiret : mon-tag)");
        }
        let taken: bool = self.tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM tags WHERE name = ?1 COLLATE NOCASE AND id <> ?2)",
            params![name, except],
            |r| r.get(0),
        )?;
        if taken {
            return invalid(format!("le tag « {name} » existe déjà"));
        }
        Ok(name.to_owned())
    }

    pub fn create_tag(&self, name: &str) -> Result<Id> {
        let name = self.tag_name(name, 0)?;
        self.insert_tag(&name, None)
    }

    pub fn rename_tag(&self, id: Id, name: &str) -> Result<()> {
        let name = self.tag_name(name, id)?;
        self.tx
            .execute("UPDATE tags SET name = ?2 WHERE id = ?1", params![id, name])?;
        Ok(())
    }

    /// Fusionne un tag dans un autre.
    pub fn merge_tags(&self, from: Id, into: Id) -> Result<()> {
        if from == into {
            return invalid("choisis un autre tag que celui à fusionner");
        }
        for sql in [
            "INSERT OR IGNORE INTO transaction_tags (transaction_id, tag_id)
                 SELECT transaction_id, ?2 FROM transaction_tags WHERE tag_id = ?1",
            "INSERT OR IGNORE INTO template_tags (template_id, tag_id)
                 SELECT template_id, ?2 FROM template_tags WHERE tag_id = ?1",
            "INSERT OR IGNORE INTO assignment_rule_tags (rule_id, tag_id)
                 SELECT rule_id, ?2 FROM assignment_rule_tags WHERE tag_id = ?1",
        ] {
            self.tx.execute(sql, params![from, into])?;
        }
        self.tx.execute("DELETE FROM tags WHERE id = ?1", [from])?;
        Ok(())
    }

    /// Supprime un tag (il est retiré des opérations qui le portaient).
    pub fn delete_tag(&self, id: Id) -> Result<()> {
        self.tx.execute("DELETE FROM tags WHERE id = ?1", [id])?;
        Ok(())
    }
}
