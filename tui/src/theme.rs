//! Темка
use cursive::style::{BorderStyle, Color, ColorStyle, Effect, Palette, Rgb, Style};
use cursive::theme::Theme;

pub struct Scheme {
    pub bg: Rgb,
    pub surface: Rgb,
    pub fg: Rgb,
    pub dim: Rgb,
    pub accent: Rgb,
    pub accent2: Rgb,
    pub ok: Rgb,
    pub warn: Rgb,
    pub err: Rgb,
    pub shadow: Rgb,
}

const fn rgb(hex: u32) -> Rgb {
    Rgb::from_u32(hex)
}

pub const SCHEMES: &[Scheme] = &[
    Scheme {
        bg: rgb(0x0f111a),
        surface: rgb(0x1c2030),
        fg: rgb(0xc8d3f5),
        dim: rgb(0x99a5c5),
        accent: rgb(0x4fd6be),
        accent2: rgb(0xc099ff),
        ok: rgb(0x9ece6a),
        warn: rgb(0xffc777),
        err: rgb(0xff5f7e),
        shadow: rgb(0x05060a),
    },
    Scheme {
        bg: rgb(0x1d2021),
        surface: rgb(0x32302f),
        fg: rgb(0xebdbb2),
        dim: rgb(0x7c6f64),
        accent: rgb(0xfabd2f),
        accent2: rgb(0xfe8019),
        ok: rgb(0xb8bb26),
        warn: rgb(0xfabd2f),
        err: rgb(0xfb4934),
        shadow: rgb(0x101010),
    },
    Scheme {
        bg: rgb(0xf4f1ea),
        surface: rgb(0xffffff),
        fg: rgb(0x2e3440),
        dim: rgb(0xa7adba),
        accent: rgb(0x3b6fd4),
        accent2: rgb(0xb0429c),
        ok: rgb(0x3f9142),
        warn: rgb(0xc27c0e),
        err: rgb(0xd03a3a),
        shadow: rgb(0xc9c4b8),
    },
    Scheme {
        bg: rgb(0x1a1033),
        surface: rgb(0x2a1b4d),
        fg: rgb(0xf0e6ff),
        dim: rgb(0x6b5a9c),
        accent: rgb(0xff4fd8),
        accent2: rgb(0x36e0ff),
        ok: rgb(0x72f1b8),
        warn: rgb(0xfede5d),
        err: rgb(0xfe4450),
        shadow: rgb(0x0c0718),
    },
];

pub fn theme() -> Theme {
    SCHEMES[0].theme()
}

impl Scheme {
    pub fn theme(&self) -> Theme {
        use cursive::style::PaletteColor::*;
        use cursive::style::PaletteStyle;

        let mut palette = Palette::default();
        palette[Background] = self.bg.into();
        palette[Shadow] = self.shadow.into();
        palette[View] = self.surface.into();
        palette[Primary] = self.fg.into();
        palette[Secondary] = self.dim.into();
        palette[Tertiary] = self.dim.into();
        palette[TitlePrimary] = self.accent.into();
        palette[TitleSecondary] = self.accent2.into();
        palette[Highlight] = self.accent.into();
        palette[HighlightInactive] = self.dim.into();
        palette[HighlightText] = self.bg.into();

        palette.set_color("showcase.accent", self.accent.into());
        palette.set_color("showcase.accent2", self.accent2.into());
        palette.set_color("showcase.dim", self.dim.into());
        palette.set_color("showcase.surface", self.surface.into());
        palette.set_color("showcase.ok", self.ok.into());
        palette.set_color("showcase.warn", self.warn.into());
        palette.set_color("showcase.err", self.err.into());

        let field = Style::from(ColorStyle::new(Color::from(self.fg), Color::from(self.bg)));
        palette[PaletteStyle::EditableText] = field;
        palette[PaletteStyle::EditableTextInactive] = field;
        palette[PaletteStyle::EditableTextCursor] = field.combine(Effect::Reverse);
        palette[PaletteStyle::TitlePrimary] =
            Style::from(ColorStyle::title_primary()).combine(Effect::Bold);

        Theme {
            shadow: false,
            borders: BorderStyle::Simple,
            palette,
        }
    }
}
