# Spécification — Tableau de bord Pulse Terminal

**Ticket** : GH-125
**Créée le** : 2026-12-23
**Statut** : Prête pour la planification

**Entrée** : Refondre le tableau de bord local et le sélecteur multi-workflows selon la direction artistique Pulse Terminal (Carbone Pirouette), sans changer les contrats de suivi déjà utilisés par l’opérateur ni les règles d’accessibilité.

Couvre la surface facultative de Symphony [§13.4](../../SPEC.md#134-optional-human-readable-status-surface) et conserve [§13.3](../../SPEC.md#133-runtime-snapshot--monitoring-interface-optional-but-recommended) et [§13.5](../../SPEC.md#135-session-metrics-and-token-accounting). Aucune règle d’éligibilité, de concurrence ou de publication n’est modifiée.

## Scénarios et tests

### US1 — Choisir un workflow dans l’instance (P1)

Quand plusieurs workflows sont chargés, l’opérateur ouvre la racine du tableau de bord et compare leur charge avant d’entrer dans l’un d’eux.

**Test indépendant** : un catalogue en lecture seule décrit chaque workflow (rang, préfixe, dépôt, chemin du fichier de workflow, compteurs, créneaux, tokens, durée, activité, drain). La page d’accueil sert la même application que la vue d’un workflow et n’affiche plus une liste HTML brute.

1. **Étant donné** deux workflows, **quand** l’opérateur ouvre la racine, **alors** il voit le nombre de workflows, les créneaux de l’instance, l’état du flux temps réel, six indicateurs (workflows actifs, tentatives actives, relances, PR prêtes, échecs définitifs, tokens avec durée) et une carte par workflow.
2. **Étant donné** une carte, **quand** l’opérateur l’ouvre, **alors** il arrive sur la vue de ce workflow. La carte indique le rang, le dépôt, le chemin du workflow, la chaîne d’agents, les compteurs et la dernière activité.
3. **Étant donné** un secret ou une donnée brute d’intégration, **quand** le catalogue est lu, **alors** cette donnée n’apparaît pas.
4. **Étant donné** un seul workflow, **quand** l’opérateur ouvre la racine, **alors** il voit directement la vue opérations, et le catalogue multi-workflows n’est pas exposé.

### US2 — Piloter les opérations d’un workflow (P1)

L’opérateur surveille un workflow dans une console à deux colonnes : l’état à gauche, les tentatives et les résultats à droite.

**Test indépendant** : à partir d’un instantané existant, la vue affiche les créneaux, les quatre indicateurs, les tokens cumulés, les relances avec compte à rebours, la répartition par agent, les limites de débit assainies, les tentatives actives et les derniers résultats filtrables.

1. **Étant donné** une tentative active, **quand** la vue est affichée, **alors** la carte montre l’identifiant du ticket, son titre, la phase, l’agent, le tour, la durée live, les tokens, et l’activité courante préfixée (`$` pour une commande, `>` pour un outil).
2. **Étant donné** des résultats mêlant PR prêtes et échecs, **quand** l’opérateur filtre, **alors** la liste se restreint sans perdre le filtre lors d’une mise à jour temps réel.
3. **Étant donné** le flux temps réel, **quand** il est vivant, interrompu ou en cours de connexion, **alors** le libellé est respectivement « SSE LIVE », « Reconnexion… » ou « Connexion… ».
4. **Étant donné** la vue ouverte sous un préfixe de workflow, **quand** l’opérateur regarde la barre haute, **alors** un retour vers la liste des workflows est proposé. Ce retour est absent en mode mono-workflow.

### US3 — Lire le détail d’un ticket (P1)

L’opérateur ouvre un tiroir latéral pour un ticket et peut le relancer lorsqu’il est éligible.

**Test indépendant** : le tiroir conserve les liens, la relance, le compte rendu, l’aperçu Git et la timeline, présentés selon la grammaire Pulse Terminal.

1. **Étant donné** un ticket, **quand** le tiroir s’ouvre, **alors** il annonce le détail, l’état tracker, le titre, et se ferme avec Échap ou le bouton Fermer.
2. **Étant donné** une tentative en cours, **quand** le bloc d’état est affiché, **alors** la durée, l’entrée, la sortie et le total occupent quatre colonnes, avec l’agent, la phase et l’identifiant de session lorsqu’il existe.
3. **Étant donné** un fichier modifié, **quand** l’aperçu Git est affiché, **alors** le statut, le chemin, les ajouts, les suppressions et une barre proportionnelle sont lisibles.
4. **Étant donné** une timeline, **quand** elle est affichée, **alors** le plus récent est en premier, les catégories sont alignées et le compteur indique la part affichée sur 50.

### US4 — Agir sur le service sans quitter la page (P1)

L’opérateur demande un rafraîchissement ou un drain, et voit le résultat sans bloquer la lecture.

**Test indépendant** : les actions existantes de rafraîchissement et de drain sont déclenchées en same-origin, avec confirmation légère pour le drain et un message de succès ou d’erreur.

1. **Étant donné** la vue opérations, **quand** l’opérateur rafraîchit, **alors** la demande part vers le endpoint de rafraîchissement du workflow courant et un statut non bloquant confirme la mise en file ou l’erreur.
2. **Étant donné** le drain, **quand** l’opérateur le confirme, **alors** la demande part vers le endpoint de drain et l’interface signale l’état de drain dès que l’instantané l’indique.
3. **Étant donné** plusieurs workflows, **quand** l’opérateur draine l’instance, **alors** la demande utilise le drain du premier workflow, qui partage l’arrêt de l’instance.

### US5 — Lire le tableau de bord sur un écran étroit (P2)

Sur un écran d’au plus 48 rem (référence 390×844), l’opérateur parcourt les mêmes informations en une colonne.

**Test indépendant** : la feuille de style empile la barre haute, les indicateurs, les cartes et les résultats sans débordement horizontal, et le tiroir occupe toute la largeur.

1. **Étant donné** un écran étroit en multi-workflows, **quand** la vue opérations s’affiche, **alors** la barre montre le produit, le contexte, l’état du flux et un accès au sélecteur.
2. **Étant donné** un résultat, **quand** il est affiché en étroit, **alors** l’identifiant et le statut sont sur la première ligne, le titre sur la seconde.

### Cas limites

- Une durée de relance négative ou nulle affiche « Échéance atteinte ». Une durée positive affiche un compte à rebours `T-MM:SS`.
- L’absence de tokens reste distincte de zéro. Une répartition d’agent nulle n’affiche pas de barre de tokens d’entrée et de sortie.
- Un catalogue vide de résultats, une copie Git absente, un compte rendu absent et une timeline vide ont chacun une phrase explicite.
- `prefers-reduced-motion` supprime les animations. Le focus clavier reste visible. Le contraste du texte courant est d’au moins 4,5:1.
- Les identifiants de ticket restent en évidence. Les quatre agents (Antigravity, Codex, Claude, Grok) restent distinguables par une couleur dédiée, avec un libellé textuel.
- Un filtre actif survit au remplacement de l’instantané. Un drain déjà demandé est visible sans seconde confirmation obligatoire pour comprendre l’état.

## Exigences

### Exigences fonctionnelles

- **FR-001** : En mode multi-workflows, une lecture seule same-origin décrit l’instance : version, drain global, créneaux utilisés et configurés, puis pour chaque workflow le rang à partir de 1, le préfixe `/workflows/<rang>/`, le dépôt, le chemin du fichier de workflow, la chaîne d’agents, les compteurs `running`, `retrying`, `ready` et `failed`, les créneaux, les tokens et la durée cumulés, un résumé d’activité et le drain. Aucun secret ni donnée brute d’intégration n’est inclus.
- **FR-002** : La racine multi-workflows sert l’application du tableau de bord. La racine mono-workflow et chaque préfixe `/workflows/<rang>/` servent la vue opérations. La détection se fait par le chemin et par la présence du catalogue.
- **FR-003** : La vue opérations présente une barre haute (retour conditionnel, identité, flux temps réel, rafraîchir, drainer), une colonne d’état (créneaux, indicateurs, tokens, relances, agents, limites et copies) et une colonne de travail (tentatives actives, derniers résultats filtrables).
- **FR-004** : Les filtres « Tous », « PR prêtes » et « Échecs » s’appliquent aux derniers résultats côté client. « PR prêtes » retient `review_ready`. « Échecs » retient `failed` et `retryable_failure`. Le filtre ne revient pas à « Tous » lors d’une mise à jour temps réel.
- **FR-005** : Le tiroir de détail conserve les liens externes, la relance éligible, l’état courant, le compte rendu, l’aperçu Git (ajouts et suppressions séparés, barre proportionnelle) et la timeline du plus récent au plus ancien, bornée à 50 étapes.
- **FR-006** : Rafraîchir appelle le rafraîchissement same-origin du workflow courant. Drainer demande une confirmation légère puis appelle le drain same-origin. Sur le sélecteur d’instance, le drain appelle le drain du premier workflow. Le succès et l’erreur sont annoncés dans une zone de statut.
- **FR-007** : Les contrats existants restent inchangés : lecture d’état, flux d’événements, détail, relance, rafraîchissement et drain. Les champs ajoutés à l’instantané sont optionnels pour les clients actuels.
- **FR-008** : Le codage couleur est stable. Identifiants de ticket en accent. Antigravity en succès, Codex en information, Claude en avertissement, Grok en accent secondaire. Phases et résultats : en cours en information, PR prête et flux vivant en succès, relance et CI en cours en avertissement, remise en revue et copie remise en accent secondaire, échec en danger.
- **FR-009** : En dessous de 48 rem, la mise en page passe en une colonne, les indicateurs en grille 2×2, les résultats en deux lignes, et le tiroir en plein écran.
- **FR-010** : La documentation du tableau de bord décrit le catalogue multi-workflows et les actions Rafraîchir et Drainer de l’interface.

### Entités

- Catalogue d’instance et fiche workflow.
- Instantané de workflow, avec créneaux et contexte de workflow lorsqu’ils sont connus.
- Tentative active, relance, résultat filtré, détail de ticket, aperçu Git, étape de timeline.

## Critères de réussite

- **SC-001** : Un opérateur identifie en moins d’une lecture le workflow le plus chargé et l’ouvre, sur un écran 1440×900.
- **SC-002** : Sur un instantané de démonstration, les compteurs, les parts d’agents, le compte à rebours et les filtres correspondent aux données, y compris après une mise à jour temps réel.
- **SC-003** : Les actions Rafraîchir et Drainer aboutissent à un message de confirmation ou d’erreur, sans navigation.
- **SC-004** : À 390×844, aucune information des quatre vues ne demande de défilement horizontal pour être lue.
- **SC-005** : Un secret placé dans une limite de débit ou une activité n’apparaît pas dans le catalogue.

## Hypothèses

- Le drain d’instance est le drain déjà partagé par les workflows ; le premier workflow suffit à le demander.
- « Échecs définitifs » du sélecteur compte uniquement les résultats `failed`. « Échecs » de la vue workflow et du filtre compte aussi `retryable_failure`. « PR prêtes » compte `review_ready`.
- Les créneaux utilisés sont les tentatives actives. Les créneaux configurés d’un workflow sont son maximum d’agents simultanés. Les créneaux d’instance sont la limite partagée lorsqu’elle existe, sinon ce maximum.
- La chaîne d’agents affichée est celle configurée (`kind` puis `fallback`), pas seulement les agents ayant déjà consommé des tokens.
- Le résumé d’activité reprend l’activité courante déjà exposée à l’opérateur, sinon la relance la plus proche.
- Aucune police distante ni bibliothèque visuelle externe n’est ajoutée.
