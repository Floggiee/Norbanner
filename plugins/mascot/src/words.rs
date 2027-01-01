//! What she says, and the words of her panel, in Norbanner's languages.

mod own;

pub use own::{about, own};

use crate::cast::Cast;

/// English, Spanish, French and Portuguese, in this order in every table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Es,
    Fr,
    Pt,
}

impl Lang {
    /// From a code such as `es` or `pt-BR`.
    #[must_use]
    pub fn of(code: &str) -> Self {
        match code.get(..2).unwrap_or_default() {
            "es" => Self::Es,
            "fr" => Self::Fr,
            "pt" => Self::Pt,
            _ => Self::En,
        }
    }
}

/// What a line of hers is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    Morning,
    Afternoon,
    Evening,
    Night,
    /// Nothing in particular.
    Bored,
    Petted,
    PettedTooMuch,
    Held,
    Thrown,
    Climbed,
    LostGround,
    CameToPointer,
    TookPointer,
    LetPointerGo,
    Eaten,
    Music,
    Weak,
    Raining,
    Cold,
    Late,
    Back,
    Bye,
    /// Has just hidden behind a bar.
    Hidden,
    /// Still there.
    Hiding,
    /// Found, and comes out.
    Found,
    Slipped,
    /// Shows what it can do.
    Shows,
}

impl About {
    pub const ALL: [About; 27] = [
        Self::Morning,
        Self::Afternoon,
        Self::Evening,
        Self::Night,
        Self::Bored,
        Self::Petted,
        Self::PettedTooMuch,
        Self::Held,
        Self::Thrown,
        Self::Climbed,
        Self::LostGround,
        Self::CameToPointer,
        Self::TookPointer,
        Self::LetPointerGo,
        Self::Eaten,
        Self::Music,
        Self::Weak,
        Self::Raining,
        Self::Cold,
        Self::Late,
        Self::Back,
        Self::Bye,
        Self::Hidden,
        Self::Hiding,
        Self::Found,
        Self::Slipped,
        Self::Shows,
    ];

