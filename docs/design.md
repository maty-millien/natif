# Design du framework natif en Rust

Version 6, 29 décembre 2026.

## 1. La promesse

**Une seule boîte à outils en Rust pour faire toute l'app, du premier bouton à la publication.**

Tu écris ton app une fois. Elle a l'air chez elle sur iPhone, sur Android et sur le web.

### Ce qui est décidé

| Sujet | Décision |
|---|---|
| **Systèmes en premier** | iPhone, Android et web |
| **Ordinateurs** | Mac, Windows et Linux, bien plus tard |
| **Langage** | Rust partout |
| **Moteur** | Écrit par nous, en partant de zéro |
| **Style** | Des réglages courts comme Tailwind, en vraies méthodes Rust |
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
fn recipes() -> impl View {
    let recipes = query(api::recipes).keep_offline();

    screen("Recettes")
        .search("Chercher une recette")
        .action(icon("camera"), || camera::take(api::add_photo))
        .content(list(recipes, |r: Recipe| {
            row((image(r.photo), text(r.name))).opens(move || detail(r.id))
        }))
}

fn app() -> impl View {
    sections((
        section("Recettes", icon("book"), recipes),
        section("Courses", icon("cart"), shopping),
        section("Profil", icon("person"), profile),
    ))
    .theme(Theme::accent(ORANGE))
}
```

- **`query`** charge les données. `keep_offline` en garde une copie, pour que l'app marche sans réseau.
- **`screen`** décrit un écran. Le système place le titre, la recherche et le bouton photo à l'endroit habituel.
- **`opens`** ouvre une page, avec la bonne transition et le bon geste de retour.
- **`sections`** donne la structure de l'app entière.
- **`theme`** s'applique partout, en mode clair et en mode sombre.

## 5. Le style

Les réglages sont courts comme avec Tailwind, mais ce sont des méthodes Rust. Il n'y a aucune chaîne de texte à retenir.

```rust
const ACCENT: Color = Color::hex(0xE85D04);
const SURFACE: Color = Color::hex(0xFFFFFF).dark(0x1C1C1E);
const MUTED: Color = Color::hex(0x6B7280).dark(0x9CA3AF);

const CARD: Style = style().p(4).rounded(Lg).bg(SURFACE).shadow(Sm);

fn recipe_card(r: Recipe) -> impl View {
    row((
        image(r.photo).size(16).rounded(Md),
        col((
            text(r.name).semibold().truncate(),
            text(r.time).small().color(MUTED),
        ))
        .gap(1),
    ))
    .gap(3)
    .style(CARD)
    .hover(style().shadow(Lg))
    .when(r.favorite, style().border(2, ACCENT))
}
```

| Règle | Ce que ça veut dire |
|---|---|
| **Un cran vaut 4 points** | `p(4)` donne 16 points d'espace, comme avec Tailwind |
| **Une couleur connaît son mode sombre** | `dark` se règle une fois, là où la couleur est créée |
| **Un style se réutilise** | `CARD` est une constante, partagée par toute l'app |
| **Une condition s'écrit avec** `when` | Le style change quand la valeur change |
| **Un réglage existe seulement là où il a un sens** | `gap` marche sur `row` et `col`, et Rust le refuse sur un texte |
| **Pas de** `div` | On écrit `row`, `col`, `text` ou `image` |
| **Le natif d'abord** | Un bouton garde le look du système tant que tu ne le styles pas |

Rust signale les erreurs avant de lancer l'app. Si tu écris `rouded`, il propose `rounded`.

## 6. Un code, chaque système à sa façon

| Système | Construit avec | Quand | Ce qui reste à prouver |
|---|---|---|---|
| **iPhone** | UIKit, piloté par Rust | Version 1 | Rien de bloquant connu |
| **Android** | Jetpack Compose, avec un petit programme en Kotlin | Version 1 | La vitesse du lien entre Rust et Kotlin |
| **Web** | De vrais éléments HTML, créés par Rust dans le navigateur | Version 1 | Le poids de la page au premier chargement |
| **Mac, Windows, Linux** | AppKit, WinUI 3 et GTK 4 | Bien plus tard | À revoir le moment venu |

- **Sur Android,** Google met désormais [Compose en premier](https://developer.android.com/blog/posts/android-ui-development-is-compose-first), et Compose se pilote depuis Kotlin. Rust lui envoie donc des ordres.
- **Sur le web,** Rust est traduit en WebAssembly, un format que les navigateurs savent lire. La première page peut être préparée d'avance en HTML, pour s'afficher vite et être lue par Google.

## 7. Le moteur

```text
Ton app en Rust       écrans, données, actions
       |
Coeur commun          valeurs surveillées, mise en page, navigation, données
       |
Liste d'ordres        "ajoute cette ligne", "ouvre cette page"
       |
   +---+--------+-----------+
   |            |           |
iPhone       Android       Web
UIKit        Compose       HTML
```

- **Les valeurs surveillées** préviennent seulement ce qui les utilise. Changer un titre ne refait pas la page.
- **La liste d'ordres** est la même pour tous. Les ordinateurs pourront s'ajouter plus tard sans changer ton app.
- **Le travail lourd** (réseau, fichiers, calculs) se fait à côté, pour que l'écran reste fluide.
- **Une porte de sortie** donne accès au vrai composant du système quand un détail manque.

### Ce qu'on écrit et ce qu'on utilise

Le moteur, la syntaxe et les outils sont écrits par nous. On garde deux briques de base très répandues en Rust.

| Brique | Rôle | Licence |
|---|---|---|
| [`objc2`](https://github.com/madsmtm/objc2) | Parler aux composants d'Apple | MIT |
| [Taffy](https://github.com/DioxusLabs/taffy) | Calculer la place de chaque élément | MIT |

## 8. Les outils

Le nom `kit` est provisoire.

| Commande | Résultat |
|---|---|
| `kit new recettes` | Une app prête à lancer |
| `kit run` | L'app ouverte sur iPhone, Android ou dans le navigateur, puis relancée à chaque changement |
| `kit test` | Les tests de l'app |
| `kit check` | Ce qui manque avant de publier, comme une icône ou une permission |
| `kit publish` | L'app signée et envoyée aux stores, et le site mis en ligne |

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
- **Deux points restent à prouver**, la vitesse du lien avec Android et le poids de la page web.

## 13. Les étapes

1. **Le premier écran.** Un titre, une liste et un bouton, affichés par notre moteur sur iPhone, Android et web.
2. **Le coeur.** Écrans, style, navigation, données et liste d'ordres.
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
| Couper le réseau | L'app reste utilisable |
| Mettre à jour le framework | Une seule ligne à changer |

## 15. Ce qui n'est pas vérifié

- Les deux exemples de code respectent les règles de Rust, vérifiés avec des composants vides. Rien ne s'affiche encore.
- Les concurrents ont été étudiés en lisant leur code et leur documentation, sans les lancer.
- La taille des apps, le poids du site et la vitesse de compilation restent à mesurer.
