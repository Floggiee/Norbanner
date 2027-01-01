//! Everything she does: each pose says where her parts go and how she looks,
//! and how both change with the seconds since it began.

use std::f64::consts::{PI, TAU};

use crate::{
    cast::Cast,
    rig::{FIST, Hand, LOOSE, Look, Lying, OPEN, Sign},
    values::{K, Values, clamp, mix, smooth},
};

macro_rules! poses {
    ($($pose:ident $name:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Pose { $($pose,)* }

        impl Pose {
            pub const ALL: &[Pose] = &[$(Pose::$pose,)*];

            /// Its name in the prototype.
            #[must_use]
            pub fn name(self) -> &'static str {
                match self { $(Pose::$pose => $name,)* }
            }
        }
    };
}

poses! {
    Normal "Normal",
    Looking "Mirando",
    Sitting "Sentada",
    Lying "Acostada",
    Sleeping "Durmiendo",
    Curious "Curiosa",
    Surprised "Sorprendida",
    Petted "Acariciar",
    Held "Agarrada",
    Annoyed "Molesta",
    Scared "Asustada",
    Happy "Feliz",
    Sad "Triste",
    Angry "Enojada",
    Shy "Vergonzosa",
    Ashamed "Avergonzada",
    Impressed "Impresionada",
    Listening "Escuchando",
    Dancing "Bailando",
    Singing "Cantando",
    Enjoying "Disfrutando",
    Headphones "Con audífonos",
    Receiving "Recibiendo archivo",
    Eating "Devorando",
    Chewing "Procesando",
    Done "Completado",
    Failed "Error",
    AsleepInBlanket "Dormida con manta",
    InBlanket "Con manta",
    Ill "Enferma",
    InRain "Triste con lluvia",
    Thinking "Pensativa",
    Love "Love",
    Waving "Saluda",
    Farewell "Despedida",
    Stretching "Se estira",
    Walking "Camina",
    Storming "Se enoja y sale",
    Spinning "Gira",
    Jumping "Salta",
    Appearing "Aparece",
    Leaving "Desaparece",
    Peeking "Interactúa",
    Hiding "Se esconde",
    LookingUp "Mira arriba",
    // Not the prototype's: how she goes about the screen (`roam`).
    Strolling "Pasea",
    Running "Corre",
    Leaping "Sube de un salto",
    Falling "Cae",
    Carrying "Se lleva el puntero",
    Climbing "Trepa",
    Slipping "Resbala",
    Hauling "Se encarama",
    Ducking "Se agacha",
    Hidden "Escondida",
    Special "Se luce",
    // What those who carry something do with it.
    Snacking "Se lo come",
    Twirling "Lo hace girar",
    Slashing "Da tajos",
    Hugging "Lo abraza",
    Puffing "Se pone gordita",
    Leeking "Como en el video",
    Serenading "Le canta al puerro",
}

/// The music's half beat, in radians a second: she dances to it.
pub const BEAT: f64 = 5.4;

/// Where the hands rest.
#[derive(Clone, Copy, PartialEq)]
enum Arms {
    Down,
    Pocket,
    Mouth,
    OneAtMouth,
    Cheeks,
    Lap,
    Up,
    Wave,
    Stretch,
    Object,
    Chest,
    Head,
}

impl Arms {
    fn at(self) -> [f64; 4] {
        match self {
            Arms::Down => [248.0, 506.0, 412.0, 506.0],
            Arms::Pocket => [262.0, 492.0, 398.0, 492.0],
            Arms::Mouth => [312.0, 424.0, 348.0, 424.0],
            Arms::OneAtMouth => [262.0, 492.0, 346.0, 426.0],
            Arms::Cheeks => [258.0, 404.0, 402.0, 404.0],
            Arms::Lap => [290.0, 506.0, 370.0, 506.0],
            Arms::Up => [198.0, 336.0, 462.0, 336.0],
            Arms::Wave => [248.0, 506.0, 492.0, 346.0],
            Arms::Stretch => [172.0, 316.0, 488.0, 316.0],
            Arms::Object => [276.0, 490.0, 384.0, 490.0],
            Arms::Chest => [262.0, 492.0, 338.0, 434.0],
            Arms::Head => [184.0, 360.0, 476.0, 360.0],
        }
    }
}

fn sin(x: f64) -> f64 {
    x.sin()
}

fn cos(x: f64) -> f64 {
    x.cos()
}

impl Pose {
    /// Of poses of different kinds, going from one to the other takes a hop.
    #[must_use]
    pub fn kind(self) -> u8 {
        let (look, v) = (self.look(), self.numbers());
        if look.peek != 0.0 {
            2
        } else if look.lying != Lying::No {
            1
        } else if v[K::Sit] > 0.0 {
            3
        } else {
            0
        }
    }

    fn arms(self) -> Arms {
        use Pose as P;
        match self {
            P::Normal
            | P::Looking
            | P::Happy
            | P::Angry
            | P::Listening
            | P::Done
            | P::Failed
            | P::Walking
            | P::Strolling => Arms::Pocket,
            P::Sitting | P::Sad | P::Impressed | P::InRain => Arms::Lap,
            P::Curious | P::Singing | P::Serenading | P::Thinking | P::Ducking => Arms::OneAtMouth,
            P::Surprised | P::Annoyed | P::Storming => Arms::Chest,
            P::Petted | P::Scared | P::Headphones | P::Puffing => Arms::Cheeks,
            P::Held | P::Falling | P::Leaping | P::Climbing | P::Slipping | P::Special => Arms::Up,
            P::Shy | P::Ashamed | P::Ill | P::LookingUp => Arms::Mouth,
            P::Dancing
            | P::Waving
            | P::Farewell
            | P::Carrying
            | P::Twirling
            | P::Leeking
            | P::Slashing => Arms::Wave,
            P::Enjoying => Arms::Head,
            P::Receiving | P::Eating | P::Chewing | P::Love | P::Snacking | P::Hugging => {
                Arms::Object
            }
            P::Stretching | P::Spinning => Arms::Stretch,
            P::Lying
            | P::Sleeping
            | P::AsleepInBlanket
            | P::InBlanket
            | P::Jumping
            | P::Appearing
            | P::Leaving
            | P::Peeking
            | P::Hiding
            | P::Running
            | P::Hauling
            | P::Hidden => Arms::Down,
        }
    }

