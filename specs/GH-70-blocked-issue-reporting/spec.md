# Spécification — Signaler les blocages définitifs sur le ticket GitHub (GH-70)

**Branche de publication** `meloetta/GH-70`

**Créée le** 2026-12-11

**Statut** Prête pour la planification

**Entrée** GH-70 — Signaler les blocages définitifs sur le ticket GitHub

## Scénarios et tests

### US1 — Signaler un blocage définitif par label et/ou commentaire dédupliqué (P1)

Un opérateur suit ses tickets depuis GitHub ou `gh-dash` sans consulter en permanence les journaux ni le tableau de bord local. Lorsqu’un ticket passe en échec définitif (permissions headless refusées, échec irrécupérable, PR fermée ou bloquée, impossibilité de préparer la copie ou le prompt), l’opérateur veut voir immédiatement sur l’issue GitHub que le ticket est bloqué et pourquoi, sans spam ni fuite de secrets.

**Priorité** : C’est la valeur centrale du ticket : rendre visible dans GitHub un blocage qui sinon reste silencieux.

**Test indépendant** : Configurer `github_publish.blocked` avec un label et/ou `comment: true`, déclencher un échec définitif sur un ticket ouvert et vérifier que le label configuré est posé et qu’un seul commentaire synthétique sanitisé est publié, sans nouveau commentaire si le même motif se reproduit.

**Scénarios d’acceptation** :

1. **Étant donné** un workflow avec `github_publish.blocked.label` configuré, **quand** un ticket passe en échec définitif, **alors** Meloetta pose le label configuré sur l’issue GitHub ouverte, conserve son label de routage et ne relance pas le ticket (ni dans le processus courant ni après un redémarrage tant que le label de blocage reste présent).
2. **Étant donné** un workflow avec `github_publish.blocked.comment: true`, **quand** un ticket passe en échec définitif, **alors** Meloetta publie sur l’issue un commentaire concis et sanitisé indiquant l’agent concerné, le motif lisible et, s’il existe, un extrait borné exempt de secrets et de sortie brute d’agent.
3. **Étant donné** une issue qui porte déjà un commentaire de blocage Meloetta pour le même motif, **quand** le même motif survient de nouveau, **alors** Meloetta ne publie pas de commentaire dupliqué.
4. **Étant donné** une issue qui porte déjà un commentaire de blocage Meloetta pour un motif donné, **quand** un autre motif d’échec définitif survient ultérieurement, **alors** Meloetta publie un commentaire pour ce nouveau motif.
5. **Étant donné** un échec transitoire, un épuisement de quota, une annulation ou une remise réussie, **quand** la tentative se termine, **alors** aucun signalement de blocage n’est effectué.

---

### US2 — Configuration optionnelle, validation et rechargement à chaud (P1)

Un opérateur peut activer ou désactiver le signalement de blocage dans le fichier de workflow sans modifier le comportement par défaut des workflows existants.

**Priorité** : La fonctionnalité doit rester strictement optionnelle afin de ne provoquer aucune écriture GitHub non demandée.

**Test indépendant** : Charger un workflow sans section `blocked`, puis avec différents réglages valides et invalides, et recharger le workflow à chaud.

**Scénarios d’acceptation** :

1. **Étant donné** un workflow sans section `github_publish.blocked` (ou avec `label` absent et `comment: false`), **quand** un ticket passe en échec définitif, **alors** aucun appel d’écriture supplémentaire n’est effectué sur GitHub.
2. **Étant donné** un workflow contenant `github_publish.blocked.label` vide, composé uniquement d’espaces, multi-ligne ou identique à un label de routage requis, **quand** le workflow est chargé ou rechargé, **alors** la configuration est rejetée avec un message explicite et le rechargement invalide conserve la configuration active précédente.
3. **Étant donné** un workflow valide modifié à chaud pour activer, modifier ou désactiver `github_publish.blocked`, **quand** le prochain échec définitif survient, **alors** le nouveau réglage s’applique immédiatement sans perturber le suivi de revue en cours.

---

### US3 — Tolérance aux erreurs API GitHub (P2)

Un incident réseau, une limite de débit ou un manque de permissions GitHub lors du signalement ne doit jamais interrompre l’orchestrateur ni bloquer les autres tickets.

