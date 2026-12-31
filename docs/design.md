# Design du framework natif en Rust

Version 7, 30 décembre 2026.

## 1. La promesse

**Une seule boîte à outils en Rust pour faire toute l'app, du premier bouton à la publication.**

Tu écris ton app une fois. Elle a l'air chez elle sur iPhone, sur Android et sur le web.

### Ce qui est décidé

| Sujet | Décision |
|---|---|
| **Systèmes en premier** | iPhone, Android et web |
| **Versions minimales** | iOS 26, Android 10 et les navigateurs suivis par Baseline |
| **Ordinateurs** | Mac, Windows et Linux, bien plus tard |
| **Langage** | Rust partout |
| **Moteur** | Écrit par nous, en partant de zéro. Le reste s'appuie sur des briques connues |
| **Style** | Des réglages courts comme Tailwind, en vraies méthodes Rust |
| **Look de départ** | Les formes de chaque système, avec les mêmes couleurs partout. Sur le web, un thème sobre créé par nous |
| **Mise à jour de l'écran** | Quand une valeur change, seul ce qui l'utilise est modifié |
| **Calcul des positions** | Chaque système calcule sur place, avec les mêmes règles |
| **Longues listes** | La liste du système demande ses lignes au moteur |
| **Adresses des pages** | Écrites au-dessus de chaque page, et trouvées automatiquement |
| **Grands écrans** | Le menu s'adapte tout seul. Le dev règle le reste par taille, comme avec Tailwind |
| **Attente et erreurs** | Un écran de base pour chaque cas, que le dev peut cacher ou remplacer entièrement |
| **Données à jour** | Chaque envoi indique ce qu'il modifie, et les écrans concernés se rechargent |
| **Première page du site** | Préparée par un serveur à chaque visite |
| **Pendant le développement** | L'app est reconstruite et relancée à chaque changement |
| **Correctifs** | Par le store, comme avec Swift |

## 2. L'idée centrale

> **Tu décris l'app. Chaque système la construit avec ses propres pièces.**

C'est comme un architecte qui donne le même plan à trois artisans. Chacun construit la même maison avec les matériaux de son pays. Tes sections deviennent des onglets sur iPhone, une barre en bas sur Android et un menu sur le web.

## 3. Tout ce qu'il y a dans la boîte

| Pièce | Ce que tu écris | Ce qui est géré pour toi |
|---|---|---|
| **Écrans** | Texte, bouton, liste, formulaire, image | Les vrais composants du système |
| **Navigation** | Des sections, des pages, des panneaux | Onglets, menu, bouton retour, adresses web, liens directs |
| **Données** | "Charge cette liste" | Attente, erreurs, copie hors ligne, nouvel essai |
| **Stockage** | "Garde ceci" | Fichiers, base de données, coffre pour les secrets |
| **Appareil** | "Prends une photo" | Permissions, caméra, position, notifications, paiements |
| **Style** | Des réglages courts, comme `.p(4)`, et un thème | Mode sombre, grande taille de texte, Liquid Glass sur iPhone |
| **Mouvement** | "Cette page s'ouvre" | Transitions, gestes, défilement, clavier |
| **Langues et accès** | Tes textes traduits | Pluriels, sens de lecture, lecteurs d'écran |
| **Tests** | "Touche ce bouton, attends ce texte" | Un essai rapide sans ouvrir de téléphone |
| **Publication** | Une commande | Icônes, signature, envoi aux stores et au site |
| **Extensions** | Un paquet Rust ordinaire | Le lien avec Swift, Kotlin ou JavaScript quand il en faut |

Toutes ces pièces sortent ensemble, avec le même numéro de version. Une mise à jour change donc une seule ligne.

## 4. À quoi ressemble une app

Une app de recettes complète, avec une liste chargée depuis un serveur, une recherche, une photo et trois sections.

