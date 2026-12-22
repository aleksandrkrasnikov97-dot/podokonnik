//! Подоконник 6.1.4: настройки модов оформления (xstyle.rs) для штатной панели задач и «Пуска» Windows 11 —
//! как конструктор своей темы в 5.x (mytheme.h): основа — темы DockLike / TranslucentStartMenu из сообщества
//! Windows 11 Taskbar/Start Menu Styler, поверх — наши стили и константы. Цвет, прозрачность, скругление, кромка
//! и размеры берутся из «Оформления» (переменные стандартной темы и настройки дока), как у всех плашек Подоконника.

use std::collections::HashMap;

/// вид для модов
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// цвет фона, 0xRRGGBB
    pub color: u32,
    /// непрозрачность фона, %
    pub alpha: i32,
    /// размытие под панелью (0 — без)
    pub blur: i32,
    /// скругление, px
    pub radius: i32,
    /// кромка, px (0 — без)
    pub border: i32,
    pub border_color: u32,
    /// непрозрачность кромки, %
    pub border_alpha: i32,
    /// значки, px (как в Windows — 24)
    pub icon: i32,
    /// отступ дока от низа экрана, px
    pub gap: i32,
    /// во сколько раз увеличивается значок под мышью (1 — не увеличивается)
    pub magnify: f32,
    /// док по центру (иначе — панель во всю ширину)
    pub dock: bool,
}

/// значения «Оформления»: переменные стандартной темы (как строки) и настройки дока
pub struct Inputs<'a> {
    pub vars: &'a HashMap<String, String>,
    /// размер значков дока (настройка «Размер значков»)
    pub weg_size: u32,
    /// отступ дока от края экрана
    pub weg_margin: u32,
    /// «Во всю ширину»
    pub full_width: bool,
    /// Windows в светлой теме (для «Свой цвет» выключено)
    pub light: bool,
}

fn var_f(vars: &HashMap<String, String>, name: &str, def: f32) -> f32 {
    vars.get(name).and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(def)
}

/// «#rgb», «#rrggbb» или «#rrggbbaa» → 0xRRGGBB
pub fn parse_rgb(s: &str) -> Option<u32> {
    let h = s.trim().strip_prefix('#')?;
    let full: String = match h.len() {
        3 => h.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => h[..6].to_string(),
        _ => return None,
    };
    u32::from_str_radix(&full, 16).ok()
}

impl Look {
    pub fn from_inputs(i: &Inputs) -> Look {
        let v = i.vars;
        let custom = var_f(v, "--pk-panel-custom", 1.0) >= 0.5;
        let color = if custom {
            v.get("--pk-panel-color").and_then(|s| parse_rgb(s)).unwrap_or(0x000000)
        } else if i.light {
            0xF3F3F3
        } else {
            0x202020
        };
        let alpha = (var_f(v, "--pk-dock-alpha", 0.75).clamp(0.0, 1.0) * 100.0).round() as i32;
        // стекло, как в 5.x: размытие под полупрозрачной панелью (у совсем прозрачной фона нет вовсе)
        let blur = if alpha > 0 && alpha < 100 { 10 } else { 0 };
        let radius = (10.0 * var_f(v, "--pk-round", 1.0).clamp(0.0, 3.0)).round().clamp(0.0, 24.0) as i32;
        // вид «Стекло» — светящаяся кромка (цвет подсветки, если она включена)
        let glass = var_f(v, "--pk-style", 1.0) >= 0.5;
        let glow = var_f(v, "--pk-glow", 0.0).clamp(0.0, 1.0);
        let (border, border_color, border_alpha) = if !glass {
            (0, 0xFFFFFF, 0)
        } else if glow > 0.01 {
            let c = v.get("--pk-glow-color").and_then(|s| parse_rgb(s)).unwrap_or(0xFFFFFF);
            (1, c, (12.0 + glow * 40.0).round() as i32)
        } else {
            (1, 0xFFFFFF, 12)
        };
        // размер дока 38 — значки 25 px, как в 5.x по умолчанию
        let icon = ((i.weg_size as f32) * 25.0 / 38.0).round().clamp(16.0, 32.0) as i32;
        let gap = (i.weg_margin / 2).min(8) as i32;
        let magnify = var_f(v, "--pk-magnify", 1.0).clamp(1.0, 1.4);
        Look {
            color,
            alpha,
            blur,
            radius,
            border,
            border_color,
            border_alpha,
            icon,
            gap,
            magnify,
            dock: !i.full_width,
        }
    }

