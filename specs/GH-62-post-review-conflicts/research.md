# Recherche — GH-62

## Retrouver les PR remises

La liste paginée des PR ouvertes permet de retrouver les publications précédentes, y compris après un redémarrage. Le périmètre découle du dépôt, de la branche de base, de la branche du ticket, du marqueur de publication et de la copie propriétaire. Un registre local de toutes les PR aurait nécessité de reconstruire les remises antérieures. La [référence REST](https://docs.github.com/en/rest/pulls/pulls#list-pull-requests) décrit les paramètres de filtrage et de pagination.

## Réactiver une publication

La relance sauvegardée précède les écritures distantes. Une nouvelle lecture confirme l’identité de la PR et du commit. Le service emploie la mutation GitHub de conversion en brouillon, puis rétablit le label configuré. Une réponse manquante peut être rejouée en relisant les états. Cela réutilise les règles normales d’éligibilité et la remise en revue sur un SHA contrôlé.

La [référence GraphQL de GitHub](https://docs.github.com/en/graphql/reference/pulls#convertpullrequesttodraft) documente la conversion. La [référence GitHub Actions](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#pull_request) décrit le lancement sur mise à jour de la PR après résolution du conflit.