    /// Her numbers in this pose, before it moves.
    #[must_use]
    pub fn numbers(self) -> Values {
        use K::*;
        use Pose as P;
        let mut v = Values::default();
        let [lx, ly, rx, ry] = self.arms().at();
        v.set(&[(Lx, lx), (Ly, ly), (Rx, rx), (Ry, ry)]);
        let sits = matches!(
            self,
            P::Sitting
                | P::Petted
                | P::Happy
                | P::Sad
                | P::Angry
                | P::Shy
                | P::Ashamed
                | P::Impressed
                | P::Listening
                | P::Headphones
                | P::Receiving
                | P::Eating
                | P::Snacking
                | P::Hugging
                | P::Chewing
                | P::Done
                | P::Failed
                | P::AsleepInBlanket
                | P::InBlanket
                | P::Ill
                | P::InRain
                | P::Love
                | P::LookingUp
        );
        if sits {
            v[Sit] = 1.0;
        }
        let own: &[(K, f64)] = match self {
            P::Normal => &[
                (BrowA, 12.0),
                (Lid, 0.07),
                (Fl, 290.0),
                (Fr, 370.0),
                (Rx, 430.0),
                (Ry, 420.0),
            ],
            P::Looking => &[(BrowA, 4.0), (Lid, 0.05), (Wag, 0.8)],
            P::Sitting => &[(BrowA, 10.0), (Lid, 0.12)],
            P::Lying => &[(Lid, 0.45), (BrowA, -4.0), (Wag, 0.5), (Tilt, 2.0)],
            P::Sleeping => &[(Tilt, 6.0), (Wag, 0.08), (Blush, 0.3)],
            P::Curious => &[
                (Tilt, 9.0),
                (BrowY, -5.0),
                (LookX, 0.6),
                (Rx, 338.0),
                (Ry, 424.0),
            ],
            P::Surprised => &[(Iris, 0.86), (BrowY, -8.0), (Tilt, 0.0)],
            P::Petted => &[(Blush, 1.0), (Wag, 1.3)],
            P::Held => &[
                (BrowA, -12.0),
                (BrowY, -4.0),
                (Blush, 0.4),
                (Iris, 0.9),
                (Jump, 46.0),
                (Wag, 1.3),
            ],
            P::Annoyed => &[
                (BrowA, 22.0),
                (Lid, 0.22),
                (BrowY, 4.0),
                (Rx, 380.0),
                (Ry, 440.0),
            ],
            P::Scared => &[
                (Iris, 0.5),
                (BrowA, -22.0),
                (BrowY, -8.0),
                (Gloom, 0.35),
                (Wag, 0.2),
                (Tilt, 0.0),
                (Lx, 236.0),
                (Rx, 424.0),
            ],
            P::Happy => &[(Blush, 0.9), (Wag, 1.1)],
            P::Sad => &[
                (BrowA, -18.0),
                (Lid, 0.3),
                (LookY, 0.7),
                (Tilt, 7.0),
                (Hy, 5.0),
                (Wag, 0.08),
                (Blush, 0.3),
            ],
            P::Angry => &[(BrowA, 26.0), (BrowY, 6.0), (Lid, 0.18), (Wag, 1.3)],
            P::Shy => &[(Blush, 1.2), (Tilt, 5.0), (Hy, 5.0)],
            P::Ashamed => &[
                (Blush, 1.2),
                (Tilt, 3.0),
                (Hy, 9.0),
                (Gloom, 0.45),
                (Lx, 318.0),
                (Rx, 342.0),
                (Ly, 414.0),
                (Ry, 414.0),
            ],
            P::Impressed => &[(Iris, 0.84), (BrowY, -9.0), (Tilt, 0.0)],
            P::Listening => &[(Phones, 1.0), (Blush, 0.3)],
            P::Dancing => &[(Blush, 0.6), (Wag, 1.4)],
            P::Singing => &[(Blush, 0.5), (Wag, 1.0)],
            P::Enjoying => &[
                (Blush, 0.7),
                (Wag, 1.2),
                (Lx, 186.0),
                (Ly, 352.0),
                (Rx, 474.0),
                (Ry, 352.0),
            ],
            P::Headphones => &[(Phones, 1.0), (Lid, 0.3), (BrowA, 6.0)],
            P::Receiving => &[(BrowY, -6.0), (Blush, 0.4), (Wag, 1.2), (LookY, 0.5)],
            P::Snacking => &[
                (Wag, 1.3),
                (Lx, 308.0),
                (Rx, 352.0),
                (Ly, 462.0),
                (Ry, 462.0),
            ],
            P::Twirling | P::Leeking => &[(Blush, 0.6), (Wag, 1.4)],
            P::Serenading => &[(Blush, 0.7), (Wag, 1.0)],
            P::Puffing => &[(Blush, 1.0), (Wag, 1.2)],
            P::Slashing => &[(BrowA, 20.0), (BrowY, 4.0), (Wag, 1.3)],
            P::Hugging => &[
                (Blush, 1.1),
                (Wag, 1.0),
                (Lx, 268.0),
                (Rx, 384.0),
                (Ly, 494.0),
                (Ry, 470.0),
            ],
            P::Eating => &[
                (Wag, 1.5),
                (Lx, 308.0),
                (Rx, 352.0),
                (Ly, 462.0),
                (Ry, 462.0),
            ],
            P::Chewing => &[
                (LookY, 0.8),
                (BrowA, 8.0),
                (Lid, 0.1),
                (Lx, 270.0),
                (Rx, 392.0),
                (Ly, 496.0),
                (Ry, 496.0),
            ],
            P::Done => &[(Blush, 0.7), (Wag, 1.2)],
            P::Failed => &[(BrowA, 16.0), (BrowY, 2.0), (Lid, 0.08)],
            P::AsleepInBlanket => &[(Hy, 26.0), (BrowA, 16.0), (Blush, 0.3), (Wag, 0.05)],
            P::InBlanket => &[
                (Hy, 14.0),
                (Lid, 0.35),
                (BrowA, -8.0),
                (Blush, 0.5),
                (Wag, 0.05),
            ],
            P::Ill => &[
                (Blush, 1.3),
                (Lid, 0.38),
                (BrowA, -14.0),
                (Hy, 4.0),
                (Tilt, 4.0),
                (Wag, 0.05),
            ],
            P::InRain => &[
                (BrowA, -18.0),
                (Lid, 0.25),
                (LookY, 0.6),
                (Gloom, 0.35),
                (Hy, 6.0),
                (Wag, 0.06),
            ],
            P::Thinking => &[(BrowA, 6.0), (LookX, 0.7), (LookY, -0.7), (Tilt, 5.0)],
            P::Love => &[
                (Blush, 1.0),
                (Wag, 1.2),
                (Lx, 262.0),
                (Rx, 398.0),
                (Ly, 482.0),
                (Ry, 482.0),
            ],
            P::Waving => &[(Blush, 0.4), (Wag, 1.0), (BrowY, -4.0)],
            P::Farewell => &[(Tilt, 5.0)],
            P::Stretching => &[(Tilt, -2.0), (Blush, 0.6)],
            P::Walking => &[(BrowA, 0.0), (Wag, 0.9), (Blush, 0.4)],
            P::Storming => &[(BrowA, 26.0), (BrowY, 6.0), (Lid, 0.2), (Wag, 1.2)],
            P::Strolling => &[(Wag, 0.9), (Blush, 0.3)],
            P::Running => &[(Wag, 1.3), (Blush, 0.5), (BrowY, -3.0)],
            P::Leaping => &[
                (Blush, 0.4),
                (Wag, 1.3),
                (Squash, -0.04),
                (LookY, -0.5),
                (Lx, 200.0),
                (Rx, 460.0),
                (Ly, 380.0),
                (Ry, 380.0),
                (Fl, 288.0),
                (Fr, 376.0),
                (Fly, 636.0),
                (Fry, 622.0),
            ],
            P::Falling => &[
                (Wag, 1.4),
                (Iris, 0.85),
                (BrowY, -7.0),
                (Squash, -0.05),
                (LookY, 0.6),
                (Lx, 192.0),
                (Rx, 468.0),
                (Ly, 372.0),
                (Ry, 372.0),
                (Fly, 648.0),
                (Fry, 646.0),
            ],
            P::Carrying => &[(Blush, 0.7), (Wag, 1.5), (BrowA, 8.0)],
            P::Climbing => &[(Wag, 1.0), (BrowA, 8.0), (LookY, -0.7), (Gy, -0.55)],
            P::Slipping => &[
                (Wag, 1.6),
                (Iris, 0.8),
                (BrowA, -16.0),
                (BrowY, -7.0),
                (LookY, 0.6),
                (Gy, 0.4),
            ],
            P::Hauling => &[(Wag, 1.0), (BrowA, 14.0), (Blush, 0.5)],
            P::Ducking => &[(Wag, 0.8), (BrowY, -4.0), (LookX, 0.6), (Blush, 0.4)],
            P::Hidden => &[(Tilt, 0.0), (Blush, 0.4), (BrowY, -3.0)],
            P::Special => &[(Blush, 0.6), (Wag, 1.4), (BrowA, 6.0), (Tilt, 0.0)],
            P::Spinning => &[(Blush, 0.6), (Wag, 1.3)],
            P::Jumping => &[(Blush, 0.5), (Wag, 1.4)],
            P::Appearing => &[(Blush, 0.5)],
            P::Leaving | P::Hiding => &[],
            P::Peeking => &[(LookY, -0.3)],
            P::LookingUp => &[
                (LookY, -1.0),
                (BrowY, -7.0),
                (Iris, 0.95),
                (Tilt, 0.0),
                (Blush, 0.3),
            ],
        };
        v.set(own);
        v
    }

