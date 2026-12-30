//! What only one of them says, and a few words about each.

use super::{About, Lang};
use crate::cast::Cast;

type Lines = &'static [[&'static str; 4]];

/// The lines about this that are only this character's.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn own(cast: Cast, about: About) -> Lines {
    use About as A;
    match (cast, about) {
        (Cast::Shark, A::Bored) => &[
            [
                "I could eat a folder.",
                "Me comería una carpeta.",
                "Je mangerais bien un dossier.",
                "Eu comeria uma pasta.",
            ],
            [
                "I'm not lazy. I'm saving energy.",
                "No es pereza. Es ahorro de energía.",
                "Je ne suis pas paresseuse. J'économise.",
                "Não é preguiça. É economia de energia.",
            ],
        ],
        (Cast::Shark, A::Petted) => &[[
            "Mind the hairband.",
            "Cuidado con la diadema.",
            "Attention au serre-tête.",
            "Cuidado com a tiara.",
        ]],
        (Cast::Shark, A::PettedTooMuch) => &[[
            "I bite, you know.",
            "Sabes que muerdo, ¿no?",
            "Je mords, tu sais.",
            "Você sabe que eu mordo, né?",
        ]],
        (Cast::Shark, A::Thrown) => &[[
            "Sharks don't fly!",
            "¡Los tiburones no vuelan!",
            "Les requins ne volent pas !",
            "Tubarões não voam!",
        ]],
        (Cast::Shark, A::Raining) => &[[
            "It's raining. Finally, my weather.",
            "Está lloviendo. Por fin, mi clima.",
            "Il pleut. Enfin un temps pour moi.",
            "Está chovendo. Enfim, meu clima.",
        ]],
        (Cast::Shark, A::Hiding) => &[[
            "Only the fin shows…",
            "Solo se me ve la aleta…",
            "On ne voit que mon aileron…",
            "Só dá para ver a barbatana…",
        ]],
        (Cast::Nila, A::Bored) => &[
            [
                "The night is young. So is this playlist.",
                "La noche es joven. La lista también.",
                "La nuit est jeune. La playlist aussi.",
                "A noite é jovem. A playlist também.",
            ],
            [
                "Your keyboard has good rhythm.",
                "Tu teclado tiene buen ritmo.",
                "Ton clavier a du rythme.",
                "Seu teclado tem bom ritmo.",
            ],
            [
                "The jacket is my size. Almost.",
                "La chaqueta es de mi talla. Casi.",
                "La veste est à ma taille. Presque.",
                "A jaqueta é do meu tamanho. Quase.",
            ],
        ],
        (Cast::Nila, A::Music) => &[[
            "Leave the mix to me.",
            "Déjame la mezcla a mí.",
            "Laisse-moi le mix.",
            "Deixa a mixagem comigo.",
        ]],
        (Cast::Nila, A::Late) => &[[
            "My shift starts now.",
            "Mi turno empieza ahora.",
            "Mon service commence.",
            "Meu turno começa agora.",
        ]],
        (Cast::Nila, A::Hiding) => &[[
            "Secret set…",
            "Sesión secreta…",
            "Set secret…",
            "Set secreto…",
        ]],
        (Cast::Miga, A::Bored) => &[
            [
                "Something is in the oven. Guess what.",
                "Hay algo en el horno. Adivina.",
                "Il y a un truc au four. Devine.",
                "Tem algo no forno. Adivinha.",
            ],
            [
                "Who ate the cookies? Not me.",
                "¿Quién se comió las galletas? Yo no.",
                "Qui a mangé les biscuits ? Pas moi.",
                "Quem comeu os biscoitos? Eu não.",
            ],
            [
                "Dough needs rest. So do you.",
                "La masa necesita reposo. Tú también.",
                "La pâte se repose. Toi aussi.",
                "A massa descansa. Você também.",
            ],
        ],
        (Cast::Miga, A::Morning) => &[[
            "Good morning! Fresh bread!",
            "¡Buenos días! ¡Pan recién hecho!",
            "Bonjour ! Pain tout frais !",
            "Bom dia! Pão fresquinho!",
        ]],
        (Cast::Miga, A::Eaten) => &[[
            "It needs salt.",
            "Le falta sal.",
            "Il manque du sel.",
            "Falta sal.",
        ]],
        (Cast::Miga, A::Hiding) => &[[
            "I'm stealing a cookie…",
            "Me robo una galleta…",
            "Je vole un biscuit…",
            "Roubando um biscoito…",
        ]],
        (Cast::Miku, A::Bored) => &[
            [
                "The next song is for you.",
                "La próxima canción es para ti.",
                "La prochaine chanson est pour toi.",
                "A próxima música é para você.",
            ],
            [
                "Your keyboard has good rhythm.",
                "Tu teclado tiene buen ritmo.",
                "Ton clavier a du rythme.",
                "Seu teclado tem bom ritmo.",
            ],
            [
                "The leek is not a weapon. I think.",
                "El cebollín no es un arma. Creo.",
                "Le poireau n'est pas une arme. Je crois.",
                "A cebolinha não é uma arma. Eu acho.",
            ],
        ],
        (Cast::Miku, A::Music) => &[[
            "I know this one! One, two, three…",
            "¡Esta me la sé! Un, dos, tres…",
            "Je la connais ! Un, deux, trois…",
            "Essa eu sei! Um, dois, três…",
        ]],
        (Cast::Miku, A::Petted) => &[[
            "Careful with the pigtails!",
            "¡Cuidado con las coletas!",
            "Attention aux couettes !",
            "Cuidado com as maria-chiquinhas!",
        ]],
        (Cast::Miku, A::Hiding) => &[[
            "Backstage…",
            "Estoy tras bambalinas…",
            "En coulisses…",
            "Nos bastidores…",
        ]],
        (Cast::Teto, A::Bored) => &[
            [
                "This bread is mine. You can smell it.",
                "Este pan es mío. Puedes olerlo.",
                "Ce pain est à moi. Tu peux le sentir.",
                "Este pão é meu. Pode cheirar.",
            ],
            [
                "They are drills. They don't drill.",
                "Son taladros, pero no taladran.",
                "Ce sont des vrilles. Sans danger.",
                "São brocas, mas não furam.",
            ],
            [
                "My sleeves are the right size.",
                "Las mangas me quedan bien así.",
                "Mes manches sont à la bonne taille.",
                "As mangas são do tamanho certo.",
            ],
        ],
        (Cast::Teto, A::Eaten) => &[[
            "Good, but it isn't bread.",
            "Rico, pero no es pan.",
            "Bon, mais ce n'est pas du pain.",
            "Gostoso, mas não é pão.",
        ]],
        (Cast::Teto | Cast::Gordita, A::Music) => &[[
            "Shall we sing together?",
            "¿Cantamos a dúo?",
            "On chante en duo ?",
            "Vamos cantar juntos?",
        ]],
        (Cast::Teto, A::Hiding) => &[[
            "I'm eating my bread in peace…",
            "Me como el pan en paz…",
            "Je mange mon pain tranquille…",
            "Comendo meu pão em paz…",
        ]],
        (Cast::Gordita, A::Bored) => &[
            [
                "One more baguette and I stop.",
                "Una baguette más y paro.",
                "Encore une baguette et j'arrête.",
                "Mais uma baguete e eu paro.",
            ],
            [
                "I'm not round. The screen is narrow.",
                "No estoy redonda. La pantalla es angosta.",
                "Je ne suis pas ronde. L'écran est étroit.",
                "Não estou redonda. A tela é estreita.",
            ],
            [
                "This is all bread. And I regret nothing.",
                "Esto es puro pan. Y no me arrepiento.",
                "Tout ça, c'est du pain. Aucun regret.",
                "Isto é puro pão. E não me arrependo.",
            ],
        ],
        (Cast::Gordita, A::Petted) => &[[
            "The belly too, please.",
            "La pancita también, por favor.",
            "Le ventre aussi, s'il te plaît.",
            "A barriguinha também, por favor.",
        ]],
        (Cast::Gordita, A::Eaten) => &[[
            "Is there dessert?",
            "¿Hay postre?",
            "Il y a un dessert ?",
            "Tem sobremesa?",
        ]],
        (Cast::Gordita, A::Hiding) => &[[
            "I don't fit…",
            "No quepo…",
            "Je ne rentre pas…",
            "Eu não caibo…",
        ]],
        (Cast::Hachune, A::Bored) => &[
            ["Leek!", "¡Puerro!", "Poireau !", "Alho-poró!"],
            [
                "Up, down, up, down…",
                "Arriba, abajo, arriba, abajo…",
                "En haut, en bas, en haut…",
                "Cima, baixo, cima, baixo…",
            ],
            [
                "I haven't blinked since 2007.",
                "No parpadeo desde 2007.",
                "Je n'ai pas cligné depuis 2007.",
                "Não pisco desde 2007.",
            ],
        ],
        (Cast::Hachune, A::Music) => &[[
            "Faster! Faster!",
            "¡Más rápido! ¡Más rápido!",
            "Plus vite ! Plus vite !",
            "Mais rápido! Mais rápido!",
        ]],
        _ => &[],
    }
}

