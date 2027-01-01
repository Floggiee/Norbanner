//! The frames there are. Each one's drawing is `shaders/<key>.hlsl`, and its
//! name in every language is in `words.rs`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Jewel,
    Light,
    Matter,
    Cinema,
    Games,
    Anime,
}

pub const GROUPS: [Group; 6] = [
    Group::Jewel,
    Group::Light,
    Group::Matter,
    Group::Cinema,
    Group::Games,
    Group::Anime,
];

pub struct Frame {
    /// How it is called in the settings.
    pub key: &'static str,
    pub group: Group,
    pub shader: &'static [u8],
}

macro_rules! frames {
    ($($group:ident: $($key:literal)+;)+) => {
        &[$($(Frame {
            key: $key,
            group: Group::$group,
            shader: include_bytes!(concat!(env!("OUT_DIR"), "/", $key, ".cso")),
        },)+)+]
    };
}

/// No more than ten in a group: that is what the panel has room for.
pub static FRAMES: &[Frame] = frames! {
    Jewel: "titanium" "gold" "pearl" "diamonds" "opal" "chronograph" "carbon" "obsidian";
    Light: "neon" "comet" "eclipse" "orbits" "aurora" "holo" "silk";
    Matter: "crystal" "plasma" "lava" "ocean" "galaxy";
    Cinema: "code" "duel" "runes" "spell" "reactor" "horizon" "hyperspace" "film" "grid" "vampire";
    Games: "snake" "blocks" "shield" "potions" "portals" "cyber" "cubes" "rhythm" "legendary" "turbo";
    Anime: "aura" "seal" "petals" "tide";
};

/// The place in [`FRAMES`] of the one called `key`.
pub fn named(key: &str) -> Option<usize> {
    FRAMES.iter().position(|f| f.key == key)
}

pub fn of(group: Group) -> impl Iterator<Item = usize> {
    (0..FRAMES.len()).filter(move |&i| FRAMES[i].group == group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_is_one_of_them() -> std::io::Result<()> {
        assert_eq!(FRAMES.len(), 44);
        for (i, frame) in FRAMES.iter().enumerate() {
            assert_eq!(named(frame.key), Some(i), "{} is twice", frame.key);
        }
        for file in std::fs::read_dir("shaders")? {
            let name = file?.file_name().to_string_lossy().replace(".hlsl", "");
            let part = ["common", "end", "steam"].contains(&name.as_str());
            assert!(part || named(&name).is_some(), "{name} is not listed");
        }
        for group in GROUPS {
            assert!((1..=10).contains(&of(group).count()), "{group:?}");
        }
        Ok(())
    }
}
