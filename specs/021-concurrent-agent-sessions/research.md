# Décisions — GH-9

- **Registre des tentatives.** Indexer les exécutions par la clé déjà utilisée par les événements.
  L’orchestrateur reste l’unique autorité et contrôle aussi l’identité du ticket avant le
  lancement. Un second index ajouterait un état à synchroniser. Pour les plafonds configurés,
  parcourir les tentatives suffit.
- **État et capacité.** Réconcilier chaque tentative lors d’un cycle. Une tentative occupe
  un créneau jusqu’à son événement de fin, après le cycle de vie de sa copie. Son dernier état
  connu détermine son décompte par état. Une baisse de plafond ou un changement d’état bloque
  les admissions concernées, sans éviction.
- **Relances.** Réutiliser la vérification d’éligibilité, la réservation du ticket et le délai
  croissant plafonné quand une échéance trouve les créneaux occupés. Les suivis de CI continuent
  à échéance sans réserver de créneau.
- **Configuration.** Appliquer la valeur par défaut de Symphony (10). Conserver la validation
  positive de Meloetta. Entre plusieurs entrées valides équivalentes après normalisation,
  appliquer la plus restrictive afin d’éviter qu’un ordre de lecture augmente le plafond.
- **Observabilité.** Utiliser les listes et détails déjà exposés par le tableau de bord.
  Additionner les durées des tentatives en cours et terminées, y compris si elles se chevauchent.
