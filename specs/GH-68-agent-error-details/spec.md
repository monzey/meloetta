# Spécification GH-68 — Détail des erreurs d’agent

## Scénarios

- **US1 (P1)** L’opérateur voit la cause immédiate dans le journal de fin de tentative. Par exemple, un refus d’Antigravity indique la commande refusée si l’agent la fournit.
- **US2 (P1)** Le panneau Détails affiche la cause près du dernier résultat, y compris si une relance est prévue. Un résultat ultérieur sans diagnostic efface le champ.
- **US3 (P2)** Si le signalement de blocage est activé, le commentaire GitHub reprend l’extrait pour un échec définitif. Un résumé de tour peut servir de repli quand aucun diagnostic immédiat n’est disponible.

## Exigences

- **FR-001** Extraire le diagnostic explicite d’Antigravity (outil, résultat ou stderr structuré ou textuel), Codex (fin de tour ou rejet RPC), Grok (diagnostic, outil bloqué ou résultat d’erreur) et Claude (extraction existante). Préserver les décisions de relance et de blocage.
- **FR-002** Expurger les valeurs configurées pour la tentative, notamment les jetons tracker et publication et les secrets de notification si l’intégration existe. Couvrir les valeurs de format arbitraire, y compris seules ou près de la coupure. Filtrer les caractères de contrôle et limiter l’extrait à 500 caractères après expurgation.
- **FR-003** Inclure l’extrait dans le journal de fin de tentative avec les identifiants du ticket et de la session lorsque celle-ci a démarré.
- **FR-004** Renvoyer le même extrait dans le détail du ticket et l’afficher près du résultat ou de la relance. En l’absence de diagnostic pertinent, renvoyer un champ nul et omettre l’affichage.
- **FR-005** Donner la priorité au diagnostic dans le commentaire de blocage et conserver le repli existant quand il manque, en protégeant les secrets dans les deux cas.

## Cas limites et hypothèses

- Les échecs sans message conservent leur code générique. Une sortie ordinaire et une erreur d’outil récupérée ne constituent pas à elles seules un diagnostic de fin.
- Une tentative peut échouer avant d’obtenir un identifiant de session. Le tableau de bord suit le dernier résultat connu en mémoire.
- Le seuil de relance peut rendre définitif un échec transitoire. Son diagnostic reste pertinent.

## Critères de réussite

- **SC-001** Un refus explicite figure sous la même forme dans le journal, le détail et le commentaire activé. Chaque agent est couvert par des tests automatisés.
- **SC-002** Aucune des trois surfaces ne contient la valeur ni un fragment dû à la coupure pour un secret factice testé seul et près de la limite. L’extrait contient au plus 500 caractères.

## Conformité à Symphony

Sections 13.1 (contexte et motifs concis), 13.7.2 (détail par ticket) et 15.3 (protection des secrets).
