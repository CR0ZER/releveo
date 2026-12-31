//! Catégories de départ, pour qui commence sans import : les postes courants
//! d'un ménage, à renommer, masquer ou supprimer à volonté.

use releveo_db::{CategoryOption, Result, Writer};

use crate::lists::{ListImport, import_categories};

/// Au format de l'export CSV des catégories (Réglages → Préférences) : une
/// liste exportée peut la remplacer telle quelle.
const DEFAULT_CATEGORIES: &str = "\
Catégorie;Sous-catégorie;Sens
Alimentation;;Dépense
Alimentation;Boulangerie;Dépense
Alimentation;Courses;Dépense
Alimentation;Marché;Dépense
Alimentation;Restaurants;Dépense
Animaux;;Dépense
Animaux;Nourriture;Dépense
Animaux;Vétérinaire;Dépense
Assurances;;Dépense
Assurances;Auto;Dépense
Assurances;Habitation;Dépense
Assurances;Vie;Dépense
Banque;;Dépense
Banque;Frais bancaires;Dépense
Banque;Intérêts d'emprunt;Dépense
Cadeaux et dons;;Dépense
Cadeaux et dons;Cadeaux offerts;Dépense
Cadeaux et dons;Dons;Dépense
Divers;;Dépense
Divers;Retraits d'espèces;Dépense
Enfants;;Dépense
Enfants;Activités;Dépense
Enfants;Argent de poche;Dépense
Enfants;Cantine;Dépense
Enfants;Garde;Dépense
Enfants;Scolarité;Dépense
Impôts et taxes;;Dépense
Impôts et taxes;Impôt sur le revenu;Dépense
Impôts et taxes;Taxe d'habitation;Dépense
Impôts et taxes;Taxe foncière;Dépense
Logement;;Dépense
Logement;Ameublement;Dépense
Logement;Charges;Dépense
Logement;Eau;Dépense
Logement;Électricité et gaz;Dépense
Logement;Emprunt immobilier;Dépense
Logement;Entretien et travaux;Dépense
Logement;Jardin;Dépense
Logement;Loyer;Dépense
Loisirs;;Dépense
Loisirs;Abonnements;Dépense
Loisirs;Livres et presse;Dépense
Loisirs;Sorties;Dépense
Loisirs;Sport;Dépense
Loisirs;Vacances;Dépense
Santé;;Dépense
Santé;Dentiste;Dépense
Santé;Médecin;Dépense
Santé;Mutuelle;Dépense
Santé;Optique;Dépense
Santé;Pharmacie;Dépense
Shopping;;Dépense
Shopping;Beauté et coiffeur;Dépense
Shopping;High-tech;Dépense
Shopping;Vêtements;Dépense
Télécom;;Dépense
Télécom;Internet;Dépense
Télécom;Téléphone;Dépense
Transports;;Dépense
Transports;Carburant;Dépense
Transports;Entretien du véhicule;Dépense
Transports;Péages et parking;Dépense
Transports;Train et avion;Dépense
Transports;Transports en commun;Dépense
Revenus;;Revenu
Revenus;Aides et allocations;Revenu
Revenus;Cadeaux reçus;Revenu
Revenus;Intérêts et placements;Revenu
Revenus;Primes;Revenu
Revenus;Remboursements;Revenu
Revenus;Retraite;Revenu
Revenus;Salaire;Revenu
Revenus;Ventes;Revenu
";

/// Ajoute les catégories de départ qui manquent.
pub fn add_default_categories(w: &Writer<'_>, existing: &[CategoryOption]) -> Result<ListImport> {
    import_categories(w, DEFAULT_CATEGORIES, existing)
}