**Priorité** : Le signalement est un mécanisme d’observabilité best-effort qui ne doit pas dégrader la fiabilité du service.

**Test indépendant** : Simuler un échec d’API GitHub (HTTP 403/500, limite de débit ou erreur réseau) pendant le signalement d’un échec définitif et vérifier que l’orchestrateur journalise l’échec, garde le ticket bloqué en mémoire et poursuit normalement le traitement des autres tickets.

**Scénarios d’acceptation** :

1. **Étant donné** `github_publish.blocked` configuré et une API GitHub en échec lors de l’ajout du label ou de la publication du commentaire, **quand** un ticket passe en échec définitif, **alors** Meloetta journalise un avertissement structuré (`event = "blocked_report_failed"`), maintient le ticket en état bloqué et continue d’orchestrer les autres tickets sans relance ni arrêt du service.

---

### Cas limites

- Si l’issue GitHub a déjà été fermée entre-temps ou ne correspond pas à l’identité attendue du ticket, Meloetta n’ajoute ni label ni commentaire.
- Si l’issue porte déjà le label de blocage (comparaison insensible à la casse), Meloetta n’effectue pas d’appel d’ajout de label redondant.
- Si `comment` vaut `false` (valeur par défaut), Meloetta ne lit ni n’écrit les commentaires de l’issue.
- Si `label` est omis et `comment: true`, Meloetta publie uniquement le commentaire dédupliqué sans ajouter de label.
- Si l’extrait disponible contient des secrets (jetons GitHub, clés API, en-têtes `Authorization`, identifiants dans une URL), des caractères de contrôle ou des marqueurs HTML `<!--`, ceux-ci sont masqués/neutralisés et la taille de l’extrait est bornée.
- Pendant l’arrêt gracieux du service (`shutdown`), une tentative annulée ne déclenche pas de signalement de blocage.
- Pour débloquer un ticket après correction de la cause, l’opérateur retire le label de blocage sur GitHub (le label de routage ayant été conservé) et redémarre le service si celui-ci n’a pas encore été redémarré.

## Exigences

### Exigences fonctionnelles

- **FR-001** Le workflow DOIT accepter une section optionnelle `github_publish.blocked` contenant `label` (chaîne optionnelle) et `comment` (booléen optionnel, `false` par défaut). Sans `github_publish`, cette section n’existe pas.
- **FR-002** La validation du workflow DOIT rejeter les champs inconnus dans `github_publish.blocked`, un `label` vide/blanc ou contenant des caractères de contrôle/sauts de ligne, ainsi qu’un `label` égal (sans tenir compte de la casse) à un label de `tracker.required_labels`.
- **FR-003** Le rechargement à chaud du workflow DOIT appliquer les modifications valides de `github_publish.blocked` aux blocages suivants sans invalider le suivi de revue/CI existant lorsque `base` et `review` n’ont pas changé.
- **FR-004** Sans `github_publish.blocked` actif (section absente, ou `label` absent et `comment: false`), Meloetta NE DOIT effectuer aucun appel d’écriture supplémentaire sur GitHub lors d’un échec définitif.
- **FR-005** Lorsqu’un ticket du périmètre actif passe en échec définitif (`Outcome::Permanent` ou blocage définitif d’orchestration tel que PR bloquée/fermée, erreur de rendu du prompt, indisponibilité d’agent de publication ou remise locale illisible) et que `github_publish.blocked` est actif, Meloetta DOIT déclencher le signalement via une interface interne confinant les appels GitHub à l’adaptateur GitHub.
- **FR-006** Lorsque `blocked.label` est configuré, l’adaptateur DOIT vérifier l’identité et l’état ouvert de l’issue, puis poser le label configuré s’il est absent (comparaison insensible à la casse). Le label de routage est conservé sur l’issue.
- **FR-007** Pour éviter toute boucle de relance malgré la conservation du label de routage, Meloetta DOIT maintenir le ticket bloqué dans l’orchestrateur en mémoire et considérer comme inéligible tout ticket portant déjà le `blocked.label` configuré (y compris après un redémarrage).
- **FR-008** Lorsque `blocked.comment` vaut `true`, l’adaptateur DOIT vérifier les commentaires existants de l’issue (en suivant la pagination) afin d’éviter tout doublon pour le même motif, puis publier un commentaire concis et sanitisé contenant un marqueur de déduplication, l’agent concerné (ou l’orchestrateur), le motif lisible (et son code) ainsi qu’un extrait borné sans secret lorsqu’un extrait est disponible.
- **FR-009** Toute erreur survenue lors du signalement d’un blocage DOIT être journalisée en avertissement structuré avec `event = "blocked_report_failed"` sans interrompre l’orchestrateur ni relancer le ticket bloqué.
- **FR-010** Le signalement DOIT utiliser exclusivement le jeton de publication dédié (`MELOETTA_GITHUB_PUBLISH_TOKEN`) côté hôte et ne jamais exposer de secret ni de sortie brute d’agent dans les commentaires ou les journaux.
- **FR-011** `README.md` DOIT documenter la configuration `github_publish.blocked`, la permission GitHub requise (`Issues: Read and write`), la politique relative au label de routage (conservé, exclusion de l’éligibilité tant que le label de blocage est présent) et le comportement de déduplication/non-blocage.

