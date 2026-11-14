//! The character sets a font can cover, and how accented letters are put together from a base letter and a mark.

pub struct Set { pub group: &'static str, pub id: &'static str, pub name: &'static str, pub chars: &'static str }

/// Packs to tick, grouped the way the list shows them. Emoji are single characters only (no flags or skin tones, which need several).
pub const SETS: &[Set] = &[
    Set { group: "Alphabets", id: "latin", name: "Letters A-Z a-z", chars: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz" },
    Set { group: "Alphabets", id: "digits", name: "Numbers", chars: "0123456789" },
    Set { group: "Alphabets", id: "west", name: "Western European", chars: "ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõöøùúûüýþÿŒœŸ" },
    Set { group: "Alphabets", id: "central", name: "Central European", chars: "ĀāĂăĄąĆćČčĎďĐđĒēĖėĘęĚěĞğĪīĮįİıŁłŃńŇňŐőŔŕŘřŚśŞşŠšŢţŤťŪūŮůŰűŲųŹźŻżŽž" },
    Set { group: "Alphabets", id: "latin2", name: "More Latin (Baltic, Nordic, Romanian, Welsh, Esperanto)", chars: "ĈĉĊċĔĕĜĝĠġĢģĤĥĦħĨĩĬĭĲĳĴĵĶķĹĺĻļĽľŅņŊŋŌōŎŏŖŗŜŝŦŧŨũŬŭŴŵŶŷȘșȚțẞ" },
    Set { group: "Alphabets", id: "viet", name: "Vietnamese", chars: "ẠạẢảẤấẦầẨẩẪẫẬậẮắẰằẲẳẴẵẶặẸẹẺẻẼẽẾếỀềỂểỄễỆệỈỉỊịỌọỎỏỐốỒồỔổỖỗỘộỚớỜờỞởỠỡỢợỤụỦủỨứỪừỬửỮữỰựỲỳỴỵỶỷỸỹƠơƯư" },
    Set { group: "Alphabets", id: "greek", name: "Greek", chars: "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩαβγδεζηθικλμνξοπρσςτυφχψωΆΈΉΊΌΎΏάέήίόύώϊϋΐΰ" },
    Set { group: "Alphabets", id: "cyrillic", name: "Cyrillic", chars: "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя" },
    Set { group: "Alphabets", id: "cyr2", name: "More Cyrillic (Ukrainian, Belarusian, Serbian, Kazakh)", chars: "ҐґЄєІіЇїЎўЂђЈјЉљЊњЋћЏџЃѓЌќЅѕӘәҒғҚқҢңӨөҰұҮүҺһ" },
    Set { group: "Punctuation and symbols", id: "punct", name: "Punctuation", chars: "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~" },
    Set { group: "Punctuation and symbols", id: "typo", name: "Quotes, dashes, marks", chars: "‘’“”‚„–—…•·«»‹›¡¿§¶†‡©®™°" },
    Set { group: "Punctuation and symbols", id: "money", name: "Currency and math", chars: "€£¥¢₽₹₩₿±×÷−≠≤≥≈∞√‰¼½¾¹²³µ" },
    Set { group: "Punctuation and symbols", id: "math", name: "More math", chars: "∑∏∫∂∆∇∈∉∩∪⊂⊃⊆⊇∅∧∨¬∀∃∴∝∠∥≡≅⌈⌉⌊⌋′″" },
    Set { group: "Punctuation and symbols", id: "super", name: "Small numbers and fractions", chars: "⁰⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿ₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎⅓⅔⅛⅜⅝⅞" },
    Set { group: "Punctuation and symbols", id: "roman", name: "Roman and circled numbers", chars: "ⅠⅡⅢⅣⅤⅥⅦⅧⅨⅩⅪⅫ①②③④⑤⑥⑦⑧⑨" },
    Set { group: "Punctuation and symbols", id: "symbols", name: "Arrows and symbols", chars: "←↑→↓↔★☆♥♦♣♠♪✓✗☺" },
    Set { group: "Punctuation and symbols", id: "arrows", name: "More arrows", chars: "↖↗↘↙↕⇐⇑⇒⇓⇔↩↪↰↱↲↳↺↻⇄⇅➔➜➤" },
    Set { group: "Punctuation and symbols", id: "shapes", name: "Shapes and tick boxes", chars: "■□▢▪▫▲△▶▷▼▽◀◁◆◇○●◐◑◯☐☑" },
    Set { group: "Punctuation and symbols", id: "box", name: "Box drawing and blocks", chars: "─│┌┐└┘├┤┬┴┼═║╔╗╚╝╠╣╦╩╬░▒▓█▀▄▌▐" },
    Set { group: "Punctuation and symbols", id: "games", name: "Cards, chess, music", chars: "♔♕♖♗♘♙♚♛♜♝♞♟♡♩♫♬" },
    Set { group: "Punctuation and symbols", id: "keys", name: "Keyboard keys", chars: "⌘⌥⇧⌃⎋⏎⌫⌦⇥⇪␣⏏" },
    Set { group: "Punctuation and symbols", id: "zodiac", name: "Zodiac and planets", chars: "♈♉♊♋♌♍♎♏♐♑♒♓☉♀♂" },
    Set { group: "Punctuation and symbols", id: "marks", name: "Accent marks (for building accents)", chars: "´ˆ˜¨˚ˇ¯˘˙˝¸˛΄΅" },
    Set { group: "Emoji packs", id: "e_smile", name: "Smileys", chars: "😀😁😂😃😄😅😆😉😊😋😎😍😘😗😙😚😐😑😶😏😣😥😮😯😪😫😴😌😛😜😝😒😓😔😕😲😖😞😟😤😢😭😦😧😨😩😬😰😱😳😵😡😠😷😇😈👿💀👻👽💩" },
    Set { group: "Emoji packs", id: "e_people", name: "Hands and people", chars: "👍👎👌✌👊✊✋👋👏🙌🙏💪👈👉👆👇☝👀👂👃👄👅👶👦👧👨👩👴👵👮👷👸🎅👼💃🏃🚶👪👫" },
    Set { group: "Emoji packs", id: "e_hearts", name: "Hearts and feelings", chars: "❤💛💚💙💜💔💕💞💓💗💖💘💝💟💋💌💍💎💐🌹💯💢💥💫💦💨💤💬💭" },
    Set { group: "Emoji packs", id: "e_animals", name: "Animals", chars: "🐶🐱🐭🐹🐰🐻🐼🐨🐯🐮🐷🐸🐵🐔🐧🐦🐤🐺🐗🐴🐝🐛🐌🐞🐜🕷🐢🐍🐙🐡🐠🐟🐬🐳🐊🐘🐪🐑🐐🐕🐈🐓🕊🐇🐁🐉" },
    Set { group: "Emoji packs", id: "e_food", name: "Food and drink", chars: "🍏🍎🍐🍊🍋🍌🍉🍇🍓🍈🍒🍑🍍🍅🍆🌽🍞🍖🍗🍔🍟🍕🍳🍲🍙🍚🍜🍝🍣🍤🍦🍩🍪🎂🍰🍫🍬🍭🍯🍼☕🍵🍶🍺🍻🍷🍸🍹" },
    Set { group: "Emoji packs", id: "e_nature", name: "Nature and weather", chars: "🌱🌲🌳🌴🌵🌷🌸🌺🌻🌼🍀🍁🍂🍃🍄🌍🌙🌛🌞⭐🌟✨⚡🔥💧🌊☀⛅☁❄⛄🌈☔🌋" },
    Set { group: "Emoji packs", id: "e_play", name: "Sport, games and party", chars: "⚽🏀🏈⚾🎾🏉🎱⛳🎣🎿🏂🏆🏅🎖🎮🕹🎲🎯🎳🎨🎬🎤🎧🎼🎹🎷🎺🎸🎻🎭🎪🎫🎁🎈🎉🎊🎃🎄🏁🚩" },
    Set { group: "Emoji packs", id: "e_travel", name: "Travel and places", chars: "🚗🚕🚙🚌🚎🚓🚑🚒🚚🚜🚲🏍🚂🚆🚇✈🚀🚁⛵🚤🚢⚓⛽🚦🚧🗺🏠🏡🏢🏥🏦🏰🏯🗼🗽⛪⛺🌉🎡🎢" },
    Set { group: "Emoji packs", id: "e_objects", name: "Objects and tools", chars: "⌚📱💻⌨🖥🖱💾💿📷📹🎥📞☎📺📻⏰⌛💡🔦🕯💰💳✉📦📅📌📎✂🔒🔓🔑🔨⚒🛠⚔🔫🛡🔧⚙💣🔪💊🔬🔭📚📖✏🖊🔍🔔🎒👑👓" },
    Set { group: "Emoji packs", id: "e_signs", name: "Signs and buttons", chars: "✅❌❓❗⭕🚫⛔♻⚠🔴🔵⚪⚫🔶🔷🔺🔻⬆⬇⬅➡🔄🔁🔀⏸⏹⏺⏭⏮⏩⏪🔊🔇🔋🔌📶🆗🆕🆒🆓🔞" },
];
/// Sets a new font starts with.
pub const DEFAULT_SETS: &[&str] = &["latin", "digits", "punct"];

/// Where a mark sits relative to its base letter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place { Above, Below, BelowRight, AboveLeft }

/// (mark, place, base letters, the accented letters they make - same order).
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

/// The base letter and mark an accented letter is made of.
pub fn decompose(c: char) -> Option<(char, char, Place)> {
    for (mark, place, bases, made) in ACCENTS {
        if let Some(i) = made.chars().position(|m| m == c) { return bases.chars().nth(i).map(|b| (b, *mark, *place)); }
    }
    None
}

/// Short name for a character that has no visible shape of its own in a label.
pub fn code(c: char) -> String { format!("U+{:04X}", c as u32) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn accent_tables_line_up() {
        for (_, _, bases, made) in ACCENTS { assert_eq!(bases.chars().count(), made.chars().count(), "{bases} / {made}"); }
        assert_eq!(decompose('é'), Some(('e', '´', Place::Above))); assert_eq!(decompose('Ç'), Some(('C', '¸', Place::Below))); assert_eq!(decompose('x'), None);
    }
    #[test] fn sets_have_no_duplicates() {
        for s in SETS { let mut v: Vec<char> = s.chars.chars().collect(); let n = v.len(); v.sort(); v.dedup(); assert_eq!(v.len(), n, "{}", s.id); assert!(!v.iter().any(|c| matches!(*c, '\u{fe0f}' | '\u{200d}')), "{}", s.id); }
        let mut ids: Vec<&str> = SETS.iter().map(|s| s.id).collect(); let n = ids.len(); ids.sort(); ids.dedup(); assert_eq!(ids.len(), n);
    }
}
