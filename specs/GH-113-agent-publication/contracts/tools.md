github_publish reçoit commit, source et target, avec le contenu ou pull_number pour une déclaration vérifiée. feedback et handoff réutilisent le registre.

Le dépôt est celui de github_publish.repository ou, par défaut, celui du tracker. Les sources sont des noms exacts ou des préfixes terminés par une barre oblique. Les cibles sont exactes. Le SHA est le HEAD local complet en minuscules. Une déclaration exige une PR ouverte du même dépôt avec le bloc documenté dans README.md. Elle renvoie la même URL qu’une publication et suit la même politique review.

github_review_feedback reçoit un objet vide et fournit le numéro, le dépôt, la source, la cible et le SHA pour une PR retrouvée. github_handoff reçoit le SHA et contrôle la CI de cette PR avant la transition configurée.
