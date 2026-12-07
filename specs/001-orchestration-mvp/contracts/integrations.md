# Contrats des intégrations

## Gestionnaire de tickets

Le cœur obtient une liste complète de candidats par état et relit les tickets en cours ou en attente
par identifiant. Le résultat de relecture distingue ticket trouvé, absence confirmée et erreur.
Tout lot paginé incomplet est une erreur. Les échecs d’authentification, les limites et les
indisponibilités sont visibles dans les journaux.

GitHub utilise les opérations REST de liste et de lecture des issues du dépôt, suit la pagination
sur la même origine et exclut les pull requests. L’adaptateur conserve l’ID fournisseur et le numéro,
rend l’identifiant lisible stable dans le dépôt et normalise le résultat selon Symphony §4.1.1.
La priorité est absente dans ce profil, donc les dates et identifiants départagent les tickets.
Un 404 ambigu à la relecture est une erreur, sans nettoyage. Pour une limite d’API, respecter
l’échéance indiquée par GitHub avant de relancer les lectures. L’accès requiert uniquement
la lecture des Issues du dépôt. [Documentation REST](https://docs.github.com/en/rest/issues/issues)

## Résultat d’une tentative

L’orchestrateur distingue quatre résultats. La fin normale programme une continuation.
Une défaillance temporaire confirmée, par exemple un délai de réponse dépassé, une interruption
inattendue du processus ou une indisponibilité temporaire de l’intégration, déclenche une relance
avec délai croissant. Une erreur de configuration, d’authentification, de chemin ou de droits,
un exécutable manquant, un protocole incompatible ou un échec non classé bloque le ticket jusqu’au
redémarrage. Un arrêt demandé pour retrait ou arrêt du service ne programme aucune relance.
Les erreurs de lecture du gestionnaire pendant le suivi relèvent du contrat de relecture et
ne constituent pas un résultat de tentative.

## Session d’agent

Le cœur demande une tentative avec un espace absolu validé et un prompt rendu. L’adaptateur
renvoie les événements de démarrage de session, résultat et arrêt confirmé. Chaque événement
porte la clé de tentative. Une demande d’arrêt est idempotente et le créneau reste réservé
jusqu’à la fermeture effective.

Codex utilise stdio et le cadrage JSONL du schéma de la version cible. Le client effectue
l’initialisation, démarre un thread et un tour, puis utilise l’événement de fin du tour pour
qualifier le résultat. Il journalise l’identifiant `thread_id-turn_id`. Il applique les délais
de lecture et de tour, draine les deux sorties et ferme le groupe de processus à l’arrêt
avec une échéance de terminaison de 5 s avant arrêt forcé et récollection du processus.
Les commandes d’agent utilisent un sandbox d’écriture limité à l’espace du ticket,
sans accès réseau. Une demande interactive est refusée. Le jeton GitHub du service
est absent de l’environnement du processus et du prompt.
[Documentation app-server](https://developers.openai.com/codex/app-server/)