```rust
#[page("/recettes")]
fn recipes() -> impl View {
    let recipes = query(api::recipes).keep_offline();

    screen("Recettes")
        .search("Chercher une recette")
        .action(icon("camera"), || {
            camera::take(send(api::add_photo).refreshes(api::recipes))
        })
        .content(list(recipes, |r: Recipe| {
            row((image(r.photo), text(r.name))).opens(detail(r.id))
        }))
}

#[page("/recettes/{id}")]
fn detail(id: u64) -> impl View {
    let recipe = query((api::recipe, id)).keep_offline();

    screen("Recette").content(recipe.show(|r: Recipe| text(r.name)))
}

fn app() -> impl View {
    sections((
        section("Recettes", icon("book"), recipes()),
        section("Courses", icon("cart"), shopping()),
        section("Profil", icon("person"), profile()),
    ))
    .theme(Theme::accent(ORANGE))
}
```

- **`query`** charge les données. `keep_offline` en garde une copie, pour que l'app marche sans réseau.
- **`send`** envoie quelque chose au serveur, et `refreshes` indique les données à recharger ensuite.
- **`screen`** décrit un écran. Le système place le titre, la recherche et le bouton photo à l'endroit habituel.
- **`#[page]`** donne une adresse à une page. `{id}` est la partie qui change.
- **`opens`** ouvre une page, avec la bonne transition et le bon geste de retour.
- **`sections`** donne la structure de l'app entière.
- **`theme`** s'applique partout, en mode clair et en mode sombre.

### Les adresses des pages

Chaque page a une adresse, sur le web comme sur téléphone. Elle sert à partager un lien, à ouvrir la bonne page depuis une notification et à revenir au même endroit quand le système a fermé l'app.

- **Les pages sont trouvées automatiquement.** Il n'y a pas de liste à tenir à jour.
- **Le dev range ses fichiers comme il veut.** Déplacer ou renommer un fichier ne change pas les adresses.
- **Rust vérifie les liens avant le lancement.** Un `id` oublié ou une page inexistante empêche de construire l'app.
- **Le bouton retour suit l'adresse.** Un lien vers `/recettes/42` ramène à `/recettes`.
- **`kit publish` relie le site et l'app**, pour qu'un lien ouvre l'app quand elle est installée.

### Les données

`query` affiche un écran de base pour l'attente, l'erreur, la liste vide et le mode hors ligne. Le dev a trois niveaux de contrôle.

| Besoin | Ce que le dev écrit |
|---|---|
| Cacher un écran de base | `.loading(none())` |
| Le remplacer sur un écran | `.error(my_error)` |
| Le remplacer dans toute l'app | `.states(States::new().loading(my_loader))` |

Pour tout gérer lui-même, il lit directement l'état des données. Aucun écran de base n'est alors affiché.

```rust
screen("Recettes").content(move || match recipes.state() {
    Loading => my_loader().any(),
    Failed(error) => my_error(error).any(),
    Ready(recipes) => my_page(recipes).any(),
})
```

`move ||` permet au moteur de relire l'état à chaque changement. `any` permet de renvoyer des écrans de types différents.

Après un envoi, tous les écrans qui utilisent les données modifiées se rechargent.

```rust
send(api::add_recipe).refreshes(api::recipes)
```

- **Deux écrans qui utilisent les mêmes données** partagent un seul chargement.
- **Sans réseau**, l'app lit les copies gardées par `keep_offline`. Un envoi affiche une erreur et propose de réessayer.

## 5. Le style

Les réglages sont courts comme avec Tailwind, mais ce sont des méthodes Rust. Il n'y a aucune chaîne de texte à retenir.

```rust
const CARD: Style = style().p(4).rounded(Lg).bg(Surface).shadow(Sm);

fn recipe_card(r: Recipe) -> impl View {
    row((
        image(r.photo).size(16).rounded(Md),
        col((
            text(r.name).semibold().truncate(),
            text(r.time).small().color(Muted),
        ))
        .gap(1),
    ))
    .gap(3)
    .style(CARD)
    .hover(style().shadow(Lg))
    .when(r.favorite, style().border(2, Accent))
}
```