    /// How she looks in this pose, before it changes.
    #[must_use]
    pub fn look(self) -> Look {
        use Pose as P;
        let arms = self.arms();
        let base = Look {
            pocket: arms == Arms::Pocket,
            front: matches!(arms, Arms::Wave | Arms::Stretch | Arms::Head | Arms::Up),
            ..Look::default()
        };
        let one = |kind| vec![Sign(kind, 0, 1.25)];
        let face = |eyes, mouth, signs| Look {
            eyes,
            mouth,
            signs,
            ..base.clone()
        };
        match self {
            P::Normal => Look {
                candy: true,
                front: true,
                pocket: false,
                ..base
            },
            P::Looking | P::Sitting => base,
            P::Lying => Look {
                lying: Lying::Floor,
                ..base
            },
            P::Sleeping => Look {
                lying: Lying::Pillow,
                ..face(
                    "dormido",
                    "seria",
                    vec![Sign("zeta", 0, 1.25), Sign("zeta", 2, 0.8)],
                )
            },
            P::Curious => face("open", "seria", one("duda")),
            P::Surprised => face(
                "open",
                "o",
                vec![Sign("grito", 0, 1.25), Sign("corazon", 2, 0.9)],
            ),
            P::Petted => Look {
                front: true,
                ..face(
                    "feliz",
                    "gato",
                    vec![
                        Sign("corazon", 0, 1.25),
                        Sign("corazon", 1, 1.0),
                        Sign("corazon", 4, 0.9),
                    ],
                )
            },
            P::Held => face("open", "onda", one("gotas")),
            P::Annoyed => face("open", "triste", one("vena")),
            P::Scared => Look {
                front: true,
                ..face(
                    "open",
                    "grito",
                    vec![Sign("grito", 0, 1.25), Sign("gotas", 1, 1.25)],
                )
            },
            P::Happy => face(
                "feliz",
                "gato",
                vec![Sign("corazon", 1, 1.25), Sign("corazon", 3, 0.9)],
            ),
            P::Sad => face("open", "triste", Vec::new()),
            P::Angry => face(
                "open",
                "triste",
                vec![Sign("vena", 0, 1.25), Sign("vena", 1, 0.8)],
            ),
            P::Shy => Look {
                front: true,
                ..face("dormido", "seria", one("corazon"))
            },
            P::Ashamed => Look {
                front: true,
                ..face("apretado", "onda", one("rayas"))
            },
            P::Impressed => face("open", "o", one("grito")),
            P::Listening => face("dormido", "seria", notes()),
            P::Dancing => face("feliz", "gato", notes()),
            P::Singing => Look {
                mic: true,
                front: true,
                ..face("feliz", "risa", notes())
            },
            P::Enjoying => face(
                "feliz",
                "risa",
                vec![Sign("corazon", 0, 1.25), Sign("nota", 1, 1.25)],
            ),
            P::Headphones => Look {
                glasses: true,
                front: true,
                ..face("open", "seria", one("corazon"))
            },
            P::Receiving => Look {
                prop: Some("tableta"),
                front: true,
                ..face("open", "risa", vec![Sign("grito", 1, 1.25)])
            },
            P::Eating => Look {
                prop: Some("archivo"),
                front: true,
                ..base
            },
            P::Snacking => Look {
                candy: true,
                front: true,
                ..base
            },
            P::Hugging => Look {
                prop: Some("paleta"),
                front: true,
                ..face(
                    "feliz",
                    "gato",
                    vec![Sign("corazon", 1, 1.25), Sign("corazon", 0, 0.9)],
                )
            },
            P::Twirling => Look {
                candy: true,
                front: true,
                ..face("open", "risa", notes())
            },
            P::Leeking => Look {
                candy: true,
                front: true,
                ..face("open", "risa", notes())
            },
            P::Serenading => Look {
                candy: true,
                front: true,
                ..face("feliz", "risa", notes())
            },
            P::Puffing => Look {
                front: true,
                ..face("feliz", "risa", vec![Sign("corazon", 0, 1.25)])
            },
            P::Slashing => Look {
                candy: true,
                front: true,
                ..face("open", "gato", Vec::new())
            },
            P::Chewing => Look {
                prop: Some("panel"),
                front: true,
                ..base
            },
            P::Done => Look {
                wink: Some(1),
                ..face("open", "gato", vec![Sign("listo", 0, 1.15)])
            },
            P::Failed => face("open", "triste", vec![Sign("fallo", 0, 1.05)]),
            P::AsleepInBlanket => Look {
                prop: Some("manta"),
                ..face(
                    "dormido",
                    "seria",
                    vec![Sign("zeta", 0, 1.25), Sign("zeta", 2, 0.8)],
                )
            },
            P::InBlanket => Look {
                prop: Some("manta_alta"),
                ..base
            },
            P::Ill => Look {
                ice: true,
                front: true,
                ..face("open", "onda", one("gotas"))
            },
            P::InRain => Look {
                cloud: true,
                ..face("open", "triste", Vec::new())
            },
            P::Thinking => Look {
                front: true,
                ..face("open", "seria", vec![Sign("globo", 0, 1.1)])
            },
            P::Love => Look {
                prop: Some("corazonote"),
                front: true,
                ..face(
                    "feliz",
                    "risa",
                    vec![Sign("corazon", 1, 1.25), Sign("corazon", 0, 0.9)],
                )
            },
            P::Waving => face("open", "risa", Vec::new()),
            P::Farewell => face("dormido", "seria", vec![Sign("globo_amor", 1, 1.0)]),
            P::Stretching => Look {
                tear: true,
                ..face("apretado", "bostezo", one("brillo"))
            },
            P::Walking => face("open", "gato", Vec::new()),
            P::Storming => face(
                "open",
                "grito",
                vec![Sign("vena", 0, 1.25), Sign("vapor", 1, 1.25)],
            ),
            P::Spinning => Look {
                front: true,
                ..face("feliz", "risa", Vec::new())
            },
            P::Jumping => Look {
                front: true,
                ..face("open", "risa", stars())
            },
            P::Appearing => Look {
                peek: 236.0,
                ..face(
                    "open",
                    "risa",
                    vec![
                        Sign("estrella", 1, 1.25),
                        Sign("brillo", 0, 1.25),
                        Sign("estrella", 3, 0.7),
                    ],
                )
            },
            P::Leaving => Look {
                peek: 262.0,
                back: true,
                board: true,
                ..base
            },
            P::Peeking => Look {
                peek: 240.0,
                ..base
            },
            P::Hiding => Look {
                peek: 300.0,
                back: true,
                board: true,
                ..base
            },
            P::LookingUp => Look {
                front: true,
                ..face("open", "o", Vec::new())
            },
            P::Strolling => face("open", "gato", Vec::new()),
            P::Running => Look {
                hands: [Some(FIST), Some(FIST)],
                ..face("open", "risa", Vec::new())
            },
            P::Climbing => Look {
                hands: [Some(OPEN), Some(OPEN)],
                ..face("open", "seria", Vec::new())
            },
            P::Slipping => Look {
                hands: [Some(OPEN), Some(OPEN)],
                ..face("open", "grito", vec![Sign("gotas", 0, 1.1)])
            },
            P::Hauling => Look {
                front: true,
                hands: [Some(OPEN), Some(OPEN)],
                ..face("apretado", "triste", Vec::new())
            },
            P::Ducking => Look {
                front: true,
                ..face("open", "gato", Vec::new())
            },
            P::Hidden => face("open", "gato", Vec::new()),
            P::Special => Look {
                front: true,
                hands: [Some(OPEN), Some(OPEN)],
                ..face("open", "risa", Vec::new())
            },
            P::Leaping => face("open", "risa", Vec::new()),
            P::Falling => face("open", "grito", Vec::new()),
            P::Carrying => face("feliz", "gato", vec![Sign("brillo", 1, 1.0)]),
        }
    }

    /// Whether the pose places the face itself, `t` seconds into it: then
    /// she does not follow the pointer.
    #[must_use]
    pub fn moves(self) -> bool {
        use Pose as P;
        !matches!(
            self,
            P::Normal
                | P::Sitting
                | P::Lying
                | P::Curious
                | P::Surprised
                | P::Annoyed
                | P::Sad
                | P::Shy
                | P::Ashamed
                | P::Impressed
                | P::Receiving
                | P::Done
                | P::Ill
                | P::InRain
                | P::Thinking
                | P::LookingUp
                | P::Hidden
        )
    }

