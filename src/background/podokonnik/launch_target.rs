//! Подоконник 6.1.4: что именно запускаем из дока или «Пуска» — чтобы узнать окно программы, даже если оно
//! открылось в процессе, который уже работал (Проводник, Telegram из трея, приложения из Store).

const APPS_FOLDER: &str = "shell:appsfolder\\";
const SETTINGS_UMID: &str = "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";

/// По чему узнаём окно: umid и имя .exe (в нижнем регистре). Пусто — неизвестно (ссылка, документ).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Target {
    pub umid: Option<String>,
    pub exe: Option<String>,
}

/// «shell:AppsFolder\X» → X
pub fn app_id(program: &str) -> Option<&str> {
    let head = program.get(..APPS_FOLDER.len())?;
    head.eq_ignore_ascii_case(APPS_FOLDER).then(|| &program[APPS_FOLDER.len()..])
}

fn exe_name(path: &str) -> Option<String> {
    let name = path.trim_matches('"').rsplit(['\\', '/']).next()?.to_lowercase();
    name.ends_with(".exe").then_some(name)
}

impl Target {
    /// `is_dir` — папка (её открывает Проводник); `item` — umid и .exe ярлыка из «Пуска», если он нашёлся
    pub fn new(program: &str, is_dir: bool, item: Option<(Option<String>, Option<String>)>) -> Self {
        let (item_umid, item_exe) = item.unwrap_or_default();
        let umid = match app_id(program) {
            Some(id) => Some(id.to_lowercase()),
            None if program.to_lowercase().starts_with("ms-settings:") => Some(SETTINGS_UMID.into()),
            None => item_umid.map(|u| u.to_lowercase()),
        };
        let exe = if is_dir {
            Some("explorer.exe".into())
        } else {
            item_exe.as_deref().and_then(exe_name).or_else(|| exe_name(program))
        };
        Self { umid, exe }
    }

    pub fn is_known(&self) -> bool {
        self.umid.is_some() || self.exe.is_some()
    }

    pub fn matches(&self, umid: Option<&str>, exe: Option<&str>) -> bool {
        let same_umid = self.umid.is_some() && self.umid == umid.map(str::to_lowercase);
        let same_exe = self.exe.is_some() && self.exe == exe.and_then(exe_name);
        same_umid || same_exe
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explorer_and_folders() {
        for t in [
            Target::new(r"C:\Windows\explorer.exe", false, None),
            Target::new(r"D:\Игры", true, None),
        ] {
            assert!(t.matches(Some("Microsoft.Windows.Explorer"), Some(r"C:\WINDOWS\Explorer.EXE")));
            assert!(!t.matches(None, Some(r"C:\Windows\notepad.exe")));
        }
    }

    #[test]
    fn running_app_from_the_tray() {
        let item = (Some("Telegram.TelegramDesktop".into()), Some(r"C:\Users\u\Telegram Desktop\Telegram.exe".into()));
        let t = Target::new(r"shell:AppsFolder\Telegram.TelegramDesktop", false, Some(item));
        assert!(t.matches(None, Some(r"C:\Users\u\Telegram Desktop\Telegram.exe")));
        assert!(t.matches(Some("telegram.telegramdesktop"), None));
        assert!(!t.matches(Some("Other"), Some(r"C:\other.exe")));
    }

    #[test]
    fn store_app_lives_in_a_shared_host() {
        let t = Target::new(r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", false, None);
        assert!(t.matches(Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), Some(r"C:\Windows\System32\ApplicationFrameHost.exe")));
        assert!(!t.matches(Some("Microsoft.Paint_8wekyb3d8bbwe!App"), Some(r"C:\Windows\System32\ApplicationFrameHost.exe")));
        assert!(Target::new("ms-settings:network", false, None).matches(Some(SETTINGS_UMID), None));
    }

    #[test]
    fn links_and_documents_are_unknown() {
        for p in ["https://t.me/x", r"C:\a\письмо.docx", r"C:\x.lnk", "", "привет"] {
            let t = Target::new(p, false, None);
            assert!(!t.is_known(), "{p}");
            assert!(!t.matches(None, None) && !t.matches(Some("a"), Some("b.exe")));
        }
        assert_eq!(app_id(r"SHELL:appsFolder\MSEdge"), Some("MSEdge"));
        assert_eq!(app_id("shell:Downloads"), None);
    }
}