| Règle | Ce que ça veut dire |
|---|---|
| **Un cran vaut 4 points** | `p(4)` donne 16 points d'espace, comme avec Tailwind |
| **Une couleur connaît son mode sombre** | Les couleurs du thème ont déjà les deux versions. `dark` règle celle d'une couleur créée par l'app |
| **Un style se réutilise** | `CARD` est une constante, partagée par toute l'app |
| **Une condition s'écrit avec** `when` | Le style change quand la valeur change |
| **Un réglage existe seulement là où il a un sens** | `gap` marche sur `row` et `col`, et Rust le refuse sur un texte |
| **Pas de** `div` | On écrit `row`, `col`, `text` ou `image` |
| **Le natif d'abord** | Un bouton garde la forme du système tant que tu ne le styles pas. Ses couleurs viennent du thème |

Rust signale les erreurs avant de lancer l'app. Si tu écris `rouded`, il propose `rounded`.

### Le look de départ

Une app a les mêmes couleurs sur iPhone, Android et web dès le premier lancement. Les formes restent celles de chaque système.

| Fixé par le thème commun | Laissé au système |
|---|---|
| Couleur d'accent, pour l'action principale et l'élément choisi | Forme des boutons, des barres et des interrupteurs |
| Fonds et séparateurs | Verre sur iPhone, ombres |
| Couleurs des textes | Police et taille des textes |
| Versions claire et sombre de chaque couleur | Gestes et animations |

- **L'app change le thème** à un seul endroit, et les trois systèmes suivent.
- **Le texte posé sur l'accent** passe en blanc ou en noir, selon ce qui se lit le mieux.
- **Sur Android**, les couleurs du thème remplacent celles tirées du fond d'écran.
- **Sur le web**, le thème habille les vrais boutons et champs du navigateur. Le clavier et les lecteurs d'écran continuent de fonctionner.
- **L'accent par défaut est bleu**, `0x2563EB` en mode clair et `0x60A5FA` en mode sombre.

### Les couleurs du thème

| Nom | Sert à |
|---|---|
| `Accent` | Action principale, élément choisi |
| `Background` | Fond de l'écran |
| `Surface` | Cartes et barres |
| `Foreground` | Texte principal |
| `Muted` | Texte secondaire |
| `Border` | Séparateurs et contours |
| `Danger` | Supprimer, erreurs |

Changer le thème change toute l'app. Pour une couleur spéciale, l'app crée une constante.

```rust
const PROMO: Color = Color::hex(0x7C3AED).dark(0xA78BFA);
```

### Les grands écrans

**Le menu s'adapte tout seul.** Sur iPhone, iPad et Android, le système choisit entre une barre et un menu latéral. Sur le web, c'est notre thème qui le fait.

**Le dev règle le reste par taille**, comme avec Tailwind. Le style de base vaut pour le téléphone, et chaque taille ajoute ses changements.

```rust
col((photo, infos)).p(4).md(style().row().p(8))
```

| Réglage | À partir de |
|---|---|
| `sm` | 640 |
| `md` | 768 |
| `lg` | 1024 |
| `xl` | 1280 |

- **La taille est celle de la fenêtre.** Une petite fenêtre sur un ordinateur a le format téléphone.
- **`split`** affiche une liste et la page ouverte côte à côte. Le dev l'active s'il le veut.

## 6. Un code, chaque système à sa façon

| Système | Construit avec | Quand | Ce qui reste à prouver |
|---|---|---|---|
| **iPhone** | UIKit, piloté par Rust | Version 1 | Rien de bloquant connu |
| **Android** | Jetpack Compose, avec un petit programme en Kotlin | Version 1 | La vitesse du lien entre Rust et Kotlin |
| **Web** | De vrais éléments HTML, créés par Rust dans le navigateur | Version 1 | Le poids de la page au premier chargement |
| **Mac, Windows, Linux** | AppKit, WinUI 3 et GTK 4 | Bien plus tard | À revoir le moment venu |