    /// Moves her numbers, `t` seconds into the pose.
    #[allow(clippy::too_many_lines)]
    pub fn animate(self, t: f64, v: &mut Values) {
        use K::*;
        use Pose as P;
        match self {
            P::Looking => v.set(&[(LookX, sin(t * 0.9)), (Tilt, sin(t * 0.9) * 4.0 - 1.0)]),
            P::Sleeping => v[Hy] = sin(t * 1.5) * 3.0 - 4.0,
            P::Petted => v.set(&[(Tilt, sin(t * 4.0) * 6.0), (Hy, 4.0)]),
            P::Held => v.set(&[
                (Lean, sin(t * 4.0) * 0.07),
                (Lx, 204.0),
                (Rx, 456.0),
                (Ly, 404.0),
                (Ry, 404.0),
                (Fl, 300.0 + sin(t * 7.0) * 12.0),
                (Fr, 360.0 + sin(t * 7.0 + 1.0) * 12.0),
                (Fly, 652.0),
                (Fry, 650.0),
                (Sway, -sin(t * 4.0) * 0.6),
            ]),
            P::Scared => v[Hx] = sin(t * 42.0) * 2.0,
            P::Happy => v.set(&[
                (Hy, sin(t * 4.0).abs() * -4.0),
                (Tilt, -3.0 + sin(t * 2.0) * 3.0),
            ]),
            P::Angry => v[Hx] = sin(t * 32.0) * 1.3,
            P::Listening => v.set(&[(Tilt, sin(t * 2.7) * 5.0), (Hy, cos(t * 2.7).abs() * 5.0)]),
            P::Dancing => dance(t, v),
            P::Singing => sing(t, v),
            P::Enjoying => v.set(&[(Tilt, sin(t * 5.4) * 7.0), (Squash, 0.02 * cos(t * 10.8))]),
            P::Headphones => v[Hy] = cos(t * 5.4).abs() * 7.0,
            P::Eating => eat(t, v),
            P::Snacking => {
                eat(t, v);
                let b = bite(t);
                let near = if b.open { 0.0 } else { 14.0 };
                v.set(&[(Lx, 250.0), (Ly, 478.0), (LookX, 0.4), (LookY, 0.3)]);
                v.set(&[(Rx, 420.0 + near), (Ry, 446.0 + near * 0.5)]);
            }
            P::Twirling => twirl(t, v),
            P::Leeking => leek(t, v),
            P::Serenading => {
                sing(t, v);
                v.set(&[(Rx, 416.0 + 3.0 * sin(t * BEAT / 2.0)), (Ry, 410.0)]);
            }
            P::Puffing => puff(t, v),
            P::Slashing => slash(t, v),
            P::Hugging => v.set(&[
                (Tilt, 7.0 + sin(t * 2.6) * 5.0),
                (Lean, sin(t * 2.6) * 0.035),
                (Squash, 0.015 * sin(t * 5.2)),
                (Sway, -sin(t * 2.6) * 0.5),
            ]),
            P::Chewing => v.set(&[
                (Cheek, 0.6 + 0.5 * sin(t * 14.0)),
                (Hy, sin(t * 14.0) * 2.0),
            ]),
            P::Failed => {
                v[Hx] = sin(t * 26.0) * (1.0 - (t % 2.4) * 2.0).max(0.0) * 6.0;
            }
            P::AsleepInBlanket => v[Hy] = 26.0 + sin(t * 1.5) * 3.0,
            P::InBlanket => v[Hx] = sin(t * 20.0) * 0.8,
            P::Love => v[Squash] = 0.02 * sin(t * 6.0),
            P::Waving => v.set(&[
                (Rx, 492.0 + sin(t * 9.0) * 16.0),
                (Ry, 344.0 + sin(t * 9.0).abs() * 8.0),
            ]),
            P::Farewell => v.set(&[(Rx, 490.0 + sin(t * 5.0) * 10.0), (Ry, 376.0)]),
            P::Stretching => stretch(t, v),
            P::Walking => walk(t, v),
            P::Storming => storm(t, v),
            P::Spinning => spin(t, v),
            P::Jumping => {
                let p = (t * 1.4) % 1.0;
                let h = (sin(p * PI * 1.25) * 62.0).max(0.0);
                let up = |a: f64, b: f64| if h > 8.0 { a } else { b };
                v.set(&[
                    (Jump, h),
                    (Squash, if h > 2.0 { -0.03 } else { 0.06 }),
                    (Lx, up(200.0, 250.0)),
                    (Rx, up(460.0, 410.0)),
                    (Ly, up(400.0, 500.0)),
                    (Ry, up(400.0, 500.0)),
                    (Fl, up(288.0, 298.0)),
                    (Fr, up(376.0, 362.0)),
                    (Fly, up(636.0, 655.0)),
                    (Fry, up(622.0, 655.0)),
                ]);
            }
            P::Appearing => v.set(&[(Hy, (1.0 - (t % 5.0) * 1.4).max(0.0) * 190.0), (Lid, 0.15)]),
            P::Leaving => v[Hy] = smooth(((t % 4.0) - 1.0) / 2.2) * 150.0,
            P::Peeking => v[LookX] = sin(t * 1.4),
            P::Hiding => v[Hx] = sin(t * 20.0),
            P::Special => special(t, v),
            _ => {}
        }
    }

    /// Changes how she looks, `t` seconds into the pose. Whether it did: then
    /// it says too which face she has.
    pub fn act(self, t: f64, look: &mut Look) -> bool {
        match self {
            Pose::Dancing => dance_look(t, look),
            Pose::Singing => sing_look(t, look),
            Pose::Eating => eat_look(t, look),
            Pose::Snacking => {
                eat_look(t, look);
                let b = bite(t);
                // In one hand, close to her mouth between bites.
                look.prop = None;
                look.candy = b.taken < 3;
                look.raised = if b.open && b.f > 0.12 { 0.0 } else { 20.0 };
                look.folder = true;
            }
            Pose::Slashing => slash_look(t, look),
            Pose::Serenading => {
                sing_look(t, look);
                // Its white end is the microphone.
                look.turned = Some(PI * 0.5 - 0.42);
            }
            Pose::Puffing => {
                (look.eyes, look.mouth) = if t < 0.7 {
                    ("apretado", "mastica")
                } else {
                    ("feliz", "risa")
                };
            }
            Pose::Twirling => look.turned = Some(t * BEAT * 2.0),
            Pose::Storming => storm_look(t, look),
            Pose::Spinning => spin_look(t, look),
            Pose::Special => {
                look.spin = whole_turn(t, 0.25, 0.9);
                look.eyes = if t > 0.25 && t < 1.2 { "feliz" } else { "open" };
            }
            _ => return false,
        }
        true
    }
}

fn notes() -> Vec<Sign> {
    vec![Sign("nota", 0, 1.25), Sign("nota", 1, 1.25)]
}

fn stars() -> Vec<Sign> {
    vec![Sign("brillo", 1, 1.25), Sign("estrella", 0, 0.9)]
}

/// A hand making a V, turned this way.
const PEACE: Hand = Hand("v", Some(-1.35));

/// Which of the dance's sixteen beats it is.
fn beat(t: f64) -> i64 {
    ((t * BEAT / PI).floor() as i64) % 16
}

fn dance(t: f64, v: &mut Values) {
    use K::*;
    let i = beat(t);
    let (s, c) = (sin(t * BEAT), cos(t * BEAT).abs());
    let p = (1.0 + s) / 2.0;
    let first = i % 4 < 2;
    let s2 = sin(t * BEAT - 0.55);
    let p2 = (1.0 + s2) / 2.0;
    let part = i >> 2;
    let (gx, gb) = match part {
        1 => (-0.75 * s, -0.7 * s),
        2 => (if first { 0.4 } else { -0.4 }, -s * 0.35),
        _ => (s * 0.3, -s * 0.35),
    };
    v.set(&[
        (Gx, gx),
        (Gb, gb),
        (Lean, s * 0.02),
        (Tilt, -s * 7.0),
        (HipX, s * 11.0),
        (HipR, -s * 0.07),
        (ChestX, -s * 5.0),
        (ChestR, s * 0.05),
        (Dip, 11.0 * c),
        (Hx, s2 * 3.0),
        (Sway, -s * 0.6),
        (Squash, 0.015 * c),
        (Jump, (1.0 - c) * 5.0),
        (Fl, 294.0 - s.max(0.0) * 24.0),
        (Fr, 366.0 + (-s).max(0.0) * 24.0),
        (Fly, 655.0 - s.max(0.0) * 18.0),
        (Fry, 655.0 - (-s).max(0.0) * 18.0),
    ]);
    match (part, first) {
        (0, _) => v.set(&[
            (Lx, 214.0 - 6.0 * s),
            (Ly, 380.0 - 28.0 * s),
            (Rx, 446.0 - 6.0 * s2),
            (Ry, 380.0 + 28.0 * s2),
        ]),
        (1, _) => v.set(&[
            (Lx, mix(342.0, 206.0, p)),
            (Ly, mix(446.0, 428.0, p) + 12.0 * c),
            (Rx, mix(454.0, 318.0, p2)),
            (Ry, mix(428.0, 446.0, p2) + 12.0 * c),
            (ChestX, s * 8.0),
        ]),
        (2, true) => v.set(&[
            (Lx, 254.0),
            (Ly, 476.0),
            (Rx, 438.0 + 8.0 * s),
            (Ry, 338.0 - 8.0 * c),
            (HipX, -11.0 - 4.0 * s),
            (ChestX, 5.0),
        ]),
        (2, false) => v.set(&[
            (Lx, 222.0 + 8.0 * s),
            (Ly, 338.0 - 8.0 * c),
            (Rx, 406.0),
            (Ry, 476.0),
            (HipX, 11.0 - 4.0 * s),
            (ChestX, -5.0),
        ]),
        (_, true) => v.set(&[
            (Lx, 254.0),
            (Ly, 476.0),
            (Rx, 442.0),
            (Ry, 374.0),
            (HipX, -12.0),
            (ChestX, 4.0),
            (ChestR, 0.03),
            (Dip, 6.0 + 4.0 * c),
            (Gx, -0.35),
            (Gb, -0.3),
        ]),
        (_, false) => v.set(&[
            (Lx, 206.0),
            (Ly, 402.0),
            (Rx, 454.0),
            (Ry, 402.0),
            (Tilt, 0.0),
            (HipX, 0.0),
            (Fl, 306.0),
            (Fr, 354.0),
            (Dip, 4.0),
            (Jump, 12.0 * c),
            (Sway, -1.3),
        ]),
    }
}

/// The seconds of a whole dance: sixteen beats.
const DANCE: f64 = 16.0 * PI / BEAT;