/// Its name, and a line about it for the panel.
#[must_use]
pub fn about(cast: Cast, lang: Lang) -> (&'static str, &'static str) {
    let (name, all): (_, [&str; 4]) = match cast {
        Cast::Shark => ("Shark", [""; 4]),
        Cast::Nila => (
            "Nila",
            [
                "Plays records at night. The jacket never comes off.",
                "Pone discos de noche. Nunca se quita la chaqueta.",
                "Passe des disques la nuit. Ne quitte jamais sa veste.",
                "Toca discos à noite. Nunca tira a jaqueta.",
            ],
        ),
        Cast::Miga => (
            "Miga",
            [
                "Bakes, and is up to something. Always in her apron.",
                "Hornea y trama algo. Siempre con su delantal.",
                "Fait du pain et mijote un coup. Toujours en tablier.",
                "Faz pães e apronta. Sempre de avental.",
            ],
        ),
        Cast::Miku | Cast::Hachune => (
            "Miku",
            [
                "Sings with whatever you play. Never without her leek.",
                "Canta con lo que pongas. Nunca suelta el puerro.",
                "Chante sur ce que tu mets. Jamais sans son poireau.",
                "Canta com o que você tocar. Nunca larga o alho-poró.",
            ],
        ),
        Cast::Teto | Cast::Gordita => (
            "Teto",
            [
                "Two drills, one baguette and no patience.",
                "Dos taladros, una baguette y nada de paciencia.",
                "Deux vrilles, une baguette et aucune patience.",
                "Duas brocas, uma baguete e nenhuma paciência.",
            ],
        ),
    };
    (name, all[lang as usize])
}