### Entités clés

- **Politique de signalement de blocage** : Réglage optionnel rattaché à la publication GitHub, composé d’un label de blocage optionnel et d’un indicateur de commentaire synthétique.
- **Rapport de blocage** : Synthèse interne indépendante de GitHub produite par l’orchestrateur lors d’un échec définitif : agent concerné (optionnel), code de motif, et extrait sanitisé borné (optionnel).
- **Marqueur de déduplication** : Empreinte déterministe insérée dans le commentaire de blocage (liée au motif) permettant de détecter si le même motif a déjà été signalé sur l’issue.

## Critères de réussite

### Résultats mesurables

- **SC-001** Avec `github_publish.blocked` activé, 100 % des échecs définitifs sur une issue ouverte posent le label configuré (au plus un appel d’ajout si absent) et/ou publient exactement un commentaire synthétique pour un motif donné, même si le même motif se répète plusieurs fois.
- **SC-002** Sans `github_publish.blocked` actif, 0 appel d’écriture supplémentaire n’est émis sur GitHub lors d’un échec définitif.
- **SC-003** Aucun secret reconnu (jetons GitHub, clés API, en-têtes `Authorization`, identifiants dans les URL) ni sortie brute d’agent n’apparaît dans le commentaire publié.
- **SC-004** En cas d’échec d’API GitHub pendant le signalement, l’orchestrateur journalise `event = "blocked_report_failed"` et poursuit le traitement des autres tickets éligibles sans interruption.
- **SC-005** Un ticket portant le label de blocage configuré et son label de routage n’est pas relancé en boucle, y compris après un redémarrage du service, jusqu’au retrait du label de blocage.

## Hypothèses et conformité

- Le signalement s’appuie sur le jeton de publication déjà configuré pour `github_publish` (`MELOETTA_GITHUB_PUBLISH_TOKEN`), qui doit disposer de la permission `Issues: Read and write` (déjà requise lorsque `github_publish.review` est activé).
- Les libellés humains des motifs en français réutilisent la terminologie déjà établie dans le tableau de bord Meloetta (`dashboard/src/labels.js`) avec repli lisible pour tout code futur.
- La conservation du label de routage couplée à l’exclusion par `blocked.label` dans l’éligibilité est choisie plutôt que le retrait du label de routage : cela préserve la visibilité du ticket dans les vues filtrées sur le label de routage (ex. `gh-dash`), évite de modifier des labels de triage arbitraires et garantit l’absence de boucle même après redémarrage.
- Exigences [Symphony](../../SPEC.md) couvertes : §5.3 et §5.5 (schéma et validation du workflow), §6.2 (rechargement à chaud), §7.1–§7.4 (états d’orchestration et idempotence), §8.2 (règles d’éligibilité), §11.4–§11.5 (gestion d’erreur et frontière des écritures tracker), §13.1 (journalisation structurée), §14.1–§14.2 (classes d’échec et comportement de reprise), §15.3 (protection des secrets), §17.1 et §17.3–§17.4 (matrice de validation).