/// Whether the long sleeves have their own dance now: always when they show
/// it off, and every other time when they dance.
fn swings(pose: Pose, t: f64) -> bool {
    pose == Pose::Special || (pose == Pose::Dancing && (t / DANCE) as i64 % 2 == 0)
}

/// What those with sleeves longer than their arms do in their own way: both
/// sleeves fly to one side and then to the other, and the body with them.
pub fn sleeves(pose: Pose, t: f64, v: &mut Values) {
    use K::*;
    // Their brows are at rest where hers already frown.
    if matches!(pose, Pose::Normal | Pose::Looking | Pose::Sitting) {
        v[BrowA] = 0.0;
    }
    if pose == Pose::Normal {
        v.set(&[(Rx, 448.0), (Ry, 440.0)]);
    }
    if !swings(pose, t) {
        return;
    }
    // It stays at each side for a moment, with a bounce on every beat.
    let s = (sin(t * BEAT / 2.0) * 2.4).clamp(-1.0, 1.0);
    let s = s * (1.5 - 0.5 * s * s);
    let bounce = cos(t * BEAT).abs();
    let low = sin(t * BEAT) * 7.0;
    let (right, left) = ((1.0 + s) / 2.0, (1.0 - s) / 2.0);
    v.set(&[
        (Lx, mix(192.0, 372.0, right)),
        (Ly, mix(462.0, 422.0, right) + low),
        (Rx, mix(468.0, 288.0, left)),
        (Ry, mix(462.0, 422.0, left) - low),
        (Lean, s * 0.07),
        (Tilt, s * 7.0),
        (HipX, -s * 10.0),
        (HipR, s * 0.05),
        (ChestX, s * 7.0),
        (ChestR, s * 0.06),
        (Gb, -s * 0.4),
        (Gx, -s * 0.35),
        (Dip, 9.0 * bounce),
        (Jump, (1.0 - bounce) * 7.0),
        (Squash, 0.02 * bounce),
        (Sway, -s * 0.8),
        (Fl, 292.0),
        (Fr, 368.0),
        (Fly, 655.0 - 14.0 * right * (1.0 - bounce)),
        (Fry, 655.0 - 14.0 * left * (1.0 - bounce)),
        (Pl, 0.0),
        (Pr, 0.0),
        (Blush, 1.0),
    ]);
}

pub fn sleeves_look(pose: Pose, t: f64, look: &mut Look) {
    if swings(pose, t) {
        (look.eyes, look.mouth) = ("feliz", "risa");
        (look.wink, look.spin) = (None, None);
        look.front = true;
    }
}

/// Whether she goes with what she carries in her hand.
fn takes(pose: Pose) -> bool {
    matches!(
        pose,
        Pose::Looking
            | Pose::Sitting
            | Pose::Happy
            | Pose::Walking
            | Pose::Strolling
            | Pose::Running
            | Pose::Jumping
            | Pose::Waving
            | Pose::Farewell
            | Pose::Held
    )
}

/// Those who carry something hold it up as they go.
pub fn carry(pose: Pose, clock: f64, v: &mut Values) {
    use K::*;
    if matches!(
        pose,
        Pose::Looking | Pose::Sitting | Pose::Happy | Pose::Walking | Pose::Strolling
    ) {
        v.set(&[(Rx, 448.0), (Ry, 442.0 + 4.0 * sin(clock * 5.0))]);
    }
}

pub fn carry_look(pose: Pose, look: &mut Look) {
    if takes(pose) {
        look.candy = true;
        look.pocket = false;
        look.front = true;
    }
    if pose == Pose::Running {
        look.turned = Some(0.5);
    }
}

/// What each likes to do with what it carries, and for how long.
#[must_use]
pub fn own(cast: Cast) -> &'static [(Pose, f64)] {
    match cast {
        Cast::Miku => &[
            (Pose::Twirling, 6.0),
            (Pose::Leeking, 6.0),
            (Pose::Serenading, 9.0),
            (Pose::Snacking, 3.5),
        ],
        Cast::Teto => &[
            (Pose::Snacking, 3.5),
            (Pose::Slashing, 4.4),
            (Pose::Hugging, 6.0),
        ],
        _ => &[],
    }
}

/// Up and down without end, with the whole body, as in the video.
fn leek(t: f64, v: &mut Values) {
    use K::*;
    let (s, c) = (sin(t * BEAT * 1.6), cos(t * BEAT * 0.8));
    v.set(&[
        (Rx, 466.0),
        (Ry, 396.0 + 52.0 * s),
        (Lx, 248.0),
        (Ly, 486.0),
        (Tilt, c * 4.0),
        (Hy, 3.0 * s),
        (Lean, c * 0.02),
        (Dip, 5.0 + 5.0 * s),
        (Squash, 0.015 * s),
        (Sway, -c * 0.4),
        (Blush, 0.8),
    ]);
}

/// She holds her breath, and there it is: both hands to the belly.
fn puff(t: f64, v: &mut Values) {
    use K::*;
    if t < 0.7 {
        let k = smooth(t / 0.7);
        v.set(&[
            (Cheek, 1.6 * k),
            (Hy, -7.0 * k),
            (Squash, -0.04 * k),
            (Hx, sin(t * 50.0) * 1.6 * k),
        ]);
        return;
    }
    // A pat, and another.
    let pat = sin(t * 9.0).abs();
    v.set(&[
        (Lx, 262.0 - 8.0 * pat),
        (Rx, 398.0 + 8.0 * pat),
        (Ly, 474.0),
        (Ry, 474.0),
        (Squash, 0.03 * (1.0 - pat)),
        (Tilt, sin(t * 4.5) * 4.0),
        (Blush, 1.2),
    ]);
}

/// It goes round and round in her hand, as in the video of the leek.
fn twirl(t: f64, v: &mut Values) {
    use K::*;
    let (s, c) = (sin(t * BEAT), cos(t * BEAT).abs());
    v.set(&[
        (Rx, 452.0 + 5.0 * s),
        (Ry, 400.0 + 6.0 * c),
        (Lx, 226.0 - 8.0 * s),
        (Ly, 410.0 + 14.0 * s),
        (Tilt, s * 6.0),
        (Lean, s * 0.03),
        (HipX, -s * 9.0),
        (HipR, s * 0.05),
        (ChestX, s * 5.0),
        (Gx, -0.2),
        (Dip, 9.0 * c),
        (Jump, (1.0 - c) * 5.0),
        (Squash, 0.02 * c),
        (Sway, -s * 0.7),
        (Fly, 655.0 - 12.0 * s.max(0.0) * (1.0 - c)),
        (Fry, 655.0 - 12.0 * (-s).max(0.0) * (1.0 - c)),
    ]);
}

/// How long a cut takes, and where in it the arm comes down.
const CUT: f64 = 1.1;

/// How far down the arm is: 0 up, 1 at the end of the cut.
fn cut(t: f64) -> f64 {
    let u = (t % CUT) / CUT;
    smooth((u - 0.4) / 0.14) - smooth((u - 0.72) / 0.28)
}

fn slash(t: f64, v: &mut Values) {
    use K::*;
    let k = cut(t);
    v.set(&[
        (Rx, mix(474.0, 372.0, k)),
        (Ry, mix(352.0, 470.0, k)),
        (Lx, mix(252.0, 206.0, k)),
        (Ly, mix(448.0, 420.0, k)),
        (Lean, mix(0.05, -0.07, k)),
        (Tilt, mix(4.0, -5.0, k)),
        (ChestX, mix(5.0, -8.0, k)),
        (Gb, mix(0.35, -0.5, k)),
        (Gx, mix(0.1, -0.45, k)),
        (Dip, mix(3.0, 14.0, k)),
        (Fl, mix(292.0, 268.0, k)),
        (Fr, 372.0),
        (Sway, mix(-0.4, 0.9, k)),
        (Squash, 0.03 * k),
    ]);
}

fn slash_look(t: f64, look: &mut Look) {
    let (k, u) = (cut(t), (t % CUT) / CUT);
    look.turned = Some(mix(0.55, -1.95, k));
    look.mouth = if u > 0.4 && u < 0.75 { "risa" } else { "gato" };
    // The trace it leaves in the air.
    look.trace = clamp(1.0 - (u - 0.6).abs() / 0.12);
}

