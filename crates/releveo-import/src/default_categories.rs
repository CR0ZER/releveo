//! Catégories de départ, pour qui commence sans import, à renommer, masquer ou
//! supprimer à volonté.
//!
//! Ce sont les catégories françaises proposées par HomeBank (Maxime Doyen,
//! <https://www.gethomebank.org>, fichier `hb-categories-fr.csv`), à quelques
//! coquilles près : un portefeuille repris de HomeBank et un portefeuille
//! commencé ici parlent des mêmes catégories.

use releveo_db::{CategoryOption, Result, Writer};

use crate::lists::{ListImport, import_categories};

/// Au format de l'export CSV des catégories (Réglages → Préférences) : une
/// liste exportée peut la remplacer telle quelle.
const DEFAULT_CATEGORIES: &str = "\
Catégorie;Sous-catégorie;Sens
Abonnements/factures;;Dépense
Abonnements/factures;Assurance habitation;Dépense
Abonnements/factures;Charges;Dépense
Abonnements/factures;Chauffage;Dépense
Abonnements/factures;Eau;Dépense
Abonnements/factures;Électricité;Dépense
Abonnements/factures;Internet;Dépense
Abonnements/factures;Loyer;Dépense
Abonnements/factures;Ménage;Dépense
Abonnements/factures;Portable;Dépense
Abonnements/factures;Remb. crédit conso;Dépense
Abonnements/factures;Remb. prêt immobilier;Dépense
Abonnements/factures;Salarié à domicile;Dépense
Abonnements/factures;Service d'entretien;Dépense
Abonnements/factures;Téléphone;Dépense
Abonnements/factures;TV/Câble;Dépense
Alimentation;;Dépense
Alimentation;Café/bar;Dépense
Alimentation;Épicerie;Dépense
Alimentation;Restaurant;Dépense
Animaux domestiques;;Dépense
Animaux domestiques;Alimentation;Dépense
Animaux domestiques;Fournitures diverses;Dépense
Animaux domestiques;Frais de garde;Dépense
Animaux domestiques;Vétérinaire;Dépense
Auto/moto;;Dépense
Auto/moto;Accessoires;Dépense
Auto/moto;Assurance Auto/moto;Dépense
Auto/moto;Carburant;Dépense
Auto/moto;Entretien/réparations;Dépense
Auto/moto;Parking/péage;Dépense
Auto/moto;Remb. de prêt;Dépense
Divers;;Dépense
Divers;Cadeaux;Dépense
Divers;Dons caritatifs;Dépense
Divers;Responsabilité civile;Dépense
Divers;Retrait d'espèces;Dépense
Enfants;;Dépense
Enfants;Activité sportive/culturelle;Dépense
Enfants;Assurance scolaire;Dépense
Enfants;Frais de cantine;Dépense
Enfants;Frais de garde;Dépense
Enfants;Frais de scolarité;Dépense
Enfants;Frais divers;Dépense
Enfants;Remb. prêt étudiant;Dépense
Épargne;;Dépense
Épargne;Assurance vie;Dépense
Épargne;Livrets/Divers;Dépense
Équipement du logement;;Dépense
Équipement du logement;Ameublement;Dépense
Équipement du logement;Bricolage / Outils;Dépense
Équipement du logement;Électroménager;Dépense
Équipement du logement;Jardinage;Dépense
Équipement du logement;Ordinateur et accessoires;Dépense
Équipement du logement;Remb. de crédit équipement;Dépense
Équipement du logement;Télévision et accessoires;Dépense
Équipement du logement;Travaux / Décoration;Dépense
Frais bancaires;;Dépense
Frais bancaires;Agios;Dépense
Frais bancaires;Carte de paiement/de crédit;Dépense
Frais bancaires;Frais divers;Dépense
Frais bancaires;Intérêts versés;Dépense
Frais bancaires;Services / Abonnement;Dépense
Frais professionnels;;Dépense
Frais professionnels;Non remboursés;Dépense
Frais professionnels;Remboursés;Dépense
Habillement;;Dépense
Habillement;Accessoires;Dépense
Habillement;Chaussures;Dépense
Habillement;Vêtements;Dépense
Impôts;;Dépense
Impôts;Autres impôts;Dépense
Impôts;Cotisations Sécurité sociale;Dépense
Impôts;Impôts locaux;Dépense
Impôts;Impôts sur le revenu;Dépense
Impôts;Impôts sur le revenu (année préc.);Dépense
Loisirs/culture/sport;;Dépense
Loisirs/culture/sport;Activité sportive;Dépense
Loisirs/culture/sport;Articles de sport;Dépense
Loisirs/culture/sport;Achat CD/DVD;Dépense
Loisirs/culture/sport;Cinéma/spectacle;Dépense
Loisirs/culture/sport;Jeux;Dépense
Loisirs/culture/sport;Journaux;Dépense
Loisirs/culture/sport;Livres;Dépense
Loisirs/culture/sport;Location DVD;Dépense
Loisirs/culture/sport;Manifestations sportives;Dépense
Loisirs/culture/sport;Musées/expositions;Dépense
Santé;;Dépense
Santé;Complémentaire santé;Dépense
Santé;Dentiste;Dépense
Santé;Hôpital;Dépense
Santé;Kinésithérapeute;Dépense
Santé;Médecin;Dépense
Santé;Oculiste;Dépense
Santé;Pharmacie;Dépense
Soin de la personne;;Dépense
Soin de la personne;Coiffeur/esthéticienne;Dépense
Soin de la personne;Thalasso/remise en forme;Dépense
Transport;;Dépense
Transport;Avion;Dépense
Transport;Métro/Bus/Train;Dépense
Transport;Taxis;Dépense
Vacances;;Dépense
Vacances;Alimentation/restaurant;Dépense
Vacances;Assurance voyage;Dépense
Vacances;Divers;Dépense
Vacances;Excursion/visite;Dépense
Vacances;Location de voiture;Dépense
Vacances;Logement;Dépense
Vacances;Séjours;Dépense
Vacances;Voyage;Dépense
Autres revenus;;Revenu
Autres revenus;Accident du travail;Revenu
Autres revenus;Allocations de chômage;Revenu
Autres revenus;Allocations familiales;Revenu
Autres revenus;Capital de prêt reçu;Revenu
Autres revenus;Crédit d'impôts;Revenu
Autres revenus;Dons et cadeaux;Revenu
Autres revenus;Héritage;Revenu
Autres revenus;Jeux;Revenu
Autres revenus;Option d'achat d'actions;Revenu
Placements;;Revenu
Placements;Dividendes;Revenu
Placements;Intérêts;Revenu
Placements;Plus-values;Revenu
Placements;Plus-values immobilières;Revenu
Placements;Revenus locatifs;Revenu
Retraite;;Revenu
Retraite;Pensions;Revenu
Retraite;Régime général;Revenu
Retraite;Retraite complémentaire;Revenu
Traitements et salaires;;Revenu
Traitements et salaires;Commissions;Revenu
Traitements et salaires;Contributions employeur;Revenu
Traitements et salaires;Heures supplémentaires;Revenu
Traitements et salaires;Primes diverses;Revenu
Traitements et salaires;Primes résultat;Revenu
Traitements et salaires;Salaire net;Revenu
";

/// Ajoute les catégories de départ qui manquent.
pub fn add_default_categories(w: &Writer<'_>, existing: &[CategoryOption]) -> Result<ListImport> {
    import_categories(w, DEFAULT_CATEGORIES, existing)
}