    /// Every line there is about this.
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn lines(self) -> &'static [[&'static str; 4]] {
        match self {
            Self::Morning => &[
                [
                    "Morning… five more minutes?",
                    "Buenos días… ¿cinco minutos más?",
                    "Bonjour… encore cinq minutes ?",
                    "Bom dia… mais cinco minutos?",
                ],
                [
                    "Good morning. Breakfast first.",
                    "Buenos días. Primero el desayuno.",
                    "Bonjour. D'abord le petit-déjeuner.",
                    "Bom dia. Primeiro o café.",
                ],
            ],
            Self::Afternoon => &[
                [
                    "Hi. I'm on my break.",
                    "Hola. Estoy en mi descanso.",
                    "Salut. Je suis en pause.",
                    "Oi. Estou no meu intervalo.",
                ],
                [
                    "Here I am. What are we doing?",
                    "Ya llegué. ¿Qué hacemos?",
                    "Me voilà. On fait quoi ?",
                    "Cheguei. O que vamos fazer?",
                ],
            ],
            Self::Evening => &[
                [
                    "Good evening. Long day?",
                    "Buenas. ¿Día largo?",
                    "Bonsoir. Longue journée ?",
                    "Boa noite. Dia longo?",
                ],
                [
                    "Almost time to rest.",
                    "Ya casi es hora de descansar.",
                    "Bientôt l'heure de se reposer.",
                    "Quase na hora de descansar.",
                ],
            ],
            Self::Night => &[
                [
                    "Still awake? Me too…",
                    "¿Todavía en pie? Yo también…",
                    "Encore debout à cette heure ? Moi aussi…",
                    "Ainda por aqui a esta hora? Eu também…",
                ],
                [
                    "*yawn* Hi…",
                    "*bostezo* Hola…",
                    "*bâille* Salut…",
                    "*bocejo* Oi…",
                ],
            ],
            Self::Bored => &[
                [
                    "Got any sweets?",
                    "¿Tienes algún dulce?",
                    "Tu as des bonbons ?",
                    "Tem algum doce?",
                ],
                [
                    "Nice wallpaper.",
                    "Bonito fondo.",
                    "Joli fond d'écran.",
                    "Belo papel de parede.",
                ],
                [
                    "Drink some water.",
                    "Toma un poco de agua.",
                    "Bois un peu d'eau.",
                    "Beba um pouco de água.",
                ],
                [
                    "Your windows make good benches.",
                    "Tus ventanas son buenas bancas.",
                    "Tes fenêtres font de bons bancs.",
                    "Suas janelas dão bons bancos.",
                ],
                [
                    "Straighten your back.",
                    "Endereza la espalda.",
                    "Redresse le dos.",
                    "Endireite as costas.",
                ],
                [
                    "What are you up to?",
                    "¿Qué haces?",
                    "Tu fais quoi ?",
                    "O que você está fazendo?",
                ],
            ],
            Self::Petted => &[
                ["…don't stop.", "…no pares.", "…continue.", "…não pare."],
                ["Hehe.", "Jeje.", "Héhé.", "Hehe."],
            ],
            Self::PettedTooMuch => &[[
                "Okay, that's enough.",
                "Bueno, ya, ya.",
                "Bon, ça suffit.",
                "Tá bom, já chega.",
            ]],
            Self::Held => &[
                [
                    "Hey! Put me down!",
                    "¡Oye! ¡Bájame!",
                    "Hé ! Pose-moi !",
                    "Ei! Me põe no chão!",
                ],
                [
                    "Where are we going?",
                    "¿A dónde vamos?",
                    "On va où ?",
                    "Aonde vamos?",
                ],
            ],
            Self::Thrown => &[["Ow!", "¡Ay!", "Aïe !", "Ai!"]],
            Self::Climbed => &[
                [
                    "Good view from here.",
                    "Buena vista desde aquí.",
                    "Belle vue d'ici.",
                    "Bela vista daqui.",
                ],
                [
                    "This one's mine now.",
                    "Esta ventana ya es mía.",
                    "Cette fenêtre est à moi.",
                    "Esta janela agora é minha.",
                ],
            ],
            Self::LostGround => &[
                [
                    "I was sitting there!",
                    "¡Yo estaba ahí!",
                    "J'étais là !",
                    "Eu estava aí!",
                ],
                ["Waaah!", "¡Aaah!", "Aaah !", "Aaah!"],
            ],
            Self::CameToPointer => &[
                [
                    "What's that?",
                    "¿Qué es eso?",
                    "C'est quoi ?",
                    "O que é isso?",
                ],
                [
                    "You called?",
                    "¿Me llamabas?",
                    "Tu m'appelles ?",
                    "Me chamou?",
                ],
            ],
            Self::TookPointer => &[
                ["Mine!", "¡Mío!", "À moi !", "Meu!"],
                [
                    "Catch me!",
                    "¡A que no me alcanzas!",
                    "Attrape-moi !",
                    "Me pega!",
                ],
            ],
            Self::LetPointerGo => &[
                [
                    "Here, have it back.",
                    "Ten, te lo devuelvo.",
                    "Tiens, je te le rends.",
                    "Toma, devolvo.",
                ],
                ["Hehehe.", "Jejeje.", "Héhéhé.", "Hehehe."],
            ],
            Self::Eaten => &[
                [
                    "Yum. Crunchy.",
                    "Ñam. Crujiente.",
                    "Miam. Croustillant.",
                    "Nham. Crocante.",
                ],
                [
                    "Relax, the file is still where it was.",
                    "Tranqui, el archivo sigue donde estaba.",
                    "T'inquiète, le fichier est toujours à sa place.",
                    "Calma, o arquivo continua onde estava.",
                ],
            ],
            Self::Music => &[
                [
                    "I like this one.",
                    "Esta me gusta.",
                    "J'aime bien celle-là.",
                    "Gosto desta.",
                ],
                ["Turn it up.", "Súbele.", "Monte le son.", "Aumenta aí."],
            ],
            Self::Weak => &[[
                "Your battery is as low as mine.",
                "Tu batería está como yo: baja.",
                "Ta batterie est comme moi : à plat.",
                "Sua bateria está como eu: no fim.",
            ]],
            Self::Raining => &[[
                "It's raining. Good day to stay in.",
                "Está lloviendo. Día de quedarse.",
                "Il pleut. On reste au chaud.",
                "Está chovendo. Dia de ficar em casa.",
            ]],
            Self::Cold => &[[
                "It's cold. I want a blanket.",
                "Hace frío. Quiero una manta.",
                "Il fait froid. Je veux une couverture.",
                "Está frio. Quero um cobertor.",
            ]],
            Self::Late => &[
                [
                    "It's late. Go to sleep.",
                    "Es tarde. Ve a dormir.",
                    "Il est tard. Va dormir.",
                    "É tarde. Vá dormir.",
                ],
                [
                    "Tomorrow is also a day…",
                    "Mañana también hay día…",
                    "Demain est un autre jour…",
                    "Amanhã também é dia…",
                ],
            ],
            Self::Back => &[
                [
                    "Oh, you're back.",
                    "Ah, ya volviste.",
                    "Ah, te revoilà.",
                    "Ah, você voltou.",
                ],
                [
                    "I wasn't asleep. I was thinking.",
                    "No dormía. Estaba pensando.",
                    "Je ne dormais pas. Je pensais.",
                    "Eu não dormia. Estava pensando.",
                ],
            ],
            Self::Bye => &[["Bye!", "¡Chao!", "Salut !", "Tchau!"]],
            Self::Hidden => &[
                [
                    "I hid! Find me.",
                    "¡Me escondí! A que no me encuentras.",
                    "Je me cache ! Trouve-moi.",
                    "Me escondi! Vem me achar.",
                ],
                [
                    "I'm not here.",
                    "Aquí no hay nadie.",
                    "Il n'y a personne ici.",
                    "Não tem ninguém aqui.",
                ],
            ],
            Self::Hiding => &[
                ["Shhh…", "Shhh…", "Chut…", "Shhh…"],
                [
                    "Are they still looking?",
                    "¿Todavía me buscas?",
                    "Tu me cherches encore ?",
                    "Ainda está me procurando?",
                ],
            ],
            Self::Found => &[
                [
                    "You found me!",
                    "¡Me encontraste!",
                    "Tu m'as eu !",
                    "Você me achou!",
                ],
                [
                    "How did you know?",
                    "¿Cómo supiste?",
                    "Comment tu as su ?",
                    "Como você soube?",
                ],
            ],
            Self::Slipped => &[
                ["Whoa!", "¡Uy!", "Oups !", "Opa!"],
                [
                    "It slips, it slips!",
                    "¡Resbala, resbala!",
                    "Ça glisse, ça glisse !",
                    "Escorrega, escorrega!",
                ],
            ],
            Self::Shows => &[["Ta-da!", "¡Tarán!", "Tadam !", "Tchã-rã!"]],
        }
    }

    /// One of the lines this character has for it; `chance` from 0 to 1.
    #[must_use]
    pub fn line(self, cast: Cast, lang: Lang, chance: f64) -> &'static str {
        let (own, all) = (own(cast, self), self.lines());
        // Its own come up as often as all the others.
        let (lines, chance) = match chance * 2.0 {
            _ if own.is_empty() => (all, chance),
            twice if twice < 1.0 => (own, twice),
            twice => (all, twice - 1.0),
        };
        let i = (chance * lines.len() as f64) as usize;
        lines[i.min(lines.len() - 1)][lang as usize]
    }
}