fn dance_look(t: f64, look: &mut Look) {
    let i = beat(t);
    let first = i % 4 < 2;
    look.eyes = "feliz";
    match (i >> 2, first) {
        (0, _) => {
            look.mouth = "gato";
            look.hands = [Some(OPEN), Some(OPEN)];
        }
        (1, _) => {
            (look.eyes, look.mouth) = ("open", "gato");
            look.hands = [Some(LOOSE), Some(LOOSE)];
        }
        (2, _) => {
            look.mouth = "risa";
            look.hands = if first {
                [Some(LOOSE), Some(OPEN)]
            } else {
                [Some(OPEN), Some(LOOSE)]
            };
        }
        (_, true) => {
            (look.eyes, look.mouth) = ("open", "gato");
            look.wink = Some(1);
            look.hands = [Some(LOOSE), Some(PEACE)];
        }
        (_, false) => {
            look.mouth = "risa";
            look.hands = [Some(OPEN), Some(OPEN)];
            look.spin = whole_turn((t * BEAT / PI) % 16.0, 14.0, 2.0);
        }
    }
}

fn sing(t: f64, v: &mut Values) {
    use K::*;
    let (s, c) = (sin(t * BEAT), cos(t * BEAT).abs());
    let u = smooth(0.5 - 0.62 * cos(t * BEAT / 4.0));
    let q = sin(t * BEAT / 2.0);
    v.set(&[
        (Gx, -0.55 * u + 0.2 * (1.0 - u)),
        (Gy, -0.5 * u),
        (Gb, -0.45 * u + 0.2),
        (Tilt, -4.0 + q * 6.0),
        (Hx, q * 2.0),
        (Lean, q * 0.02),
        (HipX, -q * 8.0),
        (HipR, q * 0.045),
        (ChestX, q * 5.0 + u * 3.0),
        (ChestR, -q * 0.03),
        (Dip, 6.0 * c * (1.0 - u)),
        (Sway, -q * 0.5),
        (Hy, -3.0 * u + c * 3.0),
        (Squash, 0.02 * c - 0.02 * u),
        (BrowY, -5.0 * u),
        (Rx, 412.0 + q * 3.0),
        (Ry, 404.0 - u * 4.0),
        (Lx, mix(322.0, 204.0, u) - sin(u * PI) * 30.0),
        (Ly, mix(440.0, 374.0, u) + sin(u * PI) * 58.0),
        (MouthPop, 0.82 + 0.3 * s.abs()),
        (Fl, 292.0),
        (Fr, 368.0),
        (Fry, 655.0 - s.max(0.0) * 9.0),
    ]);
}

fn sing_look(t: f64, look: &mut Look) {
    let u = 0.5 - 0.62 * cos(t * BEAT / 4.0);
    let n = ((t * BEAT / PI * 2.0).floor() as usize) % 8;
    let b = beat(t);
    look.mouth = ["risa", "o", "risa", "risa", "o", "risa", "o", "gato"][n];
    look.eyes = if b > 11 { "open" } else { "feliz" };
    look.wink = (b > 13).then_some(1);
    look.hands = [
        Some(if u > 0.35 { OPEN } else { LOOSE }),
        Some(Hand("puno", Some(-2.2))),
    ];
}

/// Eating: she takes it, three bites, and swallows.
struct Bite {
    n: u8,
    /// How far into this bite; under 0 before the first.
    f: f64,
    open: bool,
    taken: u8,
    q: f64,
}

fn bite(t: f64) -> Bite {
    let q = ((t % 3.5) - 0.35) / 0.8;
    let n = if q < 0.0 { 0 } else { (q.floor() as u8).min(3) };
    let f = if q < 0.0 { -1.0 } else { q - f64::from(n) };
    Bite {
        n,
        f,
        open: n < 3 && (0.0..0.42).contains(&f),
        taken: n + u8::from(n < 3 && f >= 0.42),
        q,
    }
}

fn eat(t: f64, v: &mut Values) {
    use K::*;
    let b = bite(t);
    let m = t * 15.0;
    if b.n > 2 {
        let start = b.q - 3.0 < 0.3;
        v.set(&[
            (Lx, 292.0),
            (Rx, 368.0),
            (Ly, 462.0),
            (Ry, 462.0),
            (Hy, if start { -9.0 } else { 3.0 }),
            (Squash, if start { -0.03 } else { 0.03 }),
            (Blush, 1.0),
            (Tilt, 0.0),
            (BrowY, -3.0),
        ]);
    } else if b.f < 0.0 {
        v.set(&[
            (LookY, 0.8),
            (BrowY, -5.0),
            (Ly, 466.0),
            (Ry, 466.0),
            (Blush, 0.4),
        ]);
    } else if b.open {
        let y = [430.0, 419.0, 413.0][usize::from(b.n)];
        let back = b.f < 0.3;
        v.set(&[
            (Open, if b.f < 0.34 { 1.0 } else { 0.0 }),
            (Ly, y),
            (Ry, y),
            (LookY, 0.6),
            (BrowY, -6.0),
            (Hy, if back { -5.0 } else { 9.0 }),
            (Tilt, -2.0),
            (Squash, if back { -0.025 } else { 0.05 }),
            (Blush, 0.5),
        ]);
    } else {
        let y = if b.taken > 2 { 464.0 } else { 456.0 };
        v.set(&[
            (Ly, y),
            (Ry, y),
            (Cheek, 1.25 + 0.35 * sin(m)),
            (Hy, sin(m) * 2.4),
            (Tilt, if b.n % 2 == 1 { 4.0 } else { -4.0 }),
            (Squash, 0.012 * sin(m)),
            (Blush, 0.8),
            (MouthPop, 0.9 + 0.12 * sin(m)),
        ]);
    }
}

fn eat_look(t: f64, look: &mut Look) {
    let b = bite(t);
    let over = b.n > 2;
    look.eyes = if b.open || b.f < 0.0 { "open" } else { "feliz" };
    look.mouth = if over {
        "gato"
    } else if b.f < 0.0 {
        "risa"
    } else {
        "mastica"
    };
    look.prop = (b.taken < 3).then_some("archivo");
    look.bites = Some(b.taken);
    look.raised = if b.open {
        [0.0, 13.0, 31.0][usize::from(b.n)]
    } else {
        f64::from(b.taken) * 7.0
    };
    look.hands = [Some(LOOSE), Some(LOOSE)];
    look.crumbs = if b.taken > 0 && !b.open && !over {
        (b.f - 0.42) / 0.58
    } else {
        0.0
    };
    look.signs = if over {
        vec![Sign("brillo", 1, 1.25), Sign("corazon", 0, 1.25)]
    } else {
        Vec::new()
    };
}

/// How much of a turn from `from`, `long` in all: it gathers speed and slows
/// down.
fn whole_turn(t: f64, from: f64, long: f64) -> Option<f64> {
    let u = (t - from) / long;
    if u <= 0.0 || u >= 1.0 {
        None
    } else if u < 0.5 {
        Some(2.0 * u * u)
    } else {
        Some(1.0 - 2.0 * (1.0 - u).powi(2))
    }
}

fn spin(t: f64, v: &mut Values) {
    use K::*;
    let u = t % 3.2;
    if u < 0.45 {
        v.set(&[
            (Gx, 0.75),
            (Gb, 0.8),
            (Lx, 300.0),
            (Ly, 452.0),
            (Rx, 432.0),
            (Ry, 450.0),
            (Dip, 11.0),
            (Lean, 0.03),
            (Sway, 0.5),
            (LookX, 0.5),
        ]);
    } else if u < 1.5 {
        let up = sin(clamp((u - 0.45) / 1.05) * PI);
        v.set(&[
            (Lx, 204.0),
            (Ly, 404.0),
            (Rx, 456.0),
            (Ry, 404.0),
            (Jump, 14.0 * up),
            (Sway, -1.5 * up),
            (Fl, 306.0),
            (Fr, 354.0),
            (Tilt, 0.0),
        ]);
    } else {
        let f = sin(u * BEAT);
        v.set(&[
            (Lx, 254.0),
            (Ly, 476.0),
            (Rx, 444.0),
            (Ry, 362.0),
            (HipX, -9.0),
            (ChestX, 4.0),
            (Dip, 3.0 + 3.0 * f.abs()),
            (Tilt, -6.0),
            (Gx, -0.25),
            (Gb, -0.3),
            (Sway, if u < 1.8 { 0.9 } else { 0.0 }),
        ]);
    }
}

fn spin_look(t: f64, look: &mut Look) {
    let u = t % 3.2;
    if u < 1.55 {
        look.spin = whole_turn(u, 0.45, 1.05);
        look.eyes = if u < 0.45 { "open" } else { "feliz" };
        look.hands = [Some(OPEN), Some(OPEN)];
    } else {
        (look.eyes, look.mouth) = ("open", "gato");
        look.wink = Some(1);
        look.hands = [Some(LOOSE), Some(PEACE)];
        look.signs = stars();
    }
}

