pub struct Set {
    pub group: &'static str,
    pub id: &'static str,
    pub name: &'static str,
    pub chars: &'static str,
}

impl Set {
    /// The name without what stands in brackets, for a narrow list; the whole name goes in the tooltip.
    pub fn short(&self) -> &'static str {
        self.name.split(" (").next().unwrap_or(self.name)
    }
}

pub const SETS: &[Set] = &[
    Set { group: "Alphabets", id: "latin", name: "Letters A-Z a-z", chars: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz" },
    Set { group: "Alphabets", id: "digits", name: "Numbers", chars: "0123456789" },
    Set {
        group: "Alphabets",
        id: "west",
        name: "Western European",
        chars: "ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõöøùúûüýþÿŒœŸ",
    },
    Set {
        group: "Alphabets",
        id: "central",
        name: "Central European",
        chars: "ĀāĂăĄąĆćČčĎďĐđĒēĖėĘęĚěĞğĪīĮįİıŁłŃńŇňŐőŔŕŘřŚśŞşŠšŢţŤťŪūŮůŰűŲųŹźŻżŽž",
    },
    Set {
        group: "Alphabets",
        id: "latin2",
        name: "More Latin (Baltic, Nordic, Romanian, Welsh, Esperanto)",
        chars: "ĈĉĊċĔĕĜĝĠġĢģĤĥĦħĨĩĬĭĲĳĴĵĶķĹĺĻļĽľŅņŊŋŌōŎŏŖŗŜŝŦŧŨũŬŭŴŵŶŷȘșȚțẞ",
    },
    Set {
        group: "Alphabets",
        id: "viet",
        name: "Vietnamese",
        chars: "ẠạẢảẤấẦầẨẩẪẫẬậẮắẰằẲẳẴẵẶặẸẹẺẻẼẽẾếỀềỂểỄễỆệỈỉỊịỌọỎỏỐốỒồỔổỖỗỘộỚớỜờỞởỠỡỢợỤụỦủỨứỪừỬửỮữỰựỲỳỴỵỶỷỸỹƠơƯư",
    },
    Set {
        group: "Alphabets", id: "greek", name: "Greek", chars: "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩαβγδεζηθικλμνξοπρσςτυφχψωΆΈΉΊΌΎΏάέήίόύώϊϋΐΰ"
    },
    Set {
        group: "Alphabets",
        id: "cyrillic",
        name: "Cyrillic",
        chars: "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя",
    },
    Set {
        group: "Alphabets",
        id: "cyr2",
        name: "More Cyrillic (Ukrainian, Belarusian, Serbian, Kazakh)",
        chars: "ҐґЄєІіЇїЎўЂђЈјЉљЊњЋћЏџЃѓЌќЅѕӘәҒғҚқҢңӨөҰұҮүҺһ",
    },
    Set { group: "Punctuation and symbols", id: "punct", name: "Punctuation", chars: "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~" },
    Set {
        group: "Punctuation and symbols", id: "typo", name: "Quotes, dashes, marks", chars: "‘’“”‚„–—…•·«»‹›¡¿§¶†‡©®™°"
    },
    Set {
        group: "Punctuation and symbols", id: "money", name: "Currency and math", chars: "€£¥¢₽₹₩₿±×÷−≠≤≥≈∞√‰¼½¾¹²³µ"
    },
    Set {
        group: "Punctuation and symbols", id: "math", name: "More math", chars: "∑∏∫∂∆∇∈∉∩∪⊂⊃⊆⊇∅∧∨¬∀∃∴∝∠∥≡≅⌈⌉⌊⌋′″"
    },
    Set {
        group: "Punctuation and symbols", id: "super", name: "Small numbers and fractions", chars: "⁰⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿ₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎⅓⅔⅛⅜⅝⅞"
    },
    Set {
        group: "Punctuation and symbols", id: "roman", name: "Roman and circled numbers", chars: "ⅠⅡⅢⅣⅤⅥⅦⅧⅨⅩⅪⅫ①②③④⑤⑥⑦⑧⑨"
    },
    Set {
        group: "Punctuation and symbols", id: "symbols", name: "Arrows and symbols", chars: "←↑→↓↔★☆♥♦♣♠♪✓✗☺"
    },
    Set {
        group: "Punctuation and symbols", id: "arrows", name: "More arrows", chars: "↖↗↘↙↕⇐⇑⇒⇓⇔↩↪↰↱↲↳↺↻⇄⇅➔➜➤"
    },
    Set {
        group: "Punctuation and symbols", id: "shapes", name: "Shapes and tick boxes", chars: "■□▢▪▫▲△▶▷▼▽◀◁◆◇○●◐◑◯☐☑"
    },
    Set {
        group: "Punctuation and symbols", id: "box", name: "Box drawing and blocks", chars: "─│┌┐└┘├┤┬┴┼═║╔╗╚╝╠╣╦╩╬░▒▓█▀▄▌▐"
    },
    Set {
        group: "Punctuation and symbols", id: "games", name: "Cards, chess, music", chars: "♔♕♖♗♘♙♚♛♜♝♞♟♡♩♫♬"
    },
    Set { group: "Punctuation and symbols", id: "keys", name: "Keyboard keys", chars: "⌘⌥⇧⌃⎋⏎⌫⌦⇥⇪␣⏏" },
    Set {
        group: "Punctuation and symbols", id: "zodiac", name: "Zodiac and planets", chars: "♈♉♊♋♌♍♎♏♐♑♒♓☉♀♂"
    },
    Set {
        group: "Punctuation and symbols", id: "marks", name: "Accent marks (for building accents)", chars: "´ˆ˜¨˚ˇ¯˘˙˝¸˛΄΅"
    },
    Set {
        group: "Emoji packs",
        id: "e_smile",
        name: "Smileys",
        chars: "😀😁😂😃😄😅😆😉😊😋😎😍😘😗😙😚😐😑😶😏😣😥😮😯😪😫😴😌😛😜😝😒😓😔😕😲😖😞😟😤😢😭😦😧😨😩😬😰😱😳😵😡😠😷😇😈👿💀👻👽💩",
    },
    Set {
        group: "Emoji packs",
        id: "e_people",
        name: "Hands and people",
        chars: "👍👎👌✌👊✊✋👋👏🙌🙏💪👈👉👆👇☝👀👂👃👄👅👶👦👧👨👩👴👵👮👷👸🎅👼💃🏃🚶👪👫",
    },
    Set {
        group: "Emoji packs",
        id: "e_hearts",
        name: "Hearts and feelings",
        chars: "❤💛💚💙💜💔💕💞💓💗💖💘💝💟💋💌💍💎💐🌹💯💢💥💫💦💨💤💬💭",
    },
    Set {
        group: "Emoji packs",
        id: "e_animals",
        name: "Animals",
        chars: "🐶🐱🐭🐹🐰🐻🐼🐨🐯🐮🐷🐸🐵🐔🐧🐦🐤🐺🐗🐴🐝🐛🐌🐞🐜🕷🐢🐍🐙🐡🐠🐟🐬🐳🐊🐘🐪🐑🐐🐕🐈🐓🕊🐇🐁🐉",
    },
    Set {
        group: "Emoji packs",
        id: "e_food",
        name: "Food and drink",
        chars: "🍏🍎🍐🍊🍋🍌🍉🍇🍓🍈🍒🍑🍍🍅🍆🌽🍞🍖🍗🍔🍟🍕🍳🍲🍙🍚🍜🍝🍣🍤🍦🍩🍪🎂🍰🍫🍬🍭🍯🍼☕🍵🍶🍺🍻🍷🍸🍹",
    },
    Set {
        group: "Emoji packs",
        id: "e_nature",
        name: "Nature and weather",
        chars: "🌱🌲🌳🌴🌵🌷🌸🌺🌻🌼🍀🍁🍂🍃🍄🌍🌙🌛🌞⭐🌟✨⚡🔥💧🌊☀⛅☁❄⛄🌈☔🌋",
    },
    Set {
        group: "Emoji packs",
        id: "e_play",
        name: "Sport, games and party",
        chars: "⚽🏀🏈⚾🎾🏉🎱⛳🎣🎿🏂🏆🏅🎖🎮🕹🎲🎯🎳🎨🎬🎤🎧🎼🎹🎷🎺🎸🎻🎭🎪🎫🎁🎈🎉🎊🎃🎄🏁🚩",
    },
    Set {
        group: "Emoji packs",
        id: "e_travel",
        name: "Travel and places",
        chars: "🚗🚕🚙🚌🚎🚓🚑🚒🚚🚜🚲🏍🚂🚆🚇✈🚀🚁⛵🚤🚢⚓⛽🚦🚧🗺🏠🏡🏢🏥🏦🏰🏯🗼🗽⛪⛺🌉🎡🎢",
    },
    Set {
        group: "Emoji packs",
        id: "e_objects",
        name: "Objects and tools",
        chars: "⌚📱💻⌨🖥🖱💾💿📷📹🎥📞☎📺📻⏰⌛💡🔦🕯💰💳✉📦📅📌📎✂🔒🔓🔑🔨⚒🛠⚔🔫🛡🔧⚙💣🔪💊🔬🔭📚📖✏🖊🔍🔔🎒👑👓",
    },
    Set {
        group: "Emoji packs",
        id: "e_signs",
        name: "Signs and buttons",
        chars: "✅❌❓❗⭕🚫⛔♻⚠🔴🔵⚪⚫🔶🔷🔺🔻⬆⬇⬅➡🔄🔁🔀⏸⏹⏺⏭⏮⏩⏪🔊🔇🔋🔌📶🆗🆕🆒🆓🔞",
    },
];
pub const DEFAULT_SETS: &[&str] = &["latin", "digits", "punct"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Above,
    Below,
    BelowRight,
    AboveLeft,
}

const ACCENTS: &[(char, Place, &str, &str)] = &[
    ('`', Place::Above, "AEIOUaeiou", "ÀÈÌÒÙàèìòù"),
    ('´', Place::Above, "AEIOUYaeiouyCcLlNnRrSsZz", "ÁÉÍÓÚÝáéíóúýĆćĹĺŃńŔŕŚśŹź"),
    ('ˆ', Place::Above, "AEIOUaeiou", "ÂÊÎÔÛâêîôû"),
    ('˜', Place::Above, "ANOano", "ÃÑÕãñõ"),
    ('¨', Place::Above, "AEIOUYaeiouyιυ", "ÄËÏÖÜŸäëïöüÿϊϋ"),
    ('˚', Place::Above, "AaUu", "ÅåŮů"),
    ('ˇ', Place::Above, "CcDdEeNnRrSsTtZz", "ČčĎďĚěŇňŘřŠšŤťŽž"),
    ('¯', Place::Above, "AaEeIiUu", "ĀāĒēĪīŪū"),
    ('˘', Place::Above, "AaGg", "ĂăĞğ"),
    ('˙', Place::Above, "EeZzI", "ĖėŻżİ"),
    ('˝', Place::Above, "OoUu", "ŐőŰű"),
    ('¸', Place::Below, "CcSsTt", "ÇçŞşŢţ"),
    ('˛', Place::BelowRight, "AaEeIiUu", "ĄąĘęĮįŲų"),
    ('΄', Place::Above, "αεηιουω", "άέήίόύώ"),
    ('΄', Place::AboveLeft, "ΑΕΗΙΟΥΩ", "ΆΈΉΊΌΎΏ"),
    ('΅', Place::Above, "ιυ", "ΐΰ"),
    ('¨', Place::Above, "Ее", "Ёё"),
    ('˘', Place::Above, "Ии", "Йй"),
];

pub fn decompose(c: char) -> Option<(char, char, Place)> {
    for (mark, place, bases, made) in ACCENTS {
        if let Some(i) = made.chars().position(|m| m == c) {
            return bases.chars().nth(i).map(|b| (b, *mark, *place));
        }
    }
    None
}

pub fn code(c: char) -> String {
    format!("U+{:04X}", c as u32)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/chars/tests.rs"]
mod tests;