const PANEL: &[(&str, [&str; 4])] = &[
    ("name", ["Mascot", "Mascota", "Mascotte", "Mascote"]),
    (
        "with_bread",
        [
            "With her bread",
            "Con su pan",
            "Avec son pain",
            "Com o pão dela",
        ],
    ),
    (
        "with_leek",
        [
            "With her leek",
            "Con su puerro",
            "Avec son poireau",
            "Com o alho-poró",
        ],
    ),
    ("snack", ["Eat it", "Comérselo", "Manger", "Comer"]),
    ("twirl", ["Twirl", "Hacer girar", "Moulinet", "Rodar"]),
    ("slash", ["Slash", "Espadazos", "Escrime", "Espada"]),
    ("hug", ["Hug", "Abrazarlo", "Câlin", "Abraçar"]),
    ("plump", ["Plump", "Gordita", "Dodue", "Gordinha"]),
    ("video", ["The video", "El video", "La vidéo", "O vídeo"]),
    ("serenade", ["Serenade", "Cantarle", "Sérénade", "Serenata"]),
    ("tab_ask", ["Actions", "Acciones", "Actions", "Ações"]),
    ("tab_dress", ["Character", "Personaje", "Perso", "Quem"]),
    ("tab_more", ["Settings", "Ajustes", "Réglages", "Ajustes"]),
    ("come", ["Come", "Ven aquí", "Viens", "Vem cá"]),
    ("walk", ["Walk", "Pasear", "Balade", "Passear"]),
    ("run", ["Run", "Correr", "Courir", "Correr"]),
    ("climb", ["Climb", "Trepar", "Grimper", "Escalar"]),
    ("hide", ["Hide", "Esconderse", "Se cacher", "Esconder"]),
    ("show", ["Show off", "Lucirse", "Briller", "Exibir-se"]),
    ("who", ["Who", "Quién", "Qui", "Quem"]),
    ("wave", ["Wave", "Saludar", "Saluer", "Acenar"]),
    ("dance", ["Dance", "Bailar", "Danser", "Dançar"]),
    ("sing", ["Sing", "Cantar", "Chanter", "Cantar"]),
    ("spin", ["Spin", "Girar", "Tourner", "Girar"]),
    ("jump", ["Jump", "Saltar", "Sauter", "Pular"]),
    ("stretch", ["Stretch", "Estirarse", "S'étirer", "Esticar"]),
    ("cheer", ["Cheer", "Celebrar", "Fêter", "Festejar"]),
    ("love", ["Heart", "Corazón", "Cœur", "Coração"]),
    ("sit", ["Sit", "Sentarse", "S'asseoir", "Sentar"]),
    ("sleep", ["Sleep", "Dormir", "Dormir", "Dormir"]),
    (
        "mood",
        [
            "Behaviour",
            "Comportamiento",
            "Comportement",
            "Comportamento",
        ],
    ),
    ("calm", ["Calm", "Calma", "Calme", "Calma"]),
    ("playful", ["Playful", "Juego", "Jeu", "Brincadeira"]),
    ("naughty", ["Naughty", "Travesura", "Malice", "Travessura"]),
    (
        "calm_hint",
        [
            "Almost always still, with a short walk now and then.",
            "Casi siempre en su sitio, con un paseo corto de vez en cuando.",
            "Presque toujours immobile, avec une petite balade parfois.",
            "Quase sempre no lugar, com um passeio curto às vezes.",
        ],
    ),
    (
        "playful_hint",
        [
            "Runs around, climbs your windows and hides behind the bar.",
            "Corre, trepa tus ventanas y se esconde tras la barra.",
            "Court, grimpe à tes fenêtres et se cache derrière la barre.",
            "Corre, escala suas janelas e se esconde atrás da barra.",
        ],
    ),
    (
        "naughty_hint",
        [
            "May also take your pointer for a moment. Esc gets it back.",
            "También puede quitarte el puntero un momento. Con Esc lo suelta.",
            "Peut aussi te voler le pointeur un moment. Échap le libère.",
            "Também pode pegar o ponteiro por um momento. Esc o solta.",
        ],
    ),
    ("size", ["Size", "Tamaño", "Taille", "Tamanho"]),
    ("small", ["Small", "Pequeño", "Petite", "Pequeno"]),
    ("medium", ["Medium", "Mediano", "Moyenne", "Médio"]),
    ("large", ["Large", "Grande", "Grande", "Grande"]),
    ("huge", ["Huge", "Enorme", "Énorme", "Enorme"]),
    ("clothes", ["Clothes", "Ropa", "Vêtements", "Roupa"]),
    (
        "shirt",
        [
            "Shirt and skirt",
            "Camisa y falda",
            "Chemise et jupe",
            "Camisa e saia",
        ],
    ),
    ("jacket", ["Jacket", "Chaqueta", "Veste", "Jaqueta"]),
    (
        "hair",
        ["In her hair", "En el pelo", "Dans les cheveux", "No cabelo"],
    ),
    ("clips", ["Clips", "Ganchos", "Barrettes", "Presilhas"]),
    ("brooch", ["Brooch", "Broche", "Broche", "Broche"]),
    ("band", ["Hairband", "Diadema", "Serre-tête", "Tiara"]),
    ("bow", ["Bow", "Moño", "Nœud", "Laço"]),
    ("fin", ["Fin", "Aleta", "Aileron", "Barbatana"]),
    ("bare", ["Nothing", "Nada", "Rien", "Nada"]),
    ("colors", ["Colours", "Colores", "Couleurs", "Cores"]),
    ("light", ["Brightness", "Brillo", "Luminosité", "Brilho"]),
    ("original", ["Original", "Original", "Original", "Original"]),
    (
        "talks",
        [
            "Say things",
            "Decir frases",
            "Dire des phrases",
            "Dizer frases",
        ],
    ),
    (
        "bye",
        ["Say goodbye", "Despedirse", "Au revoir", "Despedir-se"],
    ),
    ("hairColor", ["Hair", "Pelo", "Cheveux", "Cabelo"]),
    ("tips", ["Tips", "Puntas", "Pointes", "Pontas"]),
    ("eyes", ["Eyes", "Ojos", "Yeux", "Olhos"]),
    ("lace", ["Frills", "Volantes", "Volants", "Babados"]),
    ("bows", ["Bows", "Lazos", "Rubans", "Laços"]),
    ("shirtColor", ["Shirt", "Camisa", "Chemise", "Camisa"]),
    ("jacketColor", ["Jacket", "Chaqueta", "Veste", "Jaqueta"]),
    ("skirt", ["Skirt", "Falda", "Jupe", "Saia"]),
    ("belt", ["Belt", "Cinturón", "Ceinture", "Cinto"]),
    ("stockings", ["Tights", "Medias", "Collants", "Meias"]),
    ("shoes", ["Shoes", "Zapatos", "Souliers", "Sapatos"]),
    ("tail", ["Tail", "Cola", "Queue", "Cauda"]),
];

