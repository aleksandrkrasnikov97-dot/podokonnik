//! Подоконник 6.1.4: «Разложить по папкам» — к какой папке отнести программу с рабочего стола.
//! Чистые правила без Windows, проверяются тестами.

use std::collections::BTreeMap;

/// что известно о ярлыке
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shortcut {
    /// сам ярлык на рабочем столе
    pub path: String,
    pub name: String,
    /// программа, которую он запускает, или адрес у .url
    pub target: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Games,
    Internet,
    Chat,
    Media,
    Create,
    Office,
    Dev,
    Other,
}

impl Group {
    pub fn title(self, ru: bool) -> &'static str {
        match (self, ru) {
            (Group::Games, true) => "Игры",
            (Group::Internet, true) => "Интернет",
            (Group::Chat, true) => "Общение",
            (Group::Media, true) => "Музыка и видео",
            (Group::Create, true) => "Творчество",
            (Group::Office, true) => "Документы",
            (Group::Dev, true) => "Разработка",
            (Group::Other, true) => "Программы",
            (Group::Games, false) => "Games",
            (Group::Internet, false) => "Internet",
            (Group::Chat, false) => "Chat",
            (Group::Media, false) => "Music & video",
            (Group::Create, false) => "Creative",
            (Group::Office, false) => "Documents",
            (Group::Dev, false) => "Development",
            (Group::Other, false) => "Programs",
        }
    }
}

/// где лежат игры и какими ссылками их запускают магазины
const GAME_PLACES: &[&str] = &[
    "steam://rungameid", "com.epicgames.launcher://apps", "uplay://launch", "\\steamapps\\", "\\epic games\\", "\\riot games\\",
    "\\gog galaxy\\games\\", "\\gog games\\", "\\games\\", "\\игры\\", "\\xboxgames\\", "\\ea games\\", "\\origin games\\",
    "\\ubisoft game launcher\\games\\", "\\battle.net\\games\\", "\\wargaming.net\\", "\\vk play\\",
];

/// слова из названия ярлыка или имени программы; первое совпавшее правило выигрывает
const RULES: &[(Group, &[&str])] = &[
    (Group::Games, &[
        "steam", "epic games", "epicgameslauncher", "battle.net", "riot client", "ubisoft connect", "gog galaxy", "ea app", "origin",
        "minecraft", "tlauncher", "roblox player", "genshin", "honkai", "dota", "counter-strike", "valorant", "league of legends",
        "world of", "fortnite", "gta", "rockstar", "xbox", "lesta", "vk play", "playnite", "heroic", "hollow knight", "cuphead", "terraria",
        "stardew", "the witcher", "cyberpunk",
    ]),
    (Group::Chat, &[
        "telegram", "ayugram", "discord", "whatsapp", "viber", "skype", "zoom", "microsoft teams", "ms-teams", "slack", "signal", "element",
        "vk messenger", "vk teams", "icq", "thunderbird", "outlook", "teamspeak", "claude", "chatgpt",
    ]),
    (Group::Internet, &[
        "chrome", "firefox", "microsoft edge", "msedge", "opera", "yandex", "яндекс", "browser", "браузер", "brave", "vivaldi", "tor browser",
        "arc", "qbittorrent", "utorrent", "µtorrent", "torrent", "vpn", "happ", "outline", "v2ray", "nekobox", "wireguard", "filezilla",
    ]),
    (Group::Create, &[
        "photoshop", "illustrator", "premiere", "after effects", "lightroom", "figma", "blender", "davinci", "resolve", "capcut", "gimp",
        "krita", "inkscape", "coreldraw", "canva", "cinema 4d", "3ds max", "maya", "zbrush", "substance", "fl studio", "ableton", "reaper",
        "audacity", "paint", "obs", "vegas", "aseprite", "clip studio", "sketchup", "autocad", "fusion", "topaz",
    ]),
    (Group::Dev, &[
        "visual studio", "code", "vscode", "vscodium", "cursor", "antigravity", "intellij", "pycharm", "webstorm", "rider", "clion",
        "android studio", "sublime", "notepad++", "github", "gitkraken", "git bash", "docker", "postman", "unity", "unreal", "godot",
        "roblox studio", "arduino", "dbeaver", "wsl", "ubuntu", "putty", "terminal", "powershell",
    ]),
    (Group::Office, &[
        "word", "excel", "powerpoint", "onenote", "access", "publisher", "libreoffice", "openoffice", "wps", "acrobat", "pdf", "foxit",
        "notion", "obsidian", "evernote", "1с", "1c", "onlyoffice", "р7", "мой офис", "myoffice", "calibre", "notepad", "блокнот",
    ]),
    (Group::Media, &[
        "spotify", "яндекс музыка", "vlc", "aimp", "itunes", "apple music", "winamp", "foobar", "kmplayer", "potplayer", "media player",
        "mpc-hc", "mpv", "kodi", "plex", "deezer", "netflix", "youtube", "кинопоиск", "tidal", "soundcloud",
    ]),
];

