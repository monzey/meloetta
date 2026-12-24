# Research: Journaux d’activité alignés

## Décision 1 — Transition de statut sur la dernière étape seulement

- **Decision**: Dans `Issue::push_activity`, si la dernière étape a la même catégorie et le même libellé, et que son statut est absent ou `Running`, un statut `Completed` ou `Failed` met à jour `status` et `at` sur place.
- **Rationale**: Le ticket demande cette fusion pour que commande, outil et fichier ne doublonnent pas. Limiter la recherche à la dernière ligne garde le tampon prévisible et n’efface pas une action déjà recouverte par une autre.
- **Alternatives considered**: Rechercher une étape `Running` plus ancienne du même libellé. Rejeté : le ticket dit « la dernière étape », et une recherche arrière masquerait une action intermédiaire.

## Décision 2 — Réflexion fusionnée seulement si le texte se prolonge

- **Decision**: Deux étapes `Thinking` consécutives fusionnent lorsque la précédente est `Running` et que le nouveau libellé est identique ou commence par le précédent (après retrait de l’ellipse finale). Le texte, le statut et l’heure sont mis à jour sur place.
- **Rationale**: Grok émet le texte accumulé, donc chaque delta prolonge le précédent, puis la fin passe le statut à `Completed`. Fusionner toute réflexion suivante effacerait les pensées distinctes d’Antigravity (`Vérification du diff` puis `Contrôle des cas limites`) et de Codex.
- **Alternatives considered**: Remplacer systématiquement le libellé dès que la précédente est `Running`. Rejeté : régression visible sur les réflexions déjà couvertes par les contrats Antigravity et Codex, sans gain pour SC-001 une fois les deltas accumulés.

## Décision 3 — Message identique consécutif

- **Decision**: Un `Message` dont le libellé est égal à celui du `Message` précédent ne s’empile pas. Si le précédent est sans statut ou `Running`, `status` et `at` sont mis à jour. Sinon seule l’heure change lorsque le statut est le même.
- **Rationale**: Filet de sécurité pour les fins de tour consécutives. Les doublons non consécutifs (un outil entre le message et le résultat) sont évités dans l’adaptateur.
- **Alternatives considered**: Fusionner aussi les messages de texte différent lorsque le précédent est `Running`. Rejeté : cela écraserait deux messages d’assistant distincts.

## Décision 4 — Grok accumule la réflexion et préfère le dernier assistant

- **Decision**: Les frames `thinking` de `subtype` `delta` (ou sans subtype) ajoutent leur `text` à un tampon borné (8 192 caractères) et émettent une étape `Thinking` / `Running` lorsque le libellé assaini change. `subtype` `completed` émet `Completed` avec le texte accumulé, ou rien si le tampon est vide. Le texte d’une frame `completed` ne remplace le tampon que s’il le prolonge ou si le tampon est vide. Le dernier message `assistant` non vide est mémorisé. Sur `result`, aucun second `Message` n’est émis et `turn_summary` reprend ce message. `result.result` n’est utilisé que sans message d’assistant. En échec avec un message d’assistant déjà émis, une erreur explicite reste une étape `Lifecycle` / `Failed` ; le compte rendu reste le message d’assistant.
- **Rationale**: Le champ `result` de Grok recolle les messages sans séparateur. Le préférer dégrade le compte rendu même lorsqu’il n’est pas un simple doublon du dernier message. Le repli conserve les tours qui ne portent qu’un résultat.
- **Alternatives considered**: Garder `result.result` lorsqu’il diffère du dernier assistant. Rejeté : le ticket réserve ce champ au repli sans message d’assistant.

## Décision 5 — Claude et Antigravity évitent le doublon à la source

- **Decision**: Claude émet `Message` / `Completed` et `Thinking` / `Running` sur les blocs `assistant`. Sur `result`, si le texte assaini par `sanitize_turn_summary` est égal au dernier bloc `text`, l’étape de message est omise et le compte rendu est quand même envoyé. Antigravity mémorise le texte publié à l’état `DONE` de `agent_response` et omet le `Message` de `result` lorsque le même assainissement coïncide. Un résultat différent reste émis.
- **Rationale**: Ces doublons ne sont pas toujours la dernière ligne (des outils peuvent s’intercaler). La projection ne peut pas les voir. La comparaison par compte rendu assaini ignore les écarts de blancs déjà normalisés.
- **Alternatives considered**: Comparer seulement les 200 caractères du libellé. Rejeté : deux textes longs partageant un préfixe tronqué ne sont pas « le même message ».

## Décision 6 — Codex

- **Decision**: Aucun changement de décodage. Les paires début/fin dont le libellé est déjà identique sont absorbées par la projection. Les paires dont le libellé change (commande complétée par un texte différent) restent deux lignes, conformément à la décision 1.
- **Rationale**: Le contrat actuel vérifie volontairement un démarrage redacté et une fin au libellé plus court. Les forcer à un seul libellé masquerait cette information.
- **Alternatives considered**: Réécrire le libellé de fin avec celui du début. Rejeté : hors du ticket et perte du libellé réellement terminé.
