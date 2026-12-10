# Modèle — GH-28

- **Préférences.** `agent.kind` donne le premier agent. `agent.fallback` est une liste ordonnée d’agents distincts, qui exclut le premier. Une liste omise ou vide correspond à un seul agent.
- **Suspension.** Une entrée par agent. L’échéance future annoncée prime. Sans échéance future exploitable, appliquer le délai de relance initial de 10 secondes, borné par le maximum configuré. Le suivi utilise une échéance monotone et expose sa date en UTC.
- **Reprise.** L’ordonnanceur conserve la copie de la tentative interrompue, l’agent précédent et l’étape. Après une remise locale, une reprise en mode publication exige un agent capable de publier et, si activée, d’effectuer la remise en revue.
- **Observation.** Le tableau de bord affiche l’agent actif. L’attente sur quota affiche le prochain agent compatible à vérifier et l’échéance de vérification. La bascule identifie l’agent qui a signalé le quota et celui qui reprend.
