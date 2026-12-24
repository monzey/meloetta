# Spécification — Journaux d’activité alignés

**Ticket** : GH-134
**Créée le** : 2026-12-24
**Statut** : Prête pour la planification

**Entrée** : Aligner les journaux d’activité des agents et corriger la réflexion diffusée par Grok, afin que la chronologie du tableau de bord reste lisible et comparable pour Grok, Codex, Claude et Antigravity.

Couvre la surface facultative de Symphony [§13.4](../../SPEC.md#134-optional-human-readable-status-surface), [§13.6](../../SPEC.md#136-humanized-agent-event-summaries-optional) et [§13.7](../../SPEC.md#137-optional-http-server-extension). Aucune règle d’éligibilité, de concurrence, de relance ou de publication n’est modifiée. Les résumés restent un affichage d’observation : la décision d’orchestration n’en dépend pas.

## Scénarios et tests

### US1 — Lire une réflexion Grok en une seule ligne (P1)

Pendant qu’un agent Grok réfléchit, l’opérateur voit une seule ligne de réflexion qui s’allonge, puis se termine, au lieu d’une ligne par fragment.

**Test indépendant** : rejouer un flux qui envoie plusieurs fragments de réflexion puis une fin de réflexion.

1. **Étant donné** plusieurs fragments successifs puis une fin de réflexion, **quand** la chronologie est lue, **alors** une seule entrée de réflexion contient le texte accumulé, borné comme les autres résumés, avec un statut terminé.
2. **Étant donné** une fin de réflexion sans texte et sans fragment préalable, **quand** la chronologie est lue, **alors** aucune ligne « Réflexion » en cours n’apparaît.
3. **Étant donné** deux réflexions successives et closes, **quand** la chronologie est lue, **alors** chacune reste une entrée distincte.

### US2 — Garder un compte rendu de tour Grok lisible (P1)

À la fin d’un tour Grok, l’opérateur retrouve le dernier message de l’assistant, sans doublon et sans collage des messages.

**Test indépendant** : rejouer un tour avec deux messages d’assistant puis un résultat qui recolle ces messages sans séparateur.

1. **Étant donné** un ou plusieurs messages d’assistant non vides, **quand** le résultat du tour arrive, **alors** la chronologie ne reçoit pas un second message pour ce résultat.
2. **Étant donné** ces messages, **quand** le compte rendu de tour est lu, **alors** il reprend le dernier message d’assistant, avec ses séparateurs, et non le texte recollé du résultat.
3. **Étant donné** un résultat sans aucun message d’assistant, **quand** le tour se termine, **alors** le texte du résultat reste le compte rendu et le message de repli.

### US3 — Une action en cours ne double pas la chronologie (P1)

Pour Grok, Codex, Claude et Antigravity, une commande, un outil ou un fichier qui passe d’en cours à terminé ou en échec n’occupe qu’une ligne lorsque le libellé ne change pas.

**Test indépendant** : pour chaque agent, enchaîner le début et la fin de la même commande, du même fichier et du même outil, puis lire la chronologie.

1. **Étant donné** la même action encore en cours en dernière ligne, **quand** elle se termine ou échoue avec le même libellé, **alors** la ligne existante prend le nouveau statut et la nouvelle heure.
2. **Étant donné** un libellé différent, ou une autre ligne entre les deux, **quand** la fin arrive, **alors** la chronologie conserve les deux informations.
3. **Étant donné** deux lignes strictement identiques d’affilée, **quand** la seconde arrive, **alors** seule l’heure est actualisée et le nombre de lignes ne change pas.

### US4 — Aligner les messages de fin de tour (P2)

Claude et Antigravity ne répètent pas un message déjà montré lorsque le résultat reprend exactement ce texte. Les statuts de message et de réflexion de Claude sont explicites.

**Test indépendant** : rejouer un message Claude ou Antigravity repris tel quel par le résultat, puis un résultat au texte différent.

1. **Étant donné** un message d’assistant Claude, **quand** il est affiché, **alors** son statut est terminé. Une réflexion Claude est en cours.
2. **Étant donné** un résultat Claude dont le texte reprend le dernier bloc de texte, **quand** le tour se termine, **alors** aucun second message n’est ajouté. Le compte rendu de tour reste disponible.
3. **Étant donné** un résultat au texte différent, **quand** le tour se termine, **alors** ce texte reste un message et un compte rendu distincts.
4. **Étant donné** une réponse Antigravity déjà publiée à sa clôture, **quand** le résultat reprend le même texte, **alors** la chronologie ne reçoit pas un second message. Un résultat différent reste visible.

### Cas limites

- Un fragment de réflexion vide n’ajoute pas de ligne. Le texte accumulé est assaini et tronqué à la limite habituelle des résumés d’activité.
- Une réflexion dont le texte ne prolonge pas la ligne en cours reste une entrée distincte, afin de conserver les réflexions séparées des autres agents.
- Un message identique au précédent, y compris lorsque le précédent était sans statut ou en cours, ne crée pas une seconde ligne. Un message au texte différent reste une nouvelle ligne.
- Un compte rendu absent, un résultat en échec sans message d’assistant et les secrets déjà masqués conservent le comportement actuel.
- La chronologie reste bornée aux 50 dernières étapes. Une mise à jour sur place ne consomme pas une place supplémentaire.

## Exigences

### Exigences fonctionnelles

- **FR-001** : Plusieurs fragments de réflexion Grok suivis d’une fin produisent une seule entrée de chronologie, au texte accumulé et assaini, au statut terminé. Une fin sans fragment et sans texte ne produit aucune entrée « Réflexion ».
- **FR-002** : Après au moins un message d’assistant Grok non vide, le résultat du tour ne crée pas un second message. Le compte rendu de tour est ce dernier message. Sans message d’assistant, le texte du résultat reste le repli.
- **FR-003** : Pour les quatre agents, la dernière étape de la chronologie absorbe le passage d’en cours, ou d’un statut absent, vers terminé ou en échec lorsque la catégorie et le libellé sont les mêmes.
- **FR-004** : Les mises à jour de réflexion qui prolongent le texte d’une réflexion encore en cours modifient cette ligne (texte, statut, heure) au lieu d’en ajouter une autre.
- **FR-005** : Un second message de même texte que le message immédiatement précédent ne s’ajoute pas. Si le précédent était sans statut ou en cours, son statut et son heure sont actualisés.
- **FR-006** : Claude publie le message d’assistant comme terminé et la réflexion comme en cours, et n’ajoute pas le message de résultat lorsque son contenu reprend le dernier bloc de texte.
- **FR-007** : Antigravity n’ajoute pas le message de résultat lorsque ce texte vient d’être émis à la clôture de la réponse. Un texte différent reste publié.
- **FR-008** : Codex reste compatible avec FR-003, FR-004 et FR-005 : une commande, un fichier ou un outil dont le libellé est stable du début à la fin n’occupe qu’une ligne.
- **FR-009** : Les secrets restent masqués. Les textes vides restent ignorés. Le tampon de 50 étapes et la limite du compte rendu de tour ne changent pas.
- **FR-010** : Le guide du tableau de bord décrit le regroupement des statuts, de la réflexion et des messages de fin de tour.

### Entités

- **Étape d’activité** : catégorie, libellé assaini, statut facultatif (en cours, terminé, en échec) et horodatage. La chronologie en conserve au plus 50.
- **Réflexion en cours** : texte accumulé des fragments Grok, publié comme une étape de réflexion en cours puis close.
- **Dernier message d’assistant** : dernier texte non vide déjà montré, utilisé pour éviter un doublon et pour le compte rendu Grok.
- **Compte rendu de tour** : dernier texte de fin de tour assaini, distinct de la chronologie.

## Critères de réussite

- **SC-001** : Un flux Grok d’au moins trois fragments de réflexion puis une fin laisse exactement une réflexion dans la chronologie, au texte accumulé tronqué à la limite habituelle, au statut terminé, et zéro ligne « Réflexion » produite seulement parce que le texte manquait.
- **SC-002** : Un tour Grok avec deux messages d’assistant et un résultat recollé sans séparateur laisse ces deux messages, zéro message supplémentaire issu du résultat, et un compte rendu égal au dernier message d’assistant.
- **SC-003** : Pour chacun des quatre agents, une commande, un fichier et un outil au libellé stable qui passent d’en cours à terminé ou en échec laissent une seule ligne chacun dans la chronologie.
- **SC-004** : Un résultat Claude ou Antigravity identique au message déjà publié n’ajoute aucune ligne. Un résultat au texte différent reste visible. Les jeux d’essai existants de secrets, d’outils et de compte rendu distinct restent verts.

## Hypothèses

- Le regroupement de statut ne regarde que la dernière ligne. Une fin qui n’est plus la dernière ligne, ou dont le libellé a changé, reste une nouvelle ligne : l’opérateur voit alors l’ancien libellé et le nouveau.
- Une réflexion ne fusionne avec la précédente que si celle-ci est en cours et que le nouveau texte prolonge le précédent (ou lui est identique). Deux réflexions au texte différent restent distinctes.
- « Le contenu reprend le dernier message » signifie le même texte après l’assainissement déjà utilisé pour le compte rendu de tour.
- Le compte rendu Grok privilégie toujours le dernier message d’assistant lorsqu’il existe, y compris si le résultat porte un autre texte. Le texte du résultat n’est le repli qu’en l’absence de message d’assistant.
- Aucune nouvelle dépendance n’est requise. Le comportement reste couvert par les tests du tableau de bord et des quatre adaptateurs, sans ouvrir de socket réseau.
