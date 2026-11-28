//! Régénère `src/lib/bindings.ts`. La vérification (`npm run verify`) contrôle
//! ensuite que le fichier commité n'a pas changé : sinon, quelqu'un a modifié
//! une commande sans régénérer les types TypeScript.

#[test]
fn exporte_les_bindings_typescript() {
    releveo_lib::export_bindings(&releveo_lib::specta_builder());
}
