# Contrat de présentation GH-65

- Chaque durée et chaque compteur de tokens visible expose sa valeur complète en `title`. Une date valide renseigne `time[datetime]` avec la valeur ISO d’origine et `title` avec la date et l’heure locales complètes.
- Les cartes et le détail partagent les mêmes libellés et couleurs pour des statuts équivalents. Les liens GitHub, PR et CI gardent leurs destinations.
- Les barres bicolores montrent l’entrée et la sortie, ou les ajouts et suppressions. Les libellés textuels fournissent les valeurs. La comparaison par agent affiche le pourcentage du total de tokens.
- L’interface consomme les mêmes réponses HTTP et le même flux SSE. Une horloge locale fournit les mises à jour d’affichage entre deux instantanés.