/// A word of her panel.
#[must_use]
pub fn word(key: &str, lang: Lang) -> &'static str {
    PANEL
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("", |(_, all)| all[lang as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_she_says_is_in_every_language() {
        for about in About::ALL {
            assert!(!about.lines().is_empty(), "{about:?}");
            let own = Cast::ALL.into_iter().flat_map(|cast| own(cast, about));
            for line in about.lines().iter().chain(own) {
                for text in line {
                    let length = text.chars().count();
                    assert!(length > 2 && length <= 60, "{about:?}: {text}");
                }
            }
            for chance in [0.0, 0.5, 0.999, 1.0] {
                assert!(!about.line(Cast::Miga, Lang::Es, chance).is_empty());
            }
        }
        for (key, all) in PANEL {
            assert!(all.iter().all(|w| !w.is_empty()), "{key}");
        }
    }

    #[test]
    fn everybody_has_things_of_their_own_to_say() {
        for cast in Cast::ALL {
            let first = About::Bored.line(cast, Lang::En, 0.0);
            assert_eq!(first, own(cast, About::Bored)[0][0]);
            assert!(!about(cast, Lang::En).0.is_empty());
            // Nobody but her is a shark.
            for text in About::ALL
                .map(|a| a.lines())
                .into_iter()
                .flatten()
                .flatten()
            {
                assert!(!text.to_lowercase().contains("shark"), "{text}");
            }
        }
    }

    #[test]
    fn languages_are_read_from_codes() {
        assert_eq!(Lang::of("es-CO"), Lang::Es);
        assert_eq!(Lang::of("pt"), Lang::Pt);
        assert_eq!(Lang::of("zh-CN"), Lang::En);
        assert_eq!(Lang::of(""), Lang::En);
    }
}