    /// фон и кромка видны — на доке есть, на чём лежать снегу
    pub fn visible(&self) -> bool {
        self.alpha >= 5 || self.blur > 0 || self.border > 0
    }

    /// светлый фон — тёмный текст в «Пуске»
    fn light_bg(&self) -> bool {
        let (r, g, b) = ((self.color >> 16) & 255, (self.color >> 8) & 255, self.color & 255);
        let l = (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.0;
        l > 0.6 && self.alpha >= 40
    }
}

/// Стекло Проводника (ebm.rs) в цветах «Оформления», как у дока: (r, g, b, непрозрачность 0..255).
/// `dark_text` — Windows в светлой теме: текст Проводника тёмный, поэтому тёмный цвет панелей туда не берём
/// (и светлый — в тёмную тему), иначе имена файлов не прочитать. `mica` — эффект сам красит фон, нужен лишь лёгкий
/// оттенок. Нижняя граница — чтобы текст читался и при совсем прозрачном доке: раньше оттенок был всегда 10 %.
pub fn explorer_tint(l: &Look, dark_text: bool, mica: bool) -> (u8, u8, u8, u8) {
    let (r, g, b) = ((l.color >> 16) & 255, (l.color >> 8) & 255, l.color & 255);
    let lum = (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.0;
    let color = match dark_text {
        true if lum < 0.55 => 0xF3F3F3,
        false if lum > 0.45 => 0x202020,
        _ => l.color,
    };
    let pct = if mica { 10 } else { l.alpha.clamp(45, 90) };
    ((color >> 16) as u8, (color >> 8) as u8, color as u8, (pct * 255 / 100) as u8)
}

/// «#AARRGGBB» для XAML
fn argb(rgb: u32, pct: i32) -> String {
    format!("#{:02X}{:06X}", pct.clamp(0, 100) * 255 / 100, rgb & 0xFF_FFFF)
}

fn brush(rgb: u32, pct: i32, blur: i32) -> String {
    if blur > 0 {
        format!("<WindhawkBlur BlurAmount=\"{blur}\" TintColor=\"{}\"/>", argb(rgb, pct))
    } else {
        format!("<SolidColorBrush Color=\"{}\"/>", argb(rgb, pct))
    }
}

/// файл настроек мода: тема-основа + константы + стили + ресурсы
struct Body {
    s: String,
    ci: usize,
    sc: usize,
    rv: usize,
}

impl Body {
    fn new(base: &str) -> Body {
        Body { s: format!("theme\t{base}\n"), ci: 0, sc: 0, rv: 0 }
    }
    fn style(&mut self, target: &str, st: &[String]) {
        let i = self.ci;
        self.ci += 1;
        self.s += &format!("controlStyles[{i}].target\t{target}\n");
        for (j, v) in st.iter().enumerate() {
            self.s += &format!("controlStyles[{i}].styles[{j}]\t{v}\n");
        }
    }
    fn constant(&mut self, c: &str) {
        self.s += &format!("styleConstants[{}]\t{c}\n", self.sc);
        self.sc += 1;
    }
    fn resvar(&mut self, c: &str) {
        self.s += &format!("themeResourceVariables[{}]\t{c}\n", self.rv);
        self.rv += 1;
    }
}

/// панель задач (как myTaskbarBody в 5.x)
pub fn taskbar_body(l: &Look) -> String {
    let fill = brush(l.color, l.alpha, l.blur);
    let stroke = format!("<SolidColorBrush Color=\"{}\"/>", argb(l.border_color, if l.border > 0 { l.border_alpha } else { 0 }));
    let mut b = Body::new(if l.dock { "DockLike" } else { "" });
    if l.dock {
        let r = l.radius.to_string();
        b.constant(&format!("DockBackground={fill}"));
        b.constant(&format!("DockTopGap={}", l.gap));
        b.constant(&format!("DockBottomGap={}", l.gap));
        // док касается низа экрана (без отступа) — скругляем только верхние углы
        let cr = if l.gap > 0 {
            r.clone()
        } else {
            format!("{{{{DockNativeAlignment==`Left`?`0,{r},0,0`:`{r},{r},0,0`}}}}")
        };
        b.style(
            "Taskbar.TaskbarFrame > Grid#RootGrid > Taskbar.TaskbarBackground > Grid",
            &[format!("CornerRadius={cr}"), format!("BorderThickness={}", l.border), format!("BorderBrush:={stroke}")],
        );
        b.style(
            "StackPanel#SystemTrayFrameGrid, Grid#SystemTrayFrameGrid",
            &[format!("CornerRadius={}", l.radius.max(4))],
        );
        // погода и проценты батареи на доке обрезаются
        b.style("Taskbar.AugmentedEntryPointButton", &["Visibility=Collapsed".into()]);
        b.style("TextBlock#BatteryTextBlock", &["Visibility=Collapsed".into()]);
    } else {
        b.style(
            "Taskbar.TaskbarFrame > Grid#RootGrid > Taskbar.TaskbarBackground > Grid > Rectangle#BackgroundFill",
            &[format!("Fill:={fill}")],
        );
        b.style(
            "Rectangle#BackgroundStroke",
            &[if l.border > 0 { format!("Fill:={stroke}") } else { "Visibility=Collapsed".into() }],
        );
    }
    // превью окон — тем же фоном
    b.style(
        "Taskbar.TaskbarBackground#HoverFlyoutBackgroundControl > Grid > Rectangle#BackgroundFill",
        &[format!("Fill:={fill}")],
    );
    // значок под мышью плавно увеличивается (как «Увеличение значков» у дока), при нажатии чуть сжимается
    if l.magnify > 1.005 {
        let m = format!("{:.2}", l.magnify);
        let mut st = vec!["RenderTransform:=<CompositeTransform/>".to_string()];
        for h in ["PointerOver", "ActivePointerOver", "InactivePointerOver", "MultiWindowPointerOver", "RequestingAttentionPointerOver"] {
            st.push(format!("RenderTransform@{h}:=<CompositeTransform ScaleX=\"{m}\" ScaleY=\"{m}\"/>"));
        }
        for p in ["Pressed", "ActivePressed", "InactivePressed", "MultiWindowPressed"] {
            st.push(format!("RenderTransform@{p}:=<CompositeTransform ScaleX=\"0.86\" ScaleY=\"0.86\"/>"));
        }
        b.style(
            "Grid#IconPanel@CommonStates > Image#Icon, Taskbar.TaskListLabeledButtonPanel#IconPanel@CommonStates > Image#Icon",
            &st,
        );
        b.s += "xsSmoothIcons\t1\n";
    }
    if l.icon != 24 {
        b.style(
            "Grid#IconPanel > Image#Icon, Taskbar.TaskListLabeledButtonPanel#IconPanel > Image#Icon",
            &[format!("Width={}", l.icon), format!("Height={}", l.icon)],
        );
        b.resvar(&format!("MediumTaskbarButtonExtent={}", l.icon + 20));
        b.resvar(&format!("SmallTaskbarButtonExtent={}", l.icon + 16));
    }
    b.s
}

/// готовые темы сообщества для панели во всю ширину (выбор «Тема панели»)
pub const CLASSIC: [&str; 3] = ["Windows7", "WinXP", "WinVista"];

/// панель задач готовой темой сообщества (Windows 7, XP, Vista) — как есть, без наших стилей; None — тема не из списка
pub fn classic_body(theme: &str) -> Option<String> {
    CLASSIC.contains(&theme).then(|| format!("theme\t{theme}\n"))
}

/// «Пуск» (как myStartBody в 5.x)
pub fn start_body(l: &Look) -> String {
    let r = l.radius.to_string();
    let mut b = Body::new("TranslucentStartMenu");
    b.constant(&format!("CommonBgBrush={}", brush(l.color, l.alpha, l.blur)));
    b.style(
        "Border#AcrylicBorder",
        &[
            format!("CornerRadius={r}"),
            format!("BorderThickness={}", l.border),
            format!(
                "BorderBrush:=<SolidColorBrush Color=\"{}\"/>",
                argb(l.border_color, if l.border > 0 { l.border_alpha } else { 0 })
            ),
        ],
    );
    b.style("Border#AppBorder, Border#AccentAppBorder", &[format!("CornerRadius={r}")]);
    b.style("Border#StartDropShadow", &[format!("CornerRadius={r}")]);
    // 6.1.4: панель поиска (начали печатать в «Пуске») — тем же стеклом
    b.style(
        "Border#TaskbarSearchBackground",
        &[format!("Background:={}", brush(l.color, l.alpha, l.blur)), "BorderThickness=0".into(), format!("CornerRadius={r}")],
    );
    b.style("Border#dropshadow", &[format!("CornerRadius={}", l.radius + 1)]);
    b.style("TextBlock#Text", &[format!("Foreground={}", if l.light_bg() { "Black" } else { "White" })]);
    b.s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs(vars: &HashMap<String, String>) -> Inputs<'_> {
        Inputs { vars, weg_size: 38, weg_margin: 8, full_width: false, light: false }
    }

    #[test]
    fn explorer_glass_follows_look_and_stays_readable() {
        let mut vars = HashMap::new();
        let l = Look::from_inputs(&inputs(&vars));
        // как у дока: чёрный 75 %; Mica сама тёмная — только лёгкий оттенок, иначе сплошной чёрный
        assert_eq!(explorer_tint(&l, false, false), (0, 0, 0, 191));
        assert_eq!(explorer_tint(&l, false, true), (0, 0, 0, 25));
        // светлая тема Windows: текст тёмный — чёрный цвет дока не берём
        assert_eq!(explorer_tint(&l, true, false), (0xF3, 0xF3, 0xF3, 191));
        // совсем прозрачный док — фон Проводника всё же есть
        vars.insert("--pk-dock-alpha".to_string(), "0".to_string());
        vars.insert("--pk-panel-color".to_string(), "#ffffff".to_string());
        let l = Look::from_inputs(&inputs(&vars));
        assert_eq!(explorer_tint(&l, false, false), (0x20, 0x20, 0x20, 114));
        assert_eq!(explorer_tint(&l, true, false), (255, 255, 255, 114));
    }

    #[test]
    fn defaults_look_like_5x_glass() {
        let vars = HashMap::new();
        let l = Look::from_inputs(&inputs(&vars));
        assert_eq!(l.color, 0x000000);
        assert_eq!(l.alpha, 75);
        assert_eq!(l.blur, 10);
        assert_eq!(l.radius, 10);
        assert_eq!((l.icon, l.gap), (25, 4));
        assert_eq!(l.border, 1);
        assert!(l.dock && l.visible());
        let tb = taskbar_body(&l);
        assert!(tb.starts_with("theme\tDockLike\n"));
        assert!(tb.contains("styleConstants[0]\tDockBackground=<WindhawkBlur BlurAmount=\"10\" TintColor=\"#BF000000\"/>\n"));
        assert!(tb.contains("styleConstants[1]\tDockTopGap=4\n"));
        assert!(tb.contains("controlStyles[0].styles[0]\tCornerRadius=10\n"));
        assert!(tb.contains("BorderBrush:=<SolidColorBrush Color=\"#1EFFFFFF\"/>"));
        assert!(tb.contains("MediumTaskbarButtonExtent=45"));
        assert!(!tb.contains("xsSmoothIcons"));
        // индексы стилей идут подряд
        for i in 0..5 {
            assert!(tb.contains(&format!("controlStyles[{i}].target\t")), "{i}");
        }
    }

    #[test]
    fn user_look() {
        let mut vars = HashMap::new();
        for (k, v) in [
            ("--pk-panel-color", "#ff8800"),
            ("--pk-dock-alpha", "0.4"),
            ("--pk-round", "2"),
            ("--pk-style", "0"),
            ("--pk-magnify", "1.2"),
        ] {
            vars.insert(k.to_string(), v.to_string());
        }
        let mut i = inputs(&vars);
        i.weg_margin = 0;
        let l = Look::from_inputs(&i);
        assert_eq!((l.color, l.alpha, l.radius, l.border, l.gap), (0xFF8800, 40, 20, 0, 0));
        let tb = taskbar_body(&l);
        assert!(tb.contains("TintColor=\"#66FF8800\""));
        // без отступа снизу — скруглены только верхние углы
        assert!(tb.contains("CornerRadius={{DockNativeAlignment==`Left`?`0,20,0,0`:`20,20,0,0`}}"));
        assert!(tb.contains("ScaleX=\"1.20\""));
        assert!(tb.contains("xsSmoothIcons\t1\n"));
        let sm = start_body(&l);
        assert!(sm.starts_with("theme\tTranslucentStartMenu\n"));
        assert!(sm.contains("Border#TaskbarSearchBackground\n"));
        assert!(sm.contains("Background:=<WindhawkBlur BlurAmount=\"10\" TintColor=\"#66FF8800\"/>"));
        assert!(sm.contains("Foreground=White"));
    }

    #[test]
    fn windows_colors_and_full_width() {
        let mut vars = HashMap::new();
        vars.insert("--pk-panel-custom".into(), "0".into());
        vars.insert("--pk-dock-alpha".into(), "1".into());
        let mut i = inputs(&vars);
        i.light = true;
        i.full_width = true;
        let l = Look::from_inputs(&i);
        assert_eq!((l.color, l.alpha, l.blur), (0xF3F3F3, 100, 0));
        let tb = taskbar_body(&l);
        assert!(tb.starts_with("theme\t\n"));
        assert!(tb.contains("Rectangle#BackgroundFill\ncontrolStyles[0].styles[0]\tFill:=<SolidColorBrush Color=\"#FFF3F3F3\"/>"));
        assert!(start_body(&l).contains("Foreground=Black"));
    }

    #[test]
    fn classic_themes() {
        assert_eq!(classic_body("Windows7").as_deref(), Some("theme\tWindows7\n"));
        assert_eq!(classic_body("WinXP").as_deref(), Some("theme\tWinXP\n"));
        assert_eq!(classic_body(""), None);
        assert_eq!(classic_body("theme\tx\nunload\t1"), None);
    }

    #[test]
    fn invisible_dock_and_colors() {
        let mut vars = HashMap::new();
        vars.insert("--pk-dock-alpha".into(), "0".into());
        vars.insert("--pk-style".into(), "0".into());
        let l = Look::from_inputs(&inputs(&vars));
        assert!(!l.visible());
        assert_eq!(parse_rgb("#abc"), Some(0xAABBCC));
        assert_eq!(parse_rgb("#11223344"), Some(0x112233));
        assert_eq!(parse_rgb("red"), None);
    }
}
