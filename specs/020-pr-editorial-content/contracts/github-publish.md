# Contrat — Contenu éditorial de github_publish

Le [contrat de publication](../../004-publish-pull-request/contracts/github-publish.md) décrit le périmètre GitHub et sera actualisé lors de l’implémentation. Le [modèle de données](../data-model.md) fixe les types et les bornes.

- À la création, `title` prime quand il est fourni. Le défaut comprend l’identifiant du ticket, puis son titre normalisé sur une ligne s’il est disponible. La troncature ajoute une ellipse sans couper un caractère Unicode.
- À la reprise, seul un `title` fourni peut changer le titre. L’envoi des champs modifiés se fait dans un même PATCH après la vérification de la PR et de son SHA, y compris si le POST précédent a créé une PR avant de perdre sa réponse.
- Le texte fourni se place sous le statut de validation dans les délimiteurs réservés. Les séquences `<!--` du contenu éditorial deviennent `&lt;!--`.
- Un diagnostic `request:` signale un champ invalide ou un mélange des deux formats avant toute publication.