- **Sur Android,** Google met désormais [Compose en premier](https://developer.android.com/blog/posts/android-ui-development-is-compose-first), et Compose se pilote depuis Kotlin. Rust lui envoie donc des ordres.
- **Sur le web,** Rust est traduit en WebAssembly, un format que les navigateurs savent lire. Un serveur prépare la première page en HTML, pour qu'elle s'affiche vite et soit lue par Google.

### La première page du site

Le serveur utilise le même code que l'app. À chaque visite, il se passe ceci.

1. Le serveur charge les données et prépare la page en HTML.
2. Le navigateur l'affiche tout de suite, et ses liens marchent.
3. Le moteur arrive et rend les boutons actifs, sans recharger les données déjà reçues.
4. Les pages suivantes s'ouvrent directement dans le navigateur.

- **Une page personnelle** est préparée pour une seule personne, et n'est jamais gardée pour une autre.
- **Les apps iPhone et Android** n'ont pas besoin de ce serveur pour afficher leurs écrans.

### Les versions minimales

| Système | Minimum | Pourquoi |
|---|---|---|
| **iPhone** | iOS 26 | L'effet de verre d'Apple est présent partout |
| **Android** | Android 10 | Le mode sombre du système existe depuis cette version |
| **Web** | Les fonctions [Baseline](https://web.dev/baseline) disponibles depuis au moins 30 mois | Elles marchent dans Chrome, Edge, Firefox et Safari |

Une app peut demander une version plus récente, mais pas plus ancienne.

## 7. Le moteur

```text
Ton app en Rust       écrans, données, actions
       |
Coeur commun          valeurs surveillées, navigation, données
       |
Liste d'ordres        "mets ce texte", "ouvre cette page"
       |
   +---+--------+-----------+
   |            |           |
iPhone       Android       Web
UIKit        Compose       HTML
Taffy        FlexBox       Navigateur      calcul des positions
```

- **Les valeurs surveillées** préviennent seulement ce qui les utilise. Changer un titre ne refait pas la page.
- **La liste d'ordres** est la même pour tous. Les ordinateurs pourront s'ajouter plus tard sans changer ton app.
- **Le travail lourd** (réseau, fichiers, calculs) se fait à côté, pour que l'écran reste fluide.
- **Une porte de sortie** donne accès au vrai composant du système quand un détail manque.

### Mettre à jour l'écran

Une fonction d'écran tourne une seule fois. Ensuite, le moteur modifie seulement ce qui utilise la valeur qui a changé.

```rust
fn counter() -> impl View {
    let count = state(0);

    col((
        text("Portions"),
        text(move || format!("{} personnes", count.get())),
        button("Ajouter", move || count.update(|n| *n += 1)),
    ))
}
```

- **`state(0)`** crée une valeur surveillée, qui commence à 0.
- **`move ||`** crée une petite fonction que le moteur relance quand la valeur change.
- **Sans `move ||`**, le texte est calculé une fois et reste figé. Un message d'alerte le signale pendant le développement.
- **Dans une liste**, seule la ligne dont les données ont changé est refaite.

### Calculer les positions

L'app dit seulement `row`, `col`, `gap` et les tailles voulues. Chaque système calcule la place finale avec les règles flexbox, les règles de placement du web.

| Système | Qui calcule |
|---|---|
| **iPhone** | Taffy |
| **Android** | `FlexBox` de Compose, stable depuis la version 1.13 |
| **Web** | Le navigateur |

- **Les valeurs par défaut** sont fixées par le framework, pour être les mêmes partout.
- **Si `FlexBox` ne convient pas**, Taffy peut le remplacer sur Android sans changer les apps.

### Afficher une longue liste

Le moteur crée une ligne quand la liste du système la demande.

| Système | Liste utilisée |
|---|---|
| **iPhone** | `UICollectionView` |
| **Android** | `LazyColumn` |
| **Web** | Pas de liste système. Les lignes sont ajoutées par paquets, et le navigateur évite de dessiner celles qui sont cachées |

- **Chaque ligne a un identifiant**, comme `id` pour une recette. L'app l'indique une seule fois.
- **Le code d'une ligne tourne au même endroit que l'affichage**, pour répondre tout de suite.

### Ce qu'on écrit et ce qu'on utilise

Le moteur, la syntaxe, le thème et les outils sont écrits par nous. Le réseau, la photo, les notifications et les secrets passent par les outils déjà présents dans chaque système. Pour le reste, on réutilise des briques connues.

| Brique | Rôle | Licence |
|---|---|---|
| [`objc2`](https://github.com/madsmtm/objc2) | Parler aux composants d'Apple | MIT |
| [`jni`](https://github.com/jni-rs/jni-rs) | Parler à Kotlin sur Android | MIT ou Apache 2.0 |
| [`web-sys`](https://wasm-bindgen.github.io/wasm-bindgen/web-sys/index.html) | Parler au navigateur | MIT ou Apache 2.0 |
| [Taffy](https://github.com/DioxusLabs/taffy) | Calculer la place de chaque élément sur iPhone | MIT |
| [`serde`](https://github.com/serde-rs/serde) | Lire les réponses d'un serveur | MIT ou Apache 2.0 |
| [SQLite](https://www.sqlite.org/) | Base de données, chargée sur le web seulement si l'app en a besoin | Domaine public |

Une nouvelle brique est acceptée si elle respecte trois règles.

1. Elle ne touche pas à ce qui rend le framework unique.
2. Elle est libre, très utilisée et encore entretenue.
3. Elle reste cachée derrière notre code, pour pouvoir la remplacer sans changer les apps.

## 8. Les outils

Le nom `kit` est provisoire.

| Commande | Résultat |
|---|---|
| `kit new recettes` | Une app prête à lancer |
| `kit run` | L'app ouverte sur iPhone, Android ou dans le navigateur, puis relancée à chaque changement |
| `kit test` | Les tests de l'app |
| `kit check` | Ce qui manque avant de publier, comme une icône ou une permission |
| `kit publish` | L'app signée et envoyée aux stores, et le site mis en ligne avec son serveur |

Pour l'instant, chaque changement reconstruit l'app. C'est plus simple et plus sûr. Voir ses changements sans relancer l'app pourra venir plus tard.

## 9. Publier et corriger une app

On fait comme Swift. Chaque changement de code passe par le store, et `kit publish` s'occupe de l'envoi.

Les textes, les images et les réglages peuvent venir de ton serveur. Sur le web, un correctif est visible dès que le site est mis à jour.

## 10. Les détails natifs

Ils sont pris en charge par le framework. L'app n'a rien à régler.

| Détail | Géré par |
|---|---|
| Défilement, rebond, longues listes | Le composant de liste du système |
| Transitions et geste de retour | La navigation du système |
| Clavier, saisie, correction | Le champ de texte et le repère du clavier du système |
| Verre, ombres, mode sombre | Les matières du système |
| Adresses, retour du navigateur, liens | L'historique du navigateur |
| Lecteur d'écran, grande taille de texte | Les réglages d'accès du système |

## 11. Comparé aux autres

| Outil | Vrais composants | Tout en Rust | iPhone, Android et web | Boîte complète | Prêt aujourd'hui |
|---|---|---|---|---|---|
| **Notre design** | Prévu | Prévu | Prévu en version 1 | Prévu | Non, rien n'est construit |
| **Expo** | Oui | Non, TypeScript | Oui | Oui | Oui |
| **Prism** | Oui | Oui | Oui, le web tourne sur un serveur | Oui | Non, très jeune |
| **Flutter** | Non, il dessine tout | Non, Dart | Oui | Oui | Oui |
| **WaterUI** | iPhone, mais dessiné sur Android et le web | Oui | Oui | En partie | Non, avant la version 1.0 |
| **Exact** | iPhone et web surtout | En partie | Android à l'essai | En partie | Non, préversion |
| **Rune** | Non, il dessine tout | Oui | iPhone en cours | Pas vérifié | Non, préversion |
| **NitroUI** | Oui | Non, TypeScript | Pas de web | En partie | Non, sorti en décembre |
| **Tauri** | Non, une page web | En partie | Oui, avec une interface web | Oui | Surtout sur ordinateur |
| **Swift** | Oui | Non | iPhone surtout | Oui | Oui |

### Le vrai rival est maintenant Expo

Expo vise les trois mêmes systèmes, et il est prêt.

| Point | Expo | Notre design |
|---|---|---|
| **Langage** | TypeScript, simple à apprendre | Rust, plus strict et compilé |
| **Style** | Tailwind possible avec une extension, dans une chaîne de texte | Des méthodes vérifiées avant le lancement |
| **Structure** | Tu choisis chaque composant | Tu dis "sections", chaque système choisit |
| **Pièces** | Un socle et beaucoup d'extensions | Onze pièces, un seul numéro de version |
| **Voir ses changements** | En direct, bien meilleur | L'app est relancée |
| **Correctifs** | Sans passer par le store | Par le store |
| **Maturité** | Des années d'avance | Tout est à construire |

## 12. Le prix à payer

- **Rien n'est construit.** C'est un plan.
- **Partir de zéro est un énorme chantier.** Trois systèmes et onze pièces demandent un ordre strict.
- **Expo et Flutter ont des années d'avance**, avec des milliers d'extensions et de réponses en ligne.
- **Rust est plus dur à apprendre** que TypeScript ou Dart.
- **L'app est relancée à chaque changement**, et chaque correctif mobile passe par le store.
- **Le site a besoin d'un serveur**, à payer et à surveiller.
- **Deux points restent à prouver**, la vitesse du lien avec Android et le poids de la page web.

## 13. Les étapes

1. **Le premier écran.** Un titre, une liste et un bouton, affichés par notre moteur sur iPhone, Android et web.
2. **Le coeur.** Écrans, style, navigation, données, liste d'ordres et première page préparée par le serveur.
3. **L'app témoin.** Les recettes avec notre framework, à côté de la même app faite avec Expo.
4. **Les outils.** Lancer, tester et publier.
5. **La version 1.** Appareil, langues, accès, et une vraie app publiée sur les trois systèmes.
6. **Bien plus tard.** Mac, Windows, Linux, et les changements sans relancer l'app.

L'étape 1 est la plus importante. Elle dit très tôt si le même code marche vraiment sur les trois systèmes.

## 14. Comment savoir si c'est réussi

| Test avec l'app témoin | Objectif |
|---|---|
| Écrire l'app | Un seul code pour les trois systèmes |
| L'utiliser | Les gens ne devinent pas laquelle est en Rust |
| L'ouvrir et faire défiler | Au moins aussi rapide que la version Expo |
| Ouvrir le site | Affiché vite, même avec un réseau moyen |
| Peser le site | Pas plus lourd que la version Expo |
| Couper le réseau | L'app reste utilisable |
| Mettre à jour le framework | Une seule ligne à changer |

## 15. Ce qui n'est pas vérifié

- Les exemples de code respectent les règles de Rust, vérifiés avec des composants vides. Rien ne s'affiche encore.
- Les concurrents ont été étudiés en lisant leur code et leur documentation, sans les lancer.
- La taille des apps, le poids du site et la vitesse de compilation restent à mesurer.
- `FlexBox` sur Android et une liste de 10 000 lignes restent à tester à l'étape 1.
- La découverte automatique des pages a été testée sur Mac seulement.
- Le passage de la page préparée par le serveur au moteur du navigateur reste à tester à l'étape 2.
- `gap` et `row` passent aussi par `style()`. Il reste à trouver comment Rust peut les refuser sur un texte dans ce cas.

## 16. Ce qui peut attendre

| Sujet | À décider avant |
|---|---|
| Jeu d'icônes sur Android et le web | L'étape 2 |
| Forme exacte de la porte de sortie | L'étape 2 |
| Hébergeur du site proposé par `kit publish` | L'étape 4 |
| Pages préparées une seule fois à la publication, au choix page par page | Après la version 1 |
| Rust traduit en JavaScript à la place de WebAssembly, si un outil devient solide | Après la version 1 |
| Écrire les fonctions du serveur dans le même projet que l'app | Après la version 1 |
| Nom définitif et licence | La première publication |
