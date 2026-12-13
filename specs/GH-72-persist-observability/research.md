# Choix techniques — GH-72

- **Stockage**. Un instantané versionné dédié réutilise le remplacement via un
  fichier temporaire privé, synchronisé avant renommage, puis synchronise le
  répertoire parent. Ajouter les données au fichier de reprise couplerait
  leurs évolutions et leurs modes de panne.
- **Périmètre**. Hacher le chemin canonique du workflow (lorsqu’il existe) et
  le dépôt normalisé. Vérifier également l’empreinte à la lecture pour détecter
  une copie hors périmètre. Un changement de racine en cours d’exécution
  conserve les cumuls du même périmètre dans la nouvelle racine, comme le
  chemin critique. Un changement de dépôt charge son propre instantané.
- **Comptabilité**. Repartir des compteurs par agent. La durée active reste
  calculée en direct et est ajoutée au cumul à la fin de la tentative. Un
  redémarrage ne comptabilise aucune durée active provenant d’un instantané.
- **Historique**. Dédupliquer par ticket et conserver les 50 résultats les plus
  récents, indépendamment de la section des tentatives et des relances actives.
  Les raisons libres et le détail des tentatives restent en mémoire.