/// «code» не должно находиться в «decoder», а «1с» — в «21с»: совпадение только целыми словами
fn has_word(text: &str, word: &str) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    text.match_indices(word)
        .any(|(i, m)| edge(text[..i].chars().next_back()) && edge(text[i + m.len()..].chars().next()))
}

pub fn group_of(s: &Shortcut) -> Group {
    let target = s.target.to_lowercase().replace('/', "\\").replace(":\\\\", "://");
    if GAME_PLACES.iter().any(|p| target.contains(p)) {
        return Group::Games;
    }
    let file = target.rsplit('\\').next().unwrap_or_default();
    let file = file.strip_suffix(".exe").unwrap_or(file);
    let text = format!("{} | {}", s.name.to_lowercase(), file);
    // «Яндекс Музыка» — музыка, а «Roblox Studio» — разработка: самое длинное совпавшее слово точнее
    let best = RULES
        .iter()
        .flat_map(|(g, words)| words.iter().map(move |w| (*g, *w)))
        .filter(|(_, w)| has_word(&text, w))
        // при равной длине — правило, стоящее раньше
        .fold(None, |best: Option<(Group, usize)>, (g, w)| match best {
            Some((_, n)) if n >= w.len() => best,
            _ => Some((g, w.len())),
        });
    if let Some((g, _)) = best {
        return g;
    }
    if target.starts_with("http") { Group::Internet } else { Group::Other }
}

/// Разложить ярлыки по папкам. `have` — папки, которые уже стоят: в них добавляем и по одному, а новую папку ради
/// единственной программы не заводим — такие идут в «Программы»
pub fn plan(items: Vec<Shortcut>, have: &[Group]) -> BTreeMap<Group, Vec<Shortcut>> {
    let mut out: BTreeMap<Group, Vec<Shortcut>> = BTreeMap::new();
    for s in items {
        out.entry(group_of(&s)).or_default().push(s);
    }
    let lonely: Vec<Group> =
        out.iter().filter(|(g, v)| **g != Group::Other && v.len() == 1 && !have.contains(g)).map(|(g, _)| *g).collect();
    for g in lonely {
        let v = out.remove(&g).unwrap_or_default();
        out.entry(Group::Other).or_default().extend(v);
    }
    for v in out.values_mut() {
        v.sort_by_key(|s| s.name.to_lowercase());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(name: &str, target: &str) -> Shortcut {
        Shortcut { path: format!("C:\\Users\\u\\Desktop\\{name}.lnk"), name: name.into(), target: target.into() }
    }

    #[test]
    fn programs_find_their_folder() {
        for (name, target, want) in [
            ("Steam", "C:\\Program Files (x86)\\Steam\\steam.exe", Group::Games),
            ("Hades", "steam://rungameid/1145360", Group::Games),
            ("Fall Guys", "com.epicgames.launcher://apps/abc?action=launch", Group::Games),
            ("Моя игра", "D:\\Games\\my\\run.exe", Group::Games),
            ("Google Chrome", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", Group::Internet),
            ("Яндекс Музыка", "C:\\Users\\u\\YandexMusic\\Яндекс Музыка.exe", Group::Media),
            ("Yandex", "C:\\y\\browser.exe", Group::Internet),
            ("Telegram", "C:\\Users\\u\\Telegram.exe", Group::Chat),
            ("Roblox Studio", "C:\\r\\RobloxStudioLauncherBeta.exe", Group::Dev),
            ("Roblox Player", "C:\\r\\RobloxPlayerLauncher.exe", Group::Games),
            ("Visual Studio Code", "C:\\v\\Code.exe", Group::Dev),
            ("Notepad++", "C:\\n\\notepad++.exe", Group::Dev),
            ("OBS Studio", "C:\\o\\obs64.exe", Group::Create),
            ("Word", "C:\\Office16\\WINWORD.EXE", Group::Office),
            ("1С Предприятие", "C:\\1cv8\\1cestart.exe", Group::Office),
            ("Мой сайт", "https://example.com/", Group::Internet),
            ("Video Decoder", "C:\\d\\decoder.exe", Group::Other),
            ("7-Zip", "C:\\7\\7zFM.exe", Group::Other),
            ("CrystalDiskInfo", "C:\\c\\DiskInfo64.exe", Group::Other),
        ] {
            assert_eq!(group_of(&s(name, target)), want, "{name}");
        }
    }

    #[test]
    fn no_folder_for_a_single_program() {
        let list = || vec![s("Telegram", ""), s("Steam", ""), s("Dota 2", ""), s("7-Zip", "")];
        let p = plan(list(), &[]);
        assert_eq!(p.keys().copied().collect::<Vec<_>>(), [Group::Games, Group::Other]);
        assert_eq!(p[&Group::Games].iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Dota 2", "Steam"]);
        assert_eq!(p[&Group::Other].len(), 2);
        // папка «Общение» уже стоит — в неё можно и одного
        assert_eq!(plan(list(), &[Group::Chat])[&Group::Chat].len(), 1);
        assert_eq!(plan(list(), &[Group::Chat]).values().map(Vec::len).sum::<usize>(), 4);
        assert!(plan(vec![], &[]).is_empty());
    }
}