/// Off the ground among what is its own: notes, moons, sparks.
fn special(t: f64, v: &mut Values) {
    use K::*;
    let up = smooth((t - 0.2) / 0.5);
    let (s, c) = (sin(t * 2.6), cos(t * 2.6));
    v.set(&[
        (Jump, up * (26.0 + 7.0 * s)),
        (Lx, mix(250.0, 198.0, up) + 7.0 * c),
        (Rx, mix(410.0, 462.0, up) - 7.0 * c),
        (Ly, mix(490.0, 376.0, up) + 12.0 * s),
        (Ry, mix(490.0, 376.0, up) - 12.0 * s),
        (Fl, 300.0),
        (Fr, 360.0),
        (Fly, 655.0 - 12.0 * up),
        (Fry, 655.0 - 3.0 * up),
        (Pl, 0.3 * up),
        (Pr, -0.2 * up),
        (Tilt, 3.0 * s),
        (Sway, 0.5 * c),
        (Lean, 0.03 * s),
    ]);
}

fn stretch(t: f64, v: &mut Values) {
    use K::*;
    let c = t % 4.6;
    let k = smooth(c / 0.95) * (1.0 - smooth((c - 3.3) / 0.9));
    let h = smooth((c - 0.9) / 0.4) * k;
    let tremble = sin(t * 34.0) * h;
    let out = sin(k * PI) * 46.0;
    let hand = mix(500.0, 292.0, k) - h * 7.0;
    v.set(&[
        (Lx, mix(246.0, 150.0, k) - out + tremble * 1.2),
        (Ly, hand),
        (Rx, mix(414.0, 510.0, k) + out + tremble * 1.2),
        (Ry, hand),
        (Squash, mix(0.045, -0.06, k) - 0.008 * sin(t * 3.0) * h),
        (Jump, h * 5.0),
        (Tilt, -2.0 + sin(c * 1.5) * 5.0 * h),
        (Hy, -7.0 * h),
        (Lean, sin(c * 1.5) * 0.035 * h),
        (BrowY, -6.0 * k),
        (Tear, smooth((c - 1.7) / 0.6) * k),
        (Wag, 0.4 + h),
        (Fl, 290.0),
        (Fr, 370.0),
    ]);
}

/// A step `f` radians into the walk, `half` a stride long: the foot on the
/// ground goes back as much as the body goes on, so it does not slip.
fn step(f: f64, half: f64, height: f64, dir: f64, amount: f64, v: &mut Values) {
    use K::*;
    let foot = |p: f64| {
        let p = p - p.floor();
        if p < 0.5 {
            let pitch = if p < 0.1 {
                -0.3 * (1.0 - p * 10.0)
            } else if p > 0.4 {
                (p - 0.4) * 3.0
            } else {
                0.0
            };
            [half * (1.0 - 4.0 * p), 0.0, pitch]
        } else {
            let q = (p - 0.5) * 2.0;
            [
                half * (-1.0 + 2.0 * smooth(q)),
                height * sin(q * PI),
                mix(0.45, -0.3, q),
            ]
        }
    };
    let (a, b) = (foot(f / TAU), foot(f / TAU + 0.5));
    let e = dir * amount;
    let sw = (a[0] - b[0]) / 2.0 / half;
    let (far_l, far_r) = if dir > 0.0 {
        (0.0, 3.0 * amount)
    } else {
        (3.0 * amount, 0.0)
    };
    let hands = 492.0 - sw.abs() * amount * 16.0;
    v.set(&[
        (Fl, mix(296.0, 304.0, amount) + a[0] * e),
        (Fr, mix(364.0, 356.0, amount) + b[0] * e),
        (Fly, 655.0 - a[1] * amount - far_l),
        (Fry, 655.0 - b[1] * amount - far_r),
        (Pl, a[2] * e),
        (Pr, b[2] * e),
        (Lx, 258.0 - sw * e * 38.0),
        (Rx, 402.0 + sw * e * 38.0),
        (Ly, hands),
        (Ry, hands),
        (Jump, 5.0 * (1.0 - sw.abs()) * amount),
        (Dip, 5.0 * sw.abs() * amount),
        (ChestR, sw * 0.03 * e),
        (HipR, -sw * 0.03 * e),
        (Tilt, -2.0 + sw * 2.0 * amount),
        (Sway, -dir * 0.35 * amount + sw * 0.15 * amount),
    ]);
}

/// Seen from the side she walks to, the tail behind.
fn side_on(dir: f64, v: &mut Values) {
    v.set(&[
        (K::Gx, dir * 1.05),
        (K::Gb, dir * 0.95),
        (K::Tail, if dir > 0.0 { -1.0 } else { 1.0 }),
        (K::LookX, dir * 0.5),
    ]);
}

/// How far she goes in a whole turn of the phase [`stride`] takes, in her
/// own units: her feet do not slip.
#[must_use]
pub fn stride_length(pose: Pose) -> f64 {
    match pose {
        Pose::Running => 2.0 * RUN_HALF / RUN_DOWN,
        Pose::Climbing => CLIMB_PULL / CLIMB_HOLDS,
        _ => 4.0 * stride_of(pose).0,
    }
}

/// Half a stride, how high the feet go, and how much she leans.
fn stride_of(pose: Pose) -> (f64, f64, f64) {
    match pose {
        Pose::Carrying => (31.0, 20.0, 0.05),
        _ => (24.0, 14.0, 0.025),
    }
}

/// Going about: `phase` radians into the walk, towards `dir`.
pub fn stride(pose: Pose, phase: f64, dir: f64, v: &mut Values) {
    match pose {
        Pose::Running => return run(phase, dir, v),
        Pose::Climbing => return climb(phase, dir, v),
        Pose::Slipping => return slip(phase, dir, v),
        Pose::Hauling => return haul(phase, dir, v),
        Pose::Ducking => {
            v[K::Dip] = 20.0 * smooth(phase);
            v[K::Squash] = 0.05 * smooth(phase);
            v.set(&[(K::Rx, 336.0), (K::Ry, 420.0), (K::Tilt, 4.0)]);
            return;
        }
        Pose::Hidden => return,
        _ => {}
    }
    let (half, height, lean) = stride_of(pose);
    step(phase, half, height, dir, 1.0, v);
    side_on(dir, v);
    v[K::Lean] = dir * lean;
    if pose == Pose::Carrying {
        // One hand is up, with what she took.
        v.set(&[(K::Rx, 492.0), (K::Ry, 346.0), (K::Gx, dir * 0.6)]);
    }
}

/// Half of how far a foot goes back on the ground while running, and the
/// part of the stride it is on it: under a half, so both are in the air
/// between one step and the next.
const RUN_HALF: f64 = 36.0;
const RUN_DOWN: f64 = 0.34;

/// Running: each foot lands ahead, pushes back, kicks up behind and comes
/// forward with the knee high, while the arms swing the other way, bent.
fn run(phase: f64, dir: f64, v: &mut Values) {
    use K::*;
    let p = phase / TAU;
    // How far ahead, how high and how much its toes point down.
    let foot = |p: f64| {
        let p = p.rem_euclid(1.0);
        if p < RUN_DOWN {
            let q = p / RUN_DOWN;
            let toes = if q > 0.6 {
                (q - 0.6) * 1.5
            } else {
                -0.35 * (1.0 - q / 0.6)
            };
            [RUN_HALF * (1.0 - 2.0 * q), 0.0, toes]
        } else {
            let q = (p - RUN_DOWN) / (1.0 - RUN_DOWN);
            // On for a moment behind, then past the other leg.
            let ahead = -1.0 - 0.45 * sin(clamp(q / 0.4) * PI) + 2.0 * smooth((q - 0.12) / 0.78);
            let high = 46.0 * sin(q.powf(0.72) * PI).max(0.0);
            [
                RUN_HALF * ahead,
                high,
                mix(0.6, 1.25, smooth(q / 0.3)) - 1.6 * smooth((q - 0.3) / 0.6),
            ]
        }
    };
    let (a, b) = (foot(p), foot(p + 0.5));
    // Lowest in the middle of a step, highest between two.
    let bounce = cos((p - RUN_DOWN / 2.0) * 2.0 * TAU);
    let swing = cos((p - 0.04) * TAU);
    // A hand ahead is at the chest; behind, at the hip.
    let hand = |s: f64| {
        [
            s * 40.0 + 10.0,
            456.0 - 30.0 * s.max(0.0) + 14.0 * (-s).max(0.0),
        ]
    };
    let (l, r) = (hand(-swing), hand(swing));
    v.set(&[
        (Fl, 306.0 + a[0] * dir),
        (Fr, 354.0 + b[0] * dir),
        (Fly, 655.0 - a[1]),
        (Fry, 655.0 - b[1]),
        (Pl, a[2] * dir),
        (Pr, b[2] * dir),
        (Lx, 283.0 + l[0] * dir),
        (Ly, l[1]),
        (Rx, 377.0 + r[0] * dir),
        (Ry, r[1]),
        (Dip, 2.0 + 11.0 * bounce),
        (Squash, 0.028 * bounce),
        (HipR, -swing * 0.05 * dir),
        (ChestR, swing * 0.06 * dir),
        (ChestX, 7.0 * dir),
        (HipX, -3.0 * dir),
        (Hy, -3.0 * bounce),
        (Tilt, dir * 2.0 + 1.5 * sin(p * TAU)),
        (Sway, -dir * (0.95 + 0.25 * bounce)),
    ]);
    side_on(dir, v);
    v[Lean] = dir * 0.15;
}

