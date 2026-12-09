# Modèle de données — GH-11

| Entité | Champs et invariants |
| --- | --- |
| Mise à jour de métriques | Clé de tentative, trois compteurs absolus optionnels et une limite optionnelle. Chaque compteur présent est un entier non négatif sur 64 bits. Une limite présente est un objet JSON. |
| Tentative active | Clé unique, instant de lancement et maximum observé par compteur. Les maxima démarrent à zéro et persistent entre les tours d’un même fil. |
| Fin de tentative | Clé, résultat et instant monotone relevé par le worker à la fin. Seule la fin de la tentative active est comptabilisée. |
| Agrégat du service | Trois cumuls de tokens saturés à la capacité de leur type, durée cumulée des tentatives terminées et dernier objet de limite reçu. La durée présentée ajoute le temps écoulé de la tentative active à la durée des tentatives terminées. |

Un champ absent, inférieur au maximum ou invalide laisse le compteur correspondant intact. Une limite absente ou nulle laisse intacte la dernière limite reçue. Le premier événement de fin retire la tentative active et fige sa contribution.
