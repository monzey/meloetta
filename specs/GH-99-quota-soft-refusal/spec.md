# Spécification GH-99 — Quota malgré un refus headless

**Fonctionnalité** : `GH-99-quota-soft-refusal`  
**Date** : 2026-12-13  
**Statut** : Validée pour la planification  
**Ticket** : GH-99

Un tour Antigravity peut annoncer un quota épuisé et, dans la même seconde, se terminer par un refus headless de confirmation d’outil. L’opérateur doit alors voir un quota, pas un échec définitif, pour que le ticket poursuive avec l’agent suivant dans la même copie.

Cette spécification couvre [Symphony §8.4](../../SPEC.md#84-retry-and-backoff) et [§17.4](../../SPEC.md#174-orchestrator-dispatch-reconciliation-and-retry) : seul un quota explicite suspend l’agent et permet la bascule déjà définie. Elle ne change pas l’ordre `agent.kind` / `agent.fallback` ni le traitement d’un refus réel.

## Scénarios utilisateur et tests

### US1 — Poursuivre après un quota masqué par un refus (P1)

L’agent en cours annonce un quota explicite, puis le tour se termine par un refus headless (soft-refus de confirmation ou refus d’outil). L’opérateur voit le quota, l’agent suspendu et l’échéance annoncée. Le ticket reprend tout de suite sur l’agent suivant disponible, dans la même copie, sans le délai d’une relance ordinaire.

**Test indépendant** — Rejouer un tour qui contient à la fois l’annonce de quota et le refus, puis vérifier la bascule et les vues d’exécution.

1. **Étant donné** un tour dont le diagnostic ou le résultat contient « individual quota reached » (ou un signal de quota déjà reconnu, y compris une erreur structurée de quota) et une échéance du type « Resets in 2h43m5s », **quand** le tour se termine par un soft-refus ou un refus d’outil, **alors** la tentative est un quota épuisé et l’échéance annoncée est conservée.
2. **Étant donné** le même quota sans échéance exploitable, **quand** le tour se termine par ce refus, **alors** la tentative reste un quota et le délai de vérification déjà utilisé pour un quota sans date s’applique.
3. **Étant donné** ce résultat de quota, **quand** un agent suivant est disponible, **alors** il reprend le ticket dans la même copie dès l’arrêt du tour, sans délai de relance ordinaire.
4. **Étant donné** ce tour, **quand** l’opérateur consulte le journal et le tableau de bord, **alors** ils indiquent le quota épuisé, l’agent suspendu et l’échéance. Ils n’affichent pas un échec définitif de permission pour ce tour.

### US2 — Laisser un refus seul définitif (P1)

Sans signal de quota, un refus ou une authentification arrête la tentative. Une erreur d’outil qui n’est pas un refus reste temporaire. Aucune bascule d’agent n’a lieu.

**Test indépendant** — Rejouer le même refus sans mention de quota, puis une erreur d’outil ordinaire et une authentification.

1. **Étant donné** un soft-refus ou un refus d’outil sans signal de quota, **quand** le tour se termine, **alors** la tentative reste un refus définitif et l’agent suivant n’est pas lancé.
2. **Étant donné** une authentification demandée, sans signal de quota ou même si le tour mentionne aussi un quota, **quand** le tour se termine, **alors** la tentative reste un échec d’authentification définitif.
3. **Étant donné** une erreur d’outil ordinaire, **quand** elle ne constitue pas un refus headless, **alors** la tentative reste temporaire, y compris si le texte de l’outil reprend une formule de quota.

### Cas limites

- Le quota et le refus peuvent arriver sur des canaux distincts du même tour (diagnostic, résultat, erreur d’outil) ou dans le même texte.
- Sans agent suivant disponible, le ticket attend selon les règles de quota déjà en place.
- L’ordre de préférence des agents n’est pas modifié. Un refus réel, sans quota, ne devient pas un quota.

## Exigences

### Exigences fonctionnelles

- **FR-001** : Un signal explicite de quota déjà reconnu reste un quota lorsque le même tour se termine par un soft-refus de confirmation ou un refus d’outil. L’échéance annoncée est conservée.
- **FR-002** : Sans échéance exploitable, le délai de vérification existant d’un quota s’applique. La bascule vers l’agent suivant disponible reprend la même copie, sans délai de relance ordinaire, et les vues indiquent le quota, l’agent suspendu et l’échéance.
- **FR-003** : Un refus headless sans signal de quota reste un échec définitif et ne provoque pas de bascule. Une authentification reconnue reste définitive, y compris si le tour mentionne aussi un quota. Une erreur d’outil ordinaire reste temporaire.

### Entités

- **Tour d’agent** : diagnostic, résultat et erreurs d’outil produits par une même tentative.
- **Signal de quota** : annonce explicite déjà reconnue, avec une échéance facultative.
- **Refus headless** : soft-refus de confirmation ou refus d’outil, distinct d’une erreur d’outil ordinaire et d’une authentification.

## Critères de réussite

- **SC-001** : Dans les scénarios de test, chaque tour qui combine un quota explicite et un refus headless est compté comme un quota, avec l’échéance lorsqu’elle est annoncée, et jamais comme un échec définitif de permission.
- **SC-002** : Lorsqu’un agent suivant est disponible, la reprise a lieu dans la même copie avant le délai d’une relance ordinaire. Le journal et le tableau de bord nomment le quota, l’agent suspendu et l’échéance.
- **SC-003** : Un refus sans quota, une authentification et une erreur d’outil ordinaire conservent leur issue actuelle dans les scénarios de test, et le refus sans quota ne bascule pas.

## Hypothèses

- Les formules de quota et de refus déjà reconnues restent la référence. Le journal réel « soft-denying » est un soft-refus au même titre que « soft-denied ».
- La bascule, la suspension et le délai sans échéance existent déjà. Ce ticket ne fait que classer le tour pour qu’ils s’appliquent.
- Une authentification reconnue continue de l’emporter sur un quota mentionné dans le même tour.
- Une formule de quota présente seulement dans une erreur d’outil ordinaire ne transforme pas cette erreur en quota.
