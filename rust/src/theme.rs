//! Палитры девяти тем Tishora. «Тёмная» и «Светлая» — строго монохромные
//! (только оттенки серого, без цветного тона), остальные семь мягко тонируют
//! фон, панели, границы и дорожки плеера, оставаясь спокойными и читаемыми.

use eframe::egui::Color32;

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// Монохромная тема: все цвета палитры имеют R = G = B, а цветные акценты
    /// интерфейса и Liquid Glass для неё отключаются.
    pub mono: bool,
    pub bg: Color32,
    pub bg2: Color32,
    pub surface: Color32,
    pub surface2: Color32,
    pub surface3: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub track: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub text3: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    pub on_accent: Color32,
}

/// Акцентные цвета режима Liquid Glass: спокойные варианты, различимые на тёмном фоне.
pub const GLASS_SWATCHES: [(&str, u32); 10] = [
    ("Мята", 0x8fe0c0),
    ("Лёд", 0x8ec9f0),
    ("Лаванда", 0xb9a3f2),
    ("Розовый", 0xe9a0c2),
    ("Коралл", 0xf18f83),
    ("Янтарь", 0xe8b86f),
    ("Лимон", 0xd4d875),
    ("Лайм", 0x9bd77f),
    ("Океан", 0x72c8cf),
    ("Серебро", 0xc3cbd2),
];

pub fn hex(v: u32) -> Color32 {
    Color32::from_rgb(((v >> 16) & 255) as u8, ((v >> 8) & 255) as u8, (v & 255) as u8)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    rgba_mix(a, b, t)
}

/// Возвращает непредумноженные RGB-компоненты цвета (egui хранит цвет с умноженной альфой).
fn unmultiplied(c: Color32) -> (u8, u8, u8) {
    let a = c.a();
    if a == 0 {
        return (0, 0, 0);
    }
    if a == 255 {
        return (c.r(), c.g(), c.b());
    }
    let k = 255.0 / a as f32;
    (
        (c.r() as f32 * k).round().clamp(0.0, 255.0) as u8,
        (c.g() as f32 * k).round().clamp(0.0, 255.0) as u8,
        (c.b() as f32 * k).round().clamp(0.0, 255.0) as u8,
    )
}

