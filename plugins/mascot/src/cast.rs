//! Who can live on the screen. The shark girl can be dressed and dyed; the
//! others always look as they are drawn (`source/cast.js`): the same
//! skeleton under other hair and clothes.

use crate::dye::Dyes;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Cast {
    #[default]
    Shark,
    /// Nila, who plays records at night.
    Nila,
    /// Miga, who bakes.
    Miga,
    /// Hatsune Miku, with her leek.
    Miku,
    /// Miku with the face of the video, while she waves it.
    Hachune,
    /// Kasane Teto, with her bread.
    Teto,
    /// Teto after all that bread, for a while: the plush of the meme.
    Gordita,
}

/// Hair tied at both sides of the head, which swings from where it is tied.
#[derive(Clone, Copy, Debug)]
pub struct Tails {
    /// Where it is tied, and how far below it ends.
    pub top: f64,
    pub long: f64,
    /// How far its end goes to the side.
    pub swing: f64,
    /// How much it bends as it goes: a drill keeps its shape.
    pub soft: f64,
    /// The middle of the hair, from the head's, and how far it hangs straight.
    pub middle: f64,
    pub straight: f64,
}

impl Tails {
    /// Where a point of it is when she lies: the ground is some 270 under
    /// the knot, and what is longer turns there and goes behind her.
    #[must_use]
    pub fn on_ground(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        /// How round it turns.
        const ROUND: f64 = 62.0;
        let down = y - self.top;
        if self.soft < 1.0 {
            return [x, self.top + down.min(0.0) + down.max(0.0) * 0.85];
        }
        if down <= self.straight {
            return [x, y];
        }
        let past = down - self.straight;
        let far = (ROUND + (x - 330.0).abs() - self.middle).max(2.0);
        let (s, c) = (past / ROUND).min(std::f64::consts::FRAC_PI_2).sin_cos();
        let rest = (past - ROUND * std::f64::consts::FRAC_PI_2).max(0.0);
        let out = self.middle - ROUND + far * c - rest;
        [
            330.0 + (x - 330.0).signum() * out,
            self.top + self.straight + far * s,
        ]
    }
}

impl Cast {
    pub const ALL: [Cast; 7] = [
        Cast::Shark,
        Cast::Nila,
        Cast::Miga,
        Cast::Miku,
        Cast::Hachune,
        Cast::Teto,
        Cast::Gordita,
    ];

    /// Those to choose from: the others are what these turn into.
    pub const CHOICES: [Cast; 5] = [Cast::Shark, Cast::Nila, Cast::Miga, Cast::Miku, Cast::Teto];

    /// Its name in the settings, and before its pieces' names.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Cast::Shark => "shark",
            Cast::Nila => "nila",
            Cast::Miga => "miga",
            Cast::Miku => "miku",
            Cast::Hachune => "hachune",
            Cast::Teto => "teto",
            Cast::Gordita => "gordita",
        }
    }

    #[must_use]
    pub fn named(key: &str) -> Self {
        let one = (Self::ALL.into_iter().find(|c| c.key() == key)).unwrap_or_default();
        one.base().unwrap_or(one)
    }

    /// Whether the user chooses the clothes and the colours. The others wear
    /// sleeves longer than their arms, and nothing else.
    #[must_use]
    pub fn dressed(self) -> bool {
        self == Cast::Shark
    }

    /// Whose pieces it wears where it has none of its own.
    #[must_use]
    pub fn base(self) -> Option<Cast> {
        match self {
            Cast::Hachune => Some(Cast::Miku),
            Cast::Gordita => Some(Cast::Teto),
            _ => None,
        }
    }

    /// Whether what it holds goes everywhere with it, and does things.
    #[must_use]
    pub fn carries(self) -> bool {
        matches!(
            self,
            Cast::Miku | Cast::Hachune | Cast::Teto | Cast::Gordita
        )
    }

    /// Whether she has a shark's tail.
    #[must_use]
    pub fn tail(self) -> bool {
        self == Cast::Shark
    }

    /// How much of a round frame the head takes: buns and hats need room.
    #[must_use]
    pub fn close(self) -> f64 {
        if self.dressed() { 1.0 } else { 0.84 }
    }

    #[must_use]
    pub fn tails(self) -> Option<Tails> {
        match self {
            Cast::Shark => None,
            Cast::Miga => None,
            Cast::Nila => Some(Tails {
                top: 130.0,
                long: 356.0,
                swing: 44.0,
                soft: 1.0,
                middle: 172.0,
                straight: 190.0,
            }),
            Cast::Miku | Cast::Hachune => Some(Tails {
                top: 150.0,
                long: 440.0,
                swing: 62.0,
                soft: 1.0,
                middle: 208.0,
                straight: 158.0,
            }),
            Cast::Teto | Cast::Gordita => Some(Tails {
                top: 150.0,
                long: 310.0,
                swing: 24.0,
                soft: 0.3,
                middle: 190.0,
                straight: 158.0,
            }),
        }
    }

    /// The colours of the pieces shared with the others: none, for now.
    #[must_use]
    pub fn dyes(self) -> Dyes {
        Dyes::default()
    }

    /// Whether headphones fit over what it wears: not over a baker's hat, and
    /// Miku has her own.
    #[must_use]
    pub fn phones(self) -> bool {
        !matches!(self, Cast::Miga | Cast::Miku | Cast::Hachune)
    }

    /// What floats around it when it shows what it can do.
    #[must_use]
    pub fn sign(self) -> &'static str {
        if self == Cast::Nila || self.carries() {
            "nota"
        } else {
            "corazon"
        }
    }
}
