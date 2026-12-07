# Contrat de configuration GH-4

`agent.max_turns` accepte un entier strictement positif dans la plage d’un entier non signé de 64 bits. Sa valeur par défaut est 20. Une valeur explicite de 1 limite la tentative à un tour. La limite est réinitialisée pour chaque tentative.

Ce contrat remplace la restriction à un tour du [profil MVP](../../001-orchestration-mvp/contracts/configuration.md).
