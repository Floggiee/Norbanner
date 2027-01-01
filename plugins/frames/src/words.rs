//! What the panel says, in Norbanner's languages.

use crate::frames::Group;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Es,
    Fr,
    Pt,
    Zh,
    Hi,
    Ar,
    Bn,
}

#[cfg(test)]
pub const LANGS: [Lang; 8] = [
    Lang::En,
    Lang::Es,
    Lang::Fr,
    Lang::Pt,
    Lang::Zh,
    Lang::Hi,
    Lang::Ar,
    Lang::Bn,
];

impl Lang {
    /// From a code such as `es` or `pt-BR`.
    pub fn of(code: &str) -> Self {
        match code.get(..2).unwrap_or_default() {
            "es" => Self::Es,
            "fr" => Self::Fr,
            "pt" => Self::Pt,
            "zh" => Self::Zh,
            "hi" => Self::Hi,
            "ar" => Self::Ar,
            "bn" => Self::Bn,
            _ => Self::En,
        }
    }
}

/// Each word in the order of [`Lang`].
type Word = (&'static str, [&'static str; 8]);

#[rustfmt::skip]
const WORDS: &[Word] = &[
    ("title", ["Frames", "Marcos", "Cadres", "Molduras", "头像框", "फ़्रेम", "الإطارات", "ফ্রেম"]),
    ("none", ["No frame", "Sin marco", "Sans cadre", "Sem moldura", "无框", "कोई फ़्रेम नहीं", "بلا إطار", "ফ্রেম ছাড়া"]),
    ("pace", ["Movement", "Movimiento", "Mouvement", "Movimento", "动画", "गति", "الحركة", "গতি"]),
    ("still", ["Still", "Quieto", "Fixe", "Parado", "静止", "स्थिर", "ثابت", "স্থির"]),
    ("slow", ["Slow", "Lento", "Lent", "Lento", "慢", "धीमी", "بطيء", "ধীর"]),
    ("normal", ["Normal", "Normal", "Normal", "Normal", "正常", "सामान्य", "عادي", "স্বাভাবিক"]),
    ("fast", ["Fast", "Rápido", "Rapide", "Rápido", "快", "तेज़", "سريع", "দ্রুত"]),
    ("older", [
        "To see them in the bar you need Norbanner 0.2.47 or newer.",
        "Para verlos en la barra necesitas Norbanner 0.2.47 o más nuevo.",
        "Pour les voir dans la barre, il faut Norbanner 0.2.47 ou plus récent.",
        "Para vê-las na barra você precisa do Norbanner 0.2.47 ou mais novo.",
        "需要 Norbanner 0.2.47 或更高版本才能在栏中显示。",
        "इन्हें बार में देखने के लिए Norbanner 0.2.47 या नया संस्करण चाहिए।",
        "لرؤيتها في الشريط تحتاج إلى Norbanner 0.2.47 أو أحدث.",
        "বারে দেখতে Norbanner 0.2.47 বা নতুন সংস্করণ লাগবে।",
    ]),
    ("closed", [
        "Open Norbanner to see them in the bar.",
        "Abre Norbanner para verlos en la barra.",
        "Ouvrez Norbanner pour les voir dans la barre.",
        "Abra o Norbanner para vê-las na barra.",
        "打开 Norbanner 即可在栏中看到它们。",
        "इन्हें बार में देखने के लिए Norbanner खोलें।",
        "افتح Norbanner لرؤيتها في الشريط.",
        "বারে দেখতে Norbanner খুলুন।",
    ]),
    ("coming", ["Asking Steam…", "Preguntando a Steam…", "Demande à Steam…", "Consultando a Steam…", "正在连接 Steam…", "Steam से पूछ रहे हैं…", "جارٍ سؤال Steam…", "Steam থেকে আনা হচ্ছে…"]),
    ("silent", [
        "Steam does not answer. Press Steam to try again.",
        "Steam no responde. Pulsa Steam para intentarlo otra vez.",
        "Steam ne répond pas. Appuyez sur Steam pour réessayer.",
        "O Steam não responde. Toque em Steam para tentar de novo.",
        "Steam 没有响应。点按 Steam 重试。",
        "Steam जवाब नहीं दे रहा। फिर से कोशिश के लिए Steam दबाएँ।",
        "لا يستجيب Steam. اضغط على Steam للمحاولة مجددًا.",
        "Steam সাড়া দিচ্ছে না। আবার চেষ্টা করতে Steam চাপুন।",
    ]),
    // The groups.
    ("living", ["Living", "Vivos", "Vivants", "Vivos", "活物", "जीवंत", "حيّة", "জীবন্ত"]),
    ("terror", ["Horror", "Terror", "Horreur", "Terror", "恐怖", "डरावने", "رعب", "ভৌতিক"]),
    ("jewel", ["Jewels", "Joyas", "Bijoux", "Joias", "珠宝", "आभूषण", "جواهر", "গহনা"]),
    ("light", ["Light", "Luz", "Lumière", "Luz", "光", "रोशनी", "ضوء", "আলো"]),
    ("matter", ["Elements", "Materia", "Matière", "Matéria", "元素", "तत्व", "عناصر", "উপাদান"]),
    ("cinema", ["Films", "Cine", "Cinéma", "Cinema", "电影", "सिनेमा", "سينما", "সিনেমা"]),
    ("games", ["Games", "Juegos", "Jeux", "Jogos", "游戏", "गेम", "ألعاب", "গেম"]),
    ("anime", ["Anime", "Anime", "Anime", "Anime", "动漫", "एनिमे", "أنمي", "অ্যানিমে"]),
    // The frames, by their keys.
    ("dragon", ["Mechadragon", "Mecadragón", "Mécadragon", "Mecadragão", "机械龙", "यंत्र ड्रैगन", "تنين آلي", "যন্ত্র ড্রাগন"]),
    ("sawshark", ["Mechashark", "Mecatiburón", "Mécarequin", "Mecatubarão", "机械鲨", "यंत्र शार्क", "قرش آلي", "যন্ত্র হাঙর"]),
    ("sabers", ["Sabers", "Sables", "Sabres", "Sabres", "光刃", "तलवारें", "سيوف", "তরবারি"]),
    ("dogfight", ["Dogfight", "Cazas", "Chasseurs", "Caças", "空战", "अंतरिक्ष युद्ध", "معركة", "মহাকাশ যুদ্ধ"]),
    ("storm", ["Storm", "Tormenta", "Orage", "Tempestade", "雷暴", "तूफ़ान", "عاصفة", "ঝড়"]),
    ("jade", ["Jade dragon", "Dragón jade", "Dragon jade", "Dragão jade", "玉龙", "जेड ड्रैगन", "تنين اليشم", "জেড ড্রাগন"]),
    ("cat", ["Cat", "Gato", "Chat", "Gato", "猫", "बिल्ली", "قطة", "বিড়াল"]),
    ("koi", ["Koi", "Peces koi", "Carpes koï", "Carpas koi", "锦鲤", "कोई मछली", "أسماك كوي", "কোই মাছ"]),
    ("octopus", ["Octopus", "Pulpo", "Pieuvre", "Polvo", "章鱼", "ऑक्टोपस", "أخطبوط", "অক্টোপাস"]),
    ("shark", ["Shark", "Tiburón", "Requin", "Tubarão", "鲨鱼", "शार्क", "قرش", "হাঙর"]),
    ("claws", ["Claws", "Garras", "Griffes", "Garras", "利爪", "पंजे", "مخالب", "নখর"]),
    ("stalker", ["The stalker", "El acechador", "Le rôdeur", "À espreita", "潜伏者", "घात", "المتربص", "ওত"]),
    ("reaper", ["The Reaper", "La Parca", "La Faucheuse", "O Ceifador", "死神", "यमदूत", "الحاصد", "যমদূত"]),
    ("titanium", ["Titanium", "Titanio", "Titane", "Titânio", "钛", "टाइटेनियम", "تيتانيوم", "টাইটানিয়াম"]),
    ("gold", ["Gold", "Oro", "Or", "Ouro", "黄金", "सोना", "ذهب", "সোনা"]),
    ("pearl", ["Pearl", "Perla", "Perle", "Pérola", "珍珠", "मोती", "لؤلؤ", "মুক্তা"]),
    ("diamonds", ["Diamonds", "Diamantes", "Diamants", "Diamantes", "钻石", "हीरे", "ألماس", "হীরা"]),
    ("opal", ["Opal", "Ópalo", "Opale", "Opala", "欧泊", "ओपल", "أوبال", "ওপাল"]),
    ("chronograph", ["Chrono", "Cronógrafo", "Chrono", "Cronógrafo", "计时码表", "क्रोनो", "كرونو", "ক্রোনো"]),
    ("carbon", ["Carbon", "Carbono", "Carbone", "Carbono", "碳纤维", "कार्बन", "كربون", "কার্বন"]),
    ("obsidian", ["Obsidian", "Obsidiana", "Obsidienne", "Obsidiana", "黑曜石", "ओब्सीडियन", "سبج", "অবসিডিয়ান"]),
    ("neon", ["Neon", "Neón", "Néon", "Neon", "霓虹", "नियॉन", "نيون", "নিয়ন"]),
    ("comet", ["Comet", "Cometa", "Comète", "Cometa", "彗星", "धूमकेतु", "مذنب", "ধূমকেতু"]),
    ("eclipse", ["Eclipse", "Eclipse", "Éclipse", "Eclipse", "日食", "ग्रहण", "كسوف", "গ্রহণ"]),
    ("orbits", ["Orbits", "Órbitas", "Orbites", "Órbitas", "轨道", "कक्षाएँ", "مدارات", "কক্ষপথ"]),
    ("aurora", ["Aurora", "Aurora", "Aurore", "Aurora", "极光", "ऑरोरा", "شفق", "অরোরা"]),
    ("holo", ["Holographic", "Holográfico", "Holographe", "Holográfico", "全息", "होलोग्राम", "هولوغرام", "হলোগ্রাম"]),
    ("silk", ["Silk", "Seda", "Soie", "Seda", "丝绸", "रेशम", "حرير", "রেশম"]),
    ("crystal", ["Crystal", "Cristal", "Cristal", "Cristal", "水晶", "क्रिस्टल", "كريستال", "স্ফটিক"]),
    ("plasma", ["Plasma", "Plasma", "Plasma", "Plasma", "等离子", "प्लाज़्मा", "بلازما", "প্লাজমা"]),
    ("lava", ["Lava", "Lava", "Lave", "Lava", "熔岩", "लावा", "حمم", "লাভা"]),
    ("ocean", ["Ocean", "Océano", "Océan", "Oceano", "海洋", "महासागर", "محيط", "মহাসাগর"]),
    ("galaxy", ["Galaxy", "Galaxia", "Galaxie", "Galáxia", "星系", "आकाशगंगा", "مجرة", "ছায়াপথ"]),
    ("code", ["Code", "Código", "Code", "Código", "代码", "कोड", "شيفرة", "কোড"]),
    ("duel", ["Duel", "Duelo", "Duel", "Duelo", "对决", "द्वंद्व", "مبارزة", "দ্বন্দ্ব"]),
    ("runes", ["Runes", "Runas", "Runes", "Runas", "符文", "रून", "رونية", "রুন"]),
    ("spell", ["Spell", "Conjuro", "Sortilège", "Feitiço", "咒语", "मंत्र", "تعويذة", "মন্ত্র"]),
    ("reactor", ["Reactor", "Reactor", "Réacteur", "Reator", "反应堆", "रिएक्टर", "مفاعل", "রিঅ্যাক্টর"]),
    ("horizon", ["Horizon", "Horizonte", "Horizon", "Horizonte", "视界", "क्षितिज", "أفق", "দিগন্ত"]),
    ("hyperspace", ["Hyperspace", "Hiperespacio", "Hyperespace", "Hiperespaço", "超空间", "हाइपरस्पेस", "فضاء فائق", "হাইপারস্পেস"]),
    ("film", ["Film", "Película", "Pellicule", "Película", "胶片", "फ़िल्म", "فيلم", "ফিল্ম"]),
    ("grid", ["Grid", "Rejilla", "Grille", "Grade", "网格", "ग्रिड", "شبكة", "গ্রিড"]),
    ("vampire", ["Noble blood", "Sangre noble", "Sang noble", "Sangue nobre", "贵族之血", "शाही ख़ून", "دم نبيل", "রাজরক্ত"]),
    ("snake", ["Snake", "Serpiente", "Serpent", "Cobrinha", "贪吃蛇", "साँप", "الأفعى", "সাপ"]),
    ("blocks", ["Blocks", "Bloques", "Blocs", "Blocos", "方块", "ब्लॉक", "مكعبات", "ব্লক"]),
    ("shield", ["Shield", "Escudo", "Bouclier", "Escudo", "护盾", "ढाल", "درع", "ঢাল"]),
    ("potions", ["Life & mana", "Vida y maná", "Vie et mana", "Vida e mana", "生命与法力", "जीवन और माना", "حياة ومانا", "প্রাণ ও মানা"]),
    ("portals", ["Portals", "Portales", "Portails", "Portais", "传送门", "पोर्टल", "بوابات", "পোর্টাল"]),
    ("cyber", ["Chrome city", "Ciudad cromo", "Ville chrome", "Cidade cromo", "铬都", "क्रोम सिटी", "مدينة الكروم", "ক্রোম সিটি"]),
    ("cubes", ["Cubes", "Cubos", "Cubes", "Cubos", "像素块", "घन", "كتل", "ঘনক"]),
    ("rhythm", ["Rhythm", "Ritmo", "Rythme", "Ritmo", "节奏", "ताल", "إيقاع", "ছন্দ"]),
    ("legendary", ["Legendary", "Legendario", "Légendaire", "Lendário", "传说", "लेजेंडरी", "أسطوري", "কিংবদন্তি"]),
    ("turbo", ["Turbo", "Turbo", "Turbo", "Turbo", "涡轮", "टर्बो", "توربو", "টার্বো"]),
    ("aura", ["Aura", "Aura", "Aura", "Aura", "气场", "आभा", "هالة", "আভা"]),
    ("seal", ["Magic seal", "Sello mágico", "Sceau", "Selo mágico", "魔法阵", "जादुई मुहर", "ختم سحري", "জাদু সিল"]),
    ("petals", ["Petals", "Pétalos", "Pétales", "Pétalas", "花瓣", "पंखुड़ियाँ", "بتلات", "পাপড়ি"]),
    ("tide", ["Tide", "Marea", "Marée", "Maré", "潮汐", "ज्वार", "مد", "জোয়ার"]),
];

/// The word called `key`, or the key when there is none.
pub fn word(key: &'static str, lang: Lang) -> &'static str {
    let found = WORDS.iter().find(|(k, _)| *k == key);
    found.map_or(key, |(_, all)| all[lang as usize])
}

pub fn group(group: Group) -> &'static str {
    match group {
        Group::Living => "living",
        Group::Terror => "terror",
        Group::Jewel => "jewel",
        Group::Light => "light",
        Group::Matter => "matter",
        Group::Cinema => "cinema",
        Group::Games => "games",
        Group::Anime => "anime",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frames::{FRAMES, GROUPS};

    #[test]
    fn everything_has_a_name() {
        let named = |key: &str| WORDS.iter().filter(|(k, _)| *k == key).count() == 1;
        for frame in FRAMES {
            assert!(named(frame.key), "{}", frame.key);
        }
        for one in GROUPS {
            assert!(named(group(one)), "{one:?}");
        }
        for (key, all) in WORDS {
            assert!(all.iter().all(|w| !w.is_empty()), "{key}");
        }
        assert_eq!(word("gold", Lang::of("es-CO")), "Oro");
        assert_eq!(Lang::of("x"), Lang::En);
    }
}
