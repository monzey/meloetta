# Décisions — Tableau de bord local en direct

| Décision | Motif | Variante évaluée |
| --- | --- | --- |
| Axum sur le runtime Tokio existant | Routes, SSE et réponses typées avec la pile demandée | Un serveur séparé ajouterait un second cycle de vie |
| Conserver le dernier instantané dans un canal Tokio watch | Une connexion lente saute des versions sans accumuler de file | Un journal d’événements imposerait de définir une rétention et un protocole de rattrapage |
| Récupérer l’état CI lors des opérations existantes de publication et de remise | Conserve la même vérification de branche, PR et SHA que la remise, sans requête d’arrière-plan | Un poll CI dédié changerait le profil d’accès à GitHub |
| Svelte 5, Vite et Ark UI | Pile demandée. Ark UI fournit le comportement clavier et l’état du détail repliable | Les primitives natives seules laisseraient Ark UI inutilisé |
| Compiler les assets en CI et les intégrer au binaire distribué | Préserve la distribution en un seul exécutable et le service à même origine | Une installation JavaScript à l’exécution ajouterait un prérequis |
| Projeter uniquement les champs du contrat | Les erreurs, logs, prompts et charges utiles non typées restent internes | Sérialiser des objets existants exposerait des champs inutiles |
