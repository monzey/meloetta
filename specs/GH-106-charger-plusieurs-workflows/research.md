# Décisions de conception

- **Sélection** — Répéter `--workflow` garde un seul argument positionnel et
  distingue les options de service. Une liste YAML dédiée aurait créé un
  second format de configuration.
- **Concurrence** — Partager les autorisations de lancer un agent. Le plafond
  fourni en CLI est stable jusqu’au prochain lancement. Sans option, le minimum
  des limites de démarrage s’applique quand plusieurs workflows sont chargés.
  La somme aurait augmenté la concurrence à chaque ajout de workflow.
- **Identités** — Réemployer le chemin canonique du workflow, les fichiers de
  reprise par workflow et le couple du dépôt normalisé et de l’identifiant
  opaque. Un changement d’ordre des arguments garde les reprises. Le numéro
  d’issue ne permet pas de distinguer deux trackers.
- **Routage** — Comparer la dernière configuration valide de chaque workflow du
  tracker à un même état de l’issue. Cette comparaison tient compte de l’état
  actif et des labels requis avant l’évaluation propre au workflow des bloqueurs
  externes. Le choix du premier résultat aurait rendu le routage dépendant de
  l’ordre et de la latence des lectures.
- **Relecture** — Garder fixes en mode multi-workflows le tracker et les chemins
  de chaque copie ainsi que les noms des variables d’accès. Les changements
  de règles et de prompts restent rechargeables. Une migration implicite des
  racines déplacerait le point de recherche des reprises.
- **HTTP** — Garder les vues par workflow et fournir un point d’accès commun
  qui les relie. Les routes de détail et de relance distinguent ainsi les
  tickets homonymes via le chemin du workflow.