pub fn alpha(c: Color32, a: f32) -> Color32 {
    let (r, g, b) = unmultiplied(c);
    Color32::from_rgba_unmultiplied(r, g, b, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Убирает прозрачность цвета. Нужно для текста и иконок поверх плотных заливок:
/// в Liquid Glass `bg`/`surface` полупрозрачные, и если использовать их как цвет текста,
/// надпись почти исчезает на кнопке.
pub fn opaque(c: Color32) -> Color32 {
    let (r, g, b) = unmultiplied(c);
    Color32::from_rgb(r, g, b)
}

fn linear_channel(v: u8) -> f32 {
    let s = v as f32 / 255.0;
    if s <= 0.03928 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance(c: Color32) -> f32 {
    0.2126 * linear_channel(c.r()) + 0.7152 * linear_channel(c.g()) + 0.0722 * linear_channel(c.b())
}

fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Контрастный цвет текста/иконки для указанной заливки: тёмный на светлой, белый на тёмной.
pub fn readable_on(bg: Color32) -> Color32 {
    let dark = Color32::from_rgb(0x0d, 0x13, 0x18);
    if contrast_ratio(bg, dark) >= contrast_ratio(bg, Color32::WHITE) {
        dark
    } else {
        Color32::WHITE
    }
}

/// Для светлых тем пастельный акцент стекла почти сливается с белыми панелями.
/// Затемняем его к цвету текста, пока контраст с белым не станет не ниже 4.5:1.
pub fn readable_accent(tint: Color32, text: Color32) -> Color32 {
    if contrast_ratio(tint, Color32::WHITE) >= 4.5 {
        return tint;
    }
    for i in 1..=16 {
        let c = mix(tint, text, i as f32 * 0.05);
        if contrast_ratio(c, Color32::WHITE) >= 4.5 {
            return c;
        }
    }
    mix(tint, text, 0.8)
}

fn rgba_mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(
        f(a.r(), b.r()),
        f(a.g(), b.g()),
        f(a.b(), b.b()),
        f(a.a(), b.a()),
    )
}

/// Мягкие панели Liquid Glass: полупрозрачные поверхности, оттенок выбранного
/// акцента и аккуратные волосяные границы. Для монохромных тем цветной оттенок
/// не добавляется — стекло остаётся серым, а акцент чёрный или белый.
///
/// `matte` (0..100, «Матовость») — плотность и матовость панелей: чем выше,
/// тем непрозрачнее и светлее стекло (в тёмных темах) и меньше сквозь него
/// виден фон. `blur` (0..100, «Выразительность») — насыщенность оттенка:
/// чем выше, тем сильнее стекло и акценты окрашены выбранным тоном (в
/// монохромных темах — тем заметнее контраст стеклянных панелей).
pub fn liquid_glass(mut base: Palette, color_index: u8, matte: u8, blur: u8) -> Palette {
    let dark_glass = base.dark;
    let mono = base.mono;
    let orig_bg = base.bg;
    let orig_text = base.text;
    let tint = if mono {
        base.accent
    } else {
        GLASS_SWATCHES
            .get(color_index as usize)
            .map(|(_, value)| hex(*value))
            .unwrap_or(base.accent)
    };
    let orig_accent2 = base.accent2;
    let matte_f = matte.min(100) as f32 / 100.0;
    let express_f = blur.min(100) as f32 / 100.0;
    // Прозрачность: от почти прозрачного стекла (0) до плотных панелей (100).
    let alpha_of = |offset: i16| -> u8 {
        (186.0 + 60.0 * matte_f + offset as f32)
            .round()
            .clamp(160.0, 252.0) as u8
    };
    // «Молоко» матовости: светлая дымка для тёмных тем и тёмная — для светлых.
    let milk = if dark_glass {
        mix(Color32::WHITE, tint, 0.30)
    } else {
        mix(Color32::BLACK, tint, 0.30)
    };
    // Сначала цветной оттенок (выразительность), затем матовая дымка
    // (матовость). Альфа задаётся отдельно, уже готовому цвету.
    let glass = |c: Color32, tint_amt: f32, frost_amt: f32| -> Color32 {
        let t = mix(c, tint, tint_amt * express_f);
        mix(t, milk, frost_amt * matte_f)
    };
    base.bg = translucent(glass(base.bg, 0.05, 0.03), alpha_of(0));
    base.bg2 = translucent(glass(base.bg2, 0.06, 0.035), alpha_of(3));
    base.surface = translucent(glass(base.surface, 0.09, 0.05), alpha_of(6));
    base.surface2 = translucent(glass(base.surface2, 0.10, 0.055), alpha_of(8));
    base.surface3 = translucent(glass(base.surface3, 0.11, 0.06), alpha_of(10));
    base.track = translucent(glass(base.track, 0.20, 0.05), alpha_of(-8));

    // Тонкие волосяные линии вместо светящихся кромок. Цвета непрозрачные:
    // полупрозрачный светлый штрих рендерер egui высветляет сильнее задуманного,
    // и рамка начинает «светиться».
    base.border = mix(orig_bg, orig_text, 0.11);
    base.border_strong = mix(orig_bg, orig_text, 0.23);

    if mono {
        // Чёрно-белые темы не получают цветной акцент даже в мягком режиме.
        base.accent = if dark_glass { Color32::WHITE } else { Color32::BLACK };
        base.on_accent = if dark_glass { Color32::BLACK } else { Color32::WHITE };
    } else if dark_glass {
        // Выразительность управляет и насыщенностью акцента: от мягкого
        // приглушённого тона до чистого оттенка выбранного стекла.
        let soft = mix(tint, orig_text, 0.45);
        base.accent = mix(soft, tint, express_f);
        base.accent2 = mix(base.accent, Color32::WHITE, 0.25);
        base.on_accent = readable_on(base.accent);
    } else {
        let soft = mix(tint, orig_text, 0.45);
        let acc = mix(soft, tint, express_f);
        base.accent = readable_accent(acc, base.text);
        base.accent2 = readable_accent(mix(acc, orig_accent2, 0.35), base.text);
        base.on_accent = readable_on(base.accent);
    }
    base
}

fn translucent(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

impl Palette {
    /// Плавный переход между палитрами при смене темы.
    pub fn lerp(a: &Palette, b: &Palette, t: f32) -> Palette {
        let t = t.clamp(0.0, 1.0);
        let m = |x: Color32, y: Color32| mix(x, y, t);
        Palette {
            dark: if t >= 0.5 { b.dark } else { a.dark },
            mono: if t >= 0.5 { b.mono } else { a.mono },
            bg: m(a.bg, b.bg),
            bg2: m(a.bg2, b.bg2),
            surface: m(a.surface, b.surface),
            surface2: m(a.surface2, b.surface2),
            surface3: m(a.surface3, b.surface3),
            border: m(a.border, b.border),
            border_strong: m(a.border_strong, b.border_strong),
            track: m(a.track, b.track),
            text: m(a.text, b.text),
            text2: m(a.text2, b.text2),
            text3: m(a.text3, b.text3),
            accent: m(a.accent, b.accent),
            accent2: m(a.accent2, b.accent2),
            on_accent: m(a.on_accent, b.on_accent),
        }
    }
}

/// «Тёмная» — основная тема: чистый чёрный фон, белый текст и акцент, без цветного тона.
fn dark_mono() -> Palette {
    Palette {
        dark: true,
        mono: true,
        bg: hex(0x000000),
        bg2: hex(0x080808),
        surface: hex(0x0e0e0e),
        surface2: hex(0x151515),
        surface3: hex(0x1e1e1e),
        border: hex(0x262626),
        border_strong: hex(0x3d3d3d),
        track: hex(0x242424),
        text: hex(0xffffff),
        text2: hex(0xa8a8a8),
        text3: hex(0x808080),
        accent: hex(0xffffff),
        accent2: hex(0xd4d4d4),
        on_accent: hex(0x000000),
    }
}

/// «Светлая» — противоположность «Тёмной»: белый фон, чёрный текст и акцент.
fn light_mono() -> Palette {
    Palette {
        dark: false,
        mono: true,
        bg: hex(0xffffff),
        bg2: hex(0xf6f6f6),
        surface: hex(0xffffff),
        surface2: hex(0xf1f1f1),
        surface3: hex(0xe5e5e5),
        border: hex(0xdcdcdc),
        border_strong: hex(0xbdbdbd),
        track: hex(0xe2e2e2),
        text: hex(0x000000),
        text2: hex(0x555555),
        text3: hex(0x6e6e6e),
        accent: hex(0x000000),
        accent2: hex(0x333333),
        on_accent: hex(0xffffff),
    }
}

pub fn palette(name: &str) -> Palette {
    match name {
        "light" | "minimal" => light_mono(),
        // Aurora — тихий прохладный бирюзово-синий.
        "aurora" => Palette {
            dark: true,
            mono: false,
            bg: hex(0x070c0e),
            bg2: hex(0x0b1214),
            surface: hex(0x0f1719),
            surface2: hex(0x151f22),
            surface3: hex(0x1c292c),
            border: hex(0x223135),
            border_strong: hex(0x30464b),
            track: hex(0x223236),
            text: hex(0xeef4f4),
            text2: hex(0xa2b3b7),
            text3: hex(0x7b9196),
            accent: hex(0x8fd5c4),
            accent2: hex(0x95c1e6),
            on_accent: hex(0x06120f),
        },
        // Nebula — лавандовые сумерки с мягким розовым вторым акцентом.
        "nebula" => Palette {
            dark: true,
            mono: false,
            bg: hex(0x0a0910),
            bg2: hex(0x100e18),
            surface: hex(0x14111e),
            surface2: hex(0x1b1728),
            surface3: hex(0x231f32),
            border: hex(0x2c2740),
            border_strong: hex(0x40395a),
            track: hex(0x2b2640),
            text: hex(0xf0eef7),
            text2: hex(0xaaa4c0),
            text3: hex(0x8780a0),
            accent: hex(0xb8a6ef),
            accent2: hex(0xdfa8d1),
            on_accent: hex(0x0d0a16),
        },
        // Neon — сдержанный розовый неон с холодным голубым отливом.
        "neon" => Palette {
            dark: true,
            mono: false,
            bg: hex(0x0b080c),
            bg2: hex(0x110d13),
            surface: hex(0x161118),
            surface2: hex(0x1e1721),
            surface3: hex(0x281f2b),
            border: hex(0x322737),
            border_strong: hex(0x47384e),
            track: hex(0x312736),
            text: hex(0xf4f0f5),
            text2: hex(0xb3a8b8),
            text3: hex(0x8f8395),
            accent: hex(0xe796bb),
            accent2: hex(0x8fc2d8),
            on_accent: hex(0x190a12),
        },
        // Vinyl — тёплый янтарь и дерево.
        "vinyl" => Palette {
            dark: true,
            mono: false,
            bg: hex(0x0b0907),
            bg2: hex(0x110e0b),
            surface: hex(0x17130f),
            surface2: hex(0x1f1914),
            surface3: hex(0x281f18),
            border: hex(0x33271d),
            border_strong: hex(0x483727),
            track: hex(0x32251b),
            text: hex(0xf4eee6),
            text2: hex(0xb6a797),
            text3: hex(0x917f6f),
            accent: hex(0xdca770),
            accent2: hex(0xd69188),
            on_accent: hex(0x180f08),
        },
        // Sakura — светлая пудрово-розовая тема с ягодным акцентом.
        "sakura" => Palette {
            dark: false,
            mono: false,
            bg: hex(0xfbf7f8),
            bg2: hex(0xf6eef0),
            surface: hex(0xfffdfd),
            surface2: hex(0xf6edef),
            surface3: hex(0xeddfe3),
            border: hex(0xe8d7dc),
            border_strong: hex(0xd3b9c1),
            track: hex(0xeadde0),
            text: hex(0x241a1f),
            text2: hex(0x66535c),
            text3: hex(0x7c6771),
            accent: hex(0xac335a),
            accent2: hex(0x85519a),
            on_accent: hex(0xffffff),
        },
        // Cyber — холодный бирюзово-стальной.
        "cyber" => Palette {
            dark: true,
            mono: false,
            bg: hex(0x070b0d),
            bg2: hex(0x0b1114),
            surface: hex(0x0f1619),
            surface2: hex(0x151f23),
            surface3: hex(0x1c292e),
            border: hex(0x213136),
            border_strong: hex(0x2f464c),
            track: hex(0x223237),
            text: hex(0xebf3f5),
            text2: hex(0x9db0b7),
            text3: hex(0x788e96),
            accent: hex(0x74d3e2),
            accent2: hex(0x94a4ea),
            on_accent: hex(0x061114),
        },
        // Sunset — светлый тёплый закат: терракота и охра.
        "sunset" => Palette {
            dark: false,
            mono: false,
            bg: hex(0xfcf8f3),
            bg2: hex(0xf7efe6),
            surface: hex(0xfffdfb),
            surface2: hex(0xf5ece2),
            surface3: hex(0xecdfd1),
            border: hex(0xe6d7c7),
            border_strong: hex(0xd1bca7),
            track: hex(0xe9dccd),
            text: hex(0x281c14),
            text2: hex(0x665341),
            text3: hex(0x786351),
            accent: hex(0xa84620),
            accent2: hex(0x8c5f1f),
            on_accent: hex(0xffffff),
        },
        // Тёмная (основная) и запасной вариант для неизвестного имени.
        _ => dark_mono(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [&str; 9] = ["dark", "light", "aurora", "nebula", "neon", "vinyl", "sakura", "cyber", "sunset"];

    fn fields(p: &Palette) -> [Color32; 14] {
        [
            p.bg, p.bg2, p.surface, p.surface2, p.surface3, p.border, p.border_strong, p.track, p.text,
            p.text2, p.text3, p.accent, p.accent2, p.on_accent,
        ]
    }

    fn is_gray(c: Color32) -> bool {
        c.r() == c.g() && c.g() == c.b()
    }

    #[test]
    fn dark_and_light_are_monochrome_opposites() {
        let dark = palette("dark");
        let light = palette("light");
        assert!(dark.dark && !light.dark);
        assert!(dark.mono && light.mono);
        assert_eq!(dark.bg, hex(0x000000));
        assert_eq!(dark.text, hex(0xffffff));
        assert_eq!(dark.accent, hex(0xffffff));
        assert_eq!(dark.on_accent, hex(0x000000));
        assert_eq!(light.bg, hex(0xffffff));
        assert_eq!(light.text, hex(0x000000));
        assert_eq!(light.accent, hex(0x000000));
        assert_eq!(light.on_accent, hex(0xffffff));
        assert_eq!(dark.text, light.bg);
        assert_eq!(light.text, dark.bg);
        assert_eq!(dark.accent, light.bg);
        assert_eq!(light.accent, dark.bg);
        // Старый идентификатор minimal без режима — светлая монохромная тема.
        assert_eq!(palette("minimal").bg, light.bg);
        assert_eq!(palette("unknown-theme").bg, dark.bg);
    }

    #[test]
    fn mono_themes_stay_grayscale_in_dense_and_glass_modes() {
        for name in ["dark", "light"] {
            let base = palette(name);
            let mut variants = vec![base];
            for (matte, blur) in [(0, 0), (35, 55), (100, 0), (0, 100), (100, 100)] {
                for idx in [0, 5, 9, 10] {
                    variants.push(liquid_glass(base, idx, matte, blur));
                }
            }
            for p in &variants {
                assert!(p.mono, "{name}: тема должна оставаться монохромной");
                for c in fields(p) {
                    assert!(is_gray(c), "{name}: цвет {:?} содержит цветной оттенок", c);
                }
            }
            let glass = liquid_glass(base, 0, 40, 40);
            assert!(glass.bg.a() < 255);
            assert_eq!(glass.accent, base.accent);
            assert_eq!(glass.on_accent, base.on_accent);
        }
        let mid = Palette::lerp(&palette("dark"), &palette("light"), 0.5);
        for c in fields(&mid) {
            assert!(is_gray(c));
        }
    }

    #[test]
    fn all_themes_are_readable() {
        for name in ALL {
            let p = palette(name);
            for (label, fg, bg) in [
                ("text/bg", p.text, p.bg),
                ("text/surface", p.text, p.surface),
                ("text2/surface", p.text2, p.surface),
                ("text2/surface2", p.text2, p.surface2),
                ("text3/surface", p.text3, p.surface),
                ("accent/surface", p.accent, p.surface),
                ("on_accent/accent", p.on_accent, p.accent),
            ] {
                assert!(
                    contrast_ratio(fg, bg) >= 4.5,
                    "{name}: низкий контраст {label}: {:.2}",
                    contrast_ratio(fg, bg)
                );
            }
            assert!(contrast_ratio(p.text, p.bg) >= 7.0, "{name}: основной текст должен быть контрастным");
        }
    }

    #[test]
    fn themes_tint_surfaces_not_only_accent() {
        let a = palette("aurora");
        let n = palette("nebula");
        let v = palette("vinyl");
        assert_ne!(a.bg, n.bg);
        assert_ne!(a.surface, v.surface);
        assert_ne!(a.border, v.border);
        assert_ne!(a.track, n.track);
        assert_ne!(a.accent, n.accent);
        let s = palette("sakura");
        let u = palette("sunset");
        assert!(!s.dark && !u.dark);
        assert_ne!(s.bg, u.bg);
        assert!(a.dark && n.dark && v.dark);
        assert!(!a.mono && !s.mono);
    }

    #[test]
    fn lerp_reaches_target() {
        let a = palette("aurora");
        let b = palette("sunset");
        let end = Palette::lerp(&a, &b, 1.0);
        assert_eq!(end.bg, b.bg);
        assert_eq!(end.accent, b.accent);
        assert_eq!(end.dark, b.dark);
        assert_eq!(end.mono, b.mono);
        let mid = Palette::lerp(&a, &b, 0.5);
        assert_ne!(mid.bg, a.bg);
        assert_ne!(mid.bg, b.bg);
    }

    #[test]
    fn glass_presets_keep_moderate_transparency_and_distinct_accents() {
        let base = palette("aurora");
        let mint = liquid_glass(base, 0, 35, 100);
        let ocean = liquid_glass(base, 8, 35, 100);
        let clear = liquid_glass(base, 0, 0, 100);
        let frosted = liquid_glass(base, 0, 100, 0);
        assert!(frosted.bg.a() > clear.bg.a());
        assert!(frosted.surface.a() > clear.surface.a());
        assert!(clear.bg.a() >= 170 && frosted.bg.a() <= 252);
        assert!(frosted.bg.a() < 255, "стекло должно оставаться полупрозрачным");
        assert!(clear.bg.a() < 255);
        assert_ne!(mint.accent, ocean.accent);
        assert_eq!(mint.accent, hex(GLASS_SWATCHES[0].1));
        assert_eq!(mint.text, base.text);
        assert_eq!(liquid_glass(base, 10, 35, 100).accent, base.accent);
    }

    #[test]
    fn glass_matte_and_expressiveness_visibly_change_the_glass() {
        for name in ["dark", "light", "aurora", "sakura"] {
            let base = palette(name);
            let clear = liquid_glass(base, 0, 0, 50);
            let dense = liquid_glass(base, 0, 100, 50);
            assert!(
                dense.bg.a() >= clear.bg.a() + 30,
                "{name}: матовость должна заметно менять прозрачность"
            );
            assert!(dense.surface.a() >= clear.surface.a() + 30);
            assert_ne!(dense.surface, clear.surface, "{name}: матовость должна менять тон панелей");
            let calm = liquid_glass(base, 0, 50, 0);
            let vivid = liquid_glass(base, 0, 50, 100);
            assert_ne!(vivid.surface, calm.surface, "{name}: выразительность должна менять тон стекла");
            assert_ne!(vivid.bg, calm.bg);
            if !base.mono {
                assert_ne!(
                    vivid.accent, calm.accent,
                    "{name}: выразительность должна менять насыщенность акцента"
                );
            }
        }
    }

    #[test]
    fn glass_keeps_text_readable_on_light_accents() {
        let light = palette("light");
        // В «Светлой» теме цветной оттенок не применяется: акцент остаётся чёрным.
        let std = liquid_glass(light, 0, 35, 55);
        assert_eq!(std.accent, light.accent);
        assert_eq!(std.on_accent, Color32::WHITE);

        // В тёмной цветной теме пастельная мята остаётся светлой, а иконки на ней — тёмные.
        let dark_base = palette("aurora");
        let dark_mint = liquid_glass(dark_base, 0, 35, 100);
        assert_eq!(dark_mint.accent, hex(GLASS_SWATCHES[0].1));
        assert!(relative_luminance(dark_mint.on_accent) < 0.2);
        assert!(contrast_ratio(dark_mint.accent, dark_mint.on_accent) >= 4.5);
        for express in [0, 35, 100] {
            let muted = liquid_glass(dark_base, 0, 35, express);
            assert!(contrast_ratio(muted.accent, muted.on_accent) >= 4.5);
        }

        // В светлой цветной теме Sakura пастельный акцент затемняется до читаемого.
        let sakura = liquid_glass(palette("sakura"), 0, 35, 55);
        assert!(contrast_ratio(sakura.accent, Color32::WHITE) >= 4.5);
        assert!(contrast_ratio(sakura.accent, sakura.on_accent) >= 4.0);
        assert_eq!(opaque(alpha(Color32::WHITE, 0.2)), Color32::WHITE);
    }
}