/// How far a hand pulls the body up, and the part of the time it holds.
const CLIMB_PULL: f64 = 52.0;
const CLIMB_HOLDS: f64 = 0.62;
/// From her middle to the wall she is on.
pub const WALL: f64 = 104.0;

/// Up a wall that is towards `dir`: a hand and the other side's foot at a
/// time, each still on the wall while it holds. The hand next to the wall
/// goes by her face and the other below her chin, so she is always seen.
fn climb(phase: f64, dir: f64, v: &mut Values) {
    use K::*;
    let p = phase / TAU;
    // How far down from its highest hold, and how far from the wall.
    let hold = |p: f64| {
        let p = p.rem_euclid(1.0);
        if p < CLIMB_HOLDS {
            [CLIMB_PULL * p / CLIMB_HOLDS, 0.0]
        } else {
            let q = (p - CLIMB_HOLDS) / (1.0 - CLIMB_HOLDS);
            [CLIMB_PULL * (1.0 - smooth(q)), sin(q * PI) * 16.0]
        }
    };
    let (a, b) = (hold(p), hold(p + 0.5));
    let s = sin(p * TAU);
    let near = [330.0 + dir * (WALL + 14.0 - a[1]), 330.0 + a[0]];
    let far = [330.0 + dir * (WALL - 6.0 - b[1]), 420.0 + b[0]];
    let (l, r) = if dir > 0.0 { (far, near) } else { (near, far) };
    v.set(&[
        (Lx, l[0]),
        (Ly, l[1]),
        (Rx, r[0]),
        (Ry, r[1]),
        (Fl, 330.0 + dir * (WALL - 40.0 - b[1])),
        (Fly, 590.0 + b[0]),
        (Fr, 330.0 + dir * (WALL - 40.0 - a[1])),
        (Fry, 590.0 + a[0]),
        (Pl, -dir * 0.55),
        (Pr, -dir * 0.55),
        (HipX, dir * 8.0 + s * 3.0),
        (HipR, s * 0.06),
        (ChestX, dir * 24.0 - s * 2.0),
        (ChestR, -s * 0.06),
        (Hx, -dir * 26.0),
        (Dip, 5.0 * s.abs()),
        (Tilt, -dir * 7.0 + s * 4.0),
        (Sway, -dir * 0.25 + s * 0.2),
    ]);
    side_on(dir, v);
    v[Gx] = dir * 0.8;
    v[Gy] = -0.5;
    v[LookY] = -0.6;
    v[Lean] = dir * 0.05;
}

/// The hands give way: she goes down the wall with her feet looking for it.
fn slip(phase: f64, dir: f64, v: &mut Values) {
    use K::*;
    climb(0.0, dir, v);
    let s = sin(phase * 3.0);
    v.set(&[
        (Ly, if dir > 0.0 { 408.0 } else { 312.0 } + 5.0 * s),
        (Ry, if dir > 0.0 { 312.0 } else { 408.0 } - 5.0 * s),
        (Fl, 330.0 + dir * (34.0 + 18.0 * s)),
        (Fr, 330.0 + dir * (34.0 - 18.0 * s)),
        (Fly, 640.0),
        (Fry, 650.0),
        (Gy, 0.4),
        (LookY, 0.7),
        (Lean, -dir * 0.05),
        (Squash, -0.05),
        (Sway, 0.0),
    ]);
}

/// Over the edge, `u` from 0 to 1: she pushes down on it, brings a knee up
/// and stands.
fn haul(u: f64, dir: f64, v: &mut Values) {
    use K::*;
    let u = clamp(u);
    let push = smooth(u / 0.55);
    let knee = sin(clamp((u - 0.15) / 0.75) * PI);
    let near = 330.0 + dir * mix(WALL + 12.0, 74.0, push);
    let far = 330.0 + dir * mix(WALL - 8.0, 22.0, push);
    v.set(&[
        (Lx, if dir > 0.0 { far } else { near }),
        (Rx, if dir > 0.0 { near } else { far }),
        (Ly, mix(if dir > 0.0 { 420.0 } else { 356.0 }, 496.0, push)),
        (Ry, mix(if dir > 0.0 { 356.0 } else { 420.0 }, 496.0, push)),
        (Hx, -dir * 20.0 * (1.0 - push)),
        (Hy, 10.0 * knee),
        (Fl, 306.0 + dir * 26.0 * knee),
        (Fr, 354.0 + dir * 8.0 * knee),
        (Fly, 655.0 - 46.0 * knee),
        (Fry, 655.0 - 14.0 * knee),
        (Pl, -dir * 0.3 * knee),
        (Pr, dir * 0.6 * knee),
        (Dip, 20.0 * knee),
        (Squash, 0.03 * knee),
        (Sway, 0.0),
    ]);
    side_on(dir, v);
    v[Lean] = dir * 0.24 * knee;
}

fn walk(t: f64, v: &mut Values) {
    let n = (t / 2.3).floor();
    let u = t - n * 2.3;
    let dir = if n % 2.0 == 1.0 { -1.0 } else { 1.0 };
    let s = clamp(u / 1.75);
    let way = smooth(s);
    let far = 126.0;
    let amount = (s * (1.0 - s) * 6.0).min(1.0);
    step(PI * 3.0 * way, far / 6.0, 14.0, dir, amount, v);
    v[K::Px] = dir * (way - 0.5) * far;
    side_on(if u > 1.75 { -dir } else { dir }, v);
    v[K::Lean] = dir * 0.025 * amount;
}

fn storm(t: f64, v: &mut Values) {
    use K::*;
    let u = t % 7.4;
    if u < 1.1 {
        let p = sin(u * 11.0).abs();
        let left = u * 11.0 / PI % 2.0 < 1.0;
        let (l, r) = if left {
            (20.0 * p, 0.0)
        } else {
            (0.0, 20.0 * p)
        };
        v.set(&[
            (Lx, 258.0),
            (Rx, 402.0),
            (Ly, 478.0),
            (Ry, 478.0),
            (Fly, 655.0 - l),
            (Fry, 655.0 - r),
            (Dip, 6.0 * (1.0 - p)),
            (Squash, 0.03 * (1.0 - p)),
            (Tilt, sin(u * 34.0) * 2.0),
            (LookX, 0.0),
        ]);
    } else if u < 3.6 {
        let s = (u - 1.1) / 2.5;
        let way = s * s * (1.6 - 0.6 * s);
        step(PI * 11.0 * way, 29.1, 24.0, 1.0, (s * 7.0).min(1.0), v);
        v[Px] = 640.0 * way;
        side_on(1.0, v);
        v[Lean] = 0.07;
        v[Lx] += (v[Lx] - 262.0) * 0.35;
        v[Ly] -= 14.0;
        v[Ry] -= 14.0;
        v[Squash] = 0.02 * (v[Dip] / 5.0);
    } else if u < 4.4 {
        v[Px] = 640.0;
        side_on(-1.0, v);
    } else if u < 6.4 {
        let s = (u - 4.4) / 2.0;
        let way = 1.0 - (1.0 - s).powf(1.7);
        let amount = ((1.0 - s) * 5.0).min(1.0);
        step(PI * 11.0 * way, 29.1, 13.0, -1.0, amount, v);
        v[Px] = 640.0 * (1.0 - way);
        side_on(-1.0, v);
        v.set(&[(BrowA, 14.0), (BrowY, 2.0), (Lean, -0.02), (Blush, 0.5)]);
    } else {
        v.set(&[
            (Gx, 0.7),
            (Gb, 0.15),
            (LookX, 0.8),
            (BrowA, 12.0),
            (BrowY, 2.0),
            (Blush, 0.9),
            (Lx, 300.0),
            (Rx, 360.0),
            (Ly, 462.0),
            (Ry, 462.0),
            (Tilt, 3.0),
            (HipX, -6.0),
        ]);
    }
}

fn storm_look(t: f64, look: &mut Look) {
    let u = t % 7.4;
    look.hands = [Some(FIST), Some(FIST)];
    if u < 1.1 {
        return;
    }
    let steam = vec![Sign("vapor", 1, 1.25)];
    if u < 4.4 {
        (look.eyes, look.mouth, look.signs) = ("open", "triste", steam);
    } else if u < 6.4 {
        (look.mouth, look.signs) = ("triste", Vec::new());
    } else {
        (look.mouth, look.signs) = ("onda", steam);
    }
}
