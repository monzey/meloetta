# Décisions de conception — GH-46

| Décision | Motif | Autre option examinée |
| --- | --- | --- |
| Borne de 200 caractères Unicode pour le titre et 8 000 pour le corps | Un titre concis et un budget éditorial équivalent aux deux champs historiques de 4 000 caractères chacun | Une borne unique pour le titre et le corps |
| Titre par défaut calculé seulement à la création | Le titre du ticket apporte du contexte. Une mise à jour sans titre préserve un renommage humain | Régénérer le titre à chaque publication |
| Relire la PR puis envoyer seulement les champs modifiés | Réutilise les contrôles de périmètre et de SHA et laisse intactes les métadonnées indépendantes | Réécrire tout le titre et la description |
| Conserver l’en-tête du bloc de suivi à l’identique | Le suivi et la remise vérifient déjà ce format. Les délimiteurs saisis par l’agent sont échappés dans le texte éditorial | Modifier le format et migrer les PR existantes |
