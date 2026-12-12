# Spécification GH-73 — Claude Code CLI

**Ticket** GH-73 · **Date** 2026-12-12

## Scénarios et validation

### US1 — Exécuter un ticket avec Claude (P1)

L’opérateur sélectionne Claude et voit la session, ses activités et ses métriques. Un agent simulé suffit à vérifier ce parcours avec la publication désactivée.

1. Un exécutable valide reçoit le prompt dans la copie du ticket. Le suivi identifie Claude et affiche les commandes, les fichiers, les outils, les messages, la réflexion et le résumé final.
2. Le tableau de bord attribue les compteurs d’entrée, de sortie et de total, ainsi que la durée à Claude.
3. Une tentative réussie laisse une remise locale persistante lorsque la publication est désactivée.

### US2 — Enchaîner les agents et diagnostiquer les échecs (P1)

L’opérateur peut placer Claude à tout rang de préférence. Deux agents simulés et des erreurs contrôlées suffisent à vérifier ce parcours.

1. Quand Claude indique un quota épuisé, un agent disponible reprend la copie et Claude est suspendu jusqu’à l’échéance indiquée, si elle existe. Claude peut aussi reprendre après le quota d’un autre agent.
2. Une authentification absente ou un refus de permission produit un motif lisible et un détail expurgé lorsque disponible.
3. Un agent inactif, une tentative trop longue ou une annulation arrête le processus et produit le résultat correspondant.
4. Si un rechargement introduit une configuration Claude invalide, le service signale l’erreur, conserve la dernière configuration valide et suspend les nouveaux départs jusqu’à un rechargement valide.

### US3 — Publier sans transmettre les identifiants GitHub (P1)

L’agent utilise les outils de publication de Meloetta. Un agent simulé et des réponses GitHub contrôlées suffisent à vérifier ce parcours.

1. Avec la publication configurée, Claude peut publier, lire les retours de revue et remettre la PR après réussite de la CI requise.
2. Le processus Claude et ses outils sont lancés sans les variables d’identification GitHub du service.
3. Le signalement GitHub d’un blocage Claude indique le nom de l’agent, un motif lisible et un extrait expurgé si disponible.

### Cas limites

- Une échéance de quota absente suit la politique de repli existante. Un simple avertissement de quota ne suspend pas l’agent.
- Une sortie interrompue sans résultat valide ne déclenche pas de remise locale. Une remise GitHub déjà terminée conserve son résultat.
- Une tentative annulée ou en échec avant le résultat peut manquer de métriques déclarées par Claude. Le service mesure la durée de la tentative.

## Exigences

- **FR-001** Accepter Claude comme agent principal ou de secours. Valider sa configuration et son exécutable au démarrage et lors des rechargements dès qu’il est sélectionné.
- **FR-002** Autoriser le réglage de l’exécutable, du modèle, de la politique de permission et des délais. Appliquer par défaut une limite de 60 minutes et un seuil d’inactivité de 5 minutes. Un seuil d’inactivité nul ou négatif le désactive.
- **FR-003** Limiter l’environnement à la liste nécessaire à Claude et au système, avec exclusion des variables de publication, de notification et de la variable GitHub configurée pour le suivi.
- **FR-004** Transmettre l’identité de session, les cinq catégories d’activité, le résumé expurgé et l’usage sans double comptage. Attribuer la durée et les compteurs à Claude dans le tableau de bord.
- **FR-005** Distinguer quota, authentification, permission, délai, inactivité et annulation. Réutiliser la suspension et la bascule existantes et fournir des détails expurgés aux surfaces de suivi.
- **FR-006** Réutiliser les outils locaux de publication et de revue, la remise locale persistante et le signalement des blocages configurés.
- **FR-007** Décrire l’installation, l’authentification, les paramètres et les permissions dans la documentation d’exploitation.

## Critères mesurables

- **SC-001** Un parcours simulé publie puis remet une PR uniquement après le succès de la CI du commit publié. Sans publication, un redémarrage conserve la remise locale.
- **SC-002** L’environnement de l’agent contient zéro variable d’identification GitHub du service, y compris si la variable personnalisée figure normalement parmi les variables autorisées.
- **SC-003** Un scénario simulé fournit les trois compteurs attendus, une durée et les cinq catégories d’activité sous le nom Claude.
- **SC-004** Les parcours simulés couvrent la bascule depuis et vers Claude, le rejet d’un mauvais rechargement, les erreurs d’accès, le délai, l’inactivité et l’annulation.

## Hypothèses et conformité

- L’opérateur installe et authentifie Claude Code sur le compte de service et choisit les permissions nécessaires aux workflows.
- Les sections de Symphony applicables sont §6.2–6.3 pour la validation, §9.5 pour la copie, §10 pour les responsabilités du runner, §11.5 et §15.3 pour les secrets et la publication, §13.5–13.6 pour l’observabilité et §14 et §17 pour les erreurs, la reprise et la validation. Le protocole Claude est une extension indépendante du protocole Codex.
