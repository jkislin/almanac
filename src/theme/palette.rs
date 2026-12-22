//! The app's colors in light and dark mode.

use eframe::egui::{Color32, CornerRadius, Shadow, Stroke, Ui, Visuals};

/// The deep green behind the feature panels, and the text colors that sit on it. The panels look
/// the same in light and dark mode, so these don't change with the theme.
pub const FOREST: Color32 = Color32::from_rgb(26, 55, 44);
pub const ON_FOREST: Color32 = Color32::from_rgb(250, 248, 232);
pub const ON_FOREST_MUTED: Color32 = Color32::from_rgb(193, 211, 196);

/// The colors that change between light and dark mode. Screens get the ones in use with [`colors`].
pub struct Palette {
    /// Whether egui should start from its own dark or light look.
    dark: bool,
    /// The page behind everything.
    pub paper: Color32,
    /// Cards, the top bar and buttons.
    pub card: Color32,
    /// Main text.
    pub ink: Color32,
    /// Secondary text.
    pub muted: Color32,
    /// Borders and dividers.
    pub line: Color32,
    /// The accent: kickers, icons, selections and map pins.
    pub green: Color32,
    /// A pale wash of the accent, behind badges and hovered or selected controls.
    pub mint: Color32,
    /// Warm, cool and wet accents for temperatures and rain, each with a tint for card backgrounds.
    pub hot: Color32,
    pub cold: Color32,
    pub wet: Color32,
    pub hot_tint: Color32,
    pub cold_tint: Color32,
    pub wet_tint: Color32,
    /// The shadow under pop-ups.
    pub shadow: Color32,
    pub map: MapColors,
}

pub struct MapColors {
    pub water: Color32,
    pub land: Color32,
    pub coast: Color32,
    pub borders: Color32,
    /// The faint meridians and parallels.
    pub grid: Color32,
    /// The ocean names, such as "PACIFIC".
    pub ocean_names: Color32,
}

impl Palette {
    pub const LIGHT: Self = Self {
        dark: false,
        paper: Color32::from_rgb(246, 245, 238),
        card: Color32::from_rgb(255, 254, 249),
        ink: Color32::from_rgb(30, 48, 38),
        muted: Color32::from_rgb(81, 100, 87),
        line: Color32::from_rgb(217, 224, 211),
        green: Color32::from_rgb(38, 93, 70),
        mint: Color32::from_rgb(230, 238, 225),
        hot: Color32::from_rgb(143, 64, 47),
        cold: Color32::from_rgb(48, 90, 117),
        wet: Color32::from_rgb(58, 99, 73),
        hot_tint: Color32::from_rgb(248, 235, 226),
        cold_tint: Color32::from_rgb(232, 240, 245),
        wet_tint: Color32::from_rgb(232, 241, 228),
        shadow: Color32::from_black_alpha(25),
        map: MapColors {
            water: Color32::from_rgb(229, 239, 235),
            land: Color32::from_rgb(205, 222, 201),
            coast: Color32::from_rgb(163, 188, 166),
            borders: Color32::from_rgb(171, 193, 172),
            grid: Color32::from_rgba_premultiplied(43, 65, 49, 75),
            ocean_names: Color32::from_rgb(94, 120, 106),
        },
    };

    /// Near-black green surfaces with the same hues as the light theme, and brighter accents.
    pub const DARK: Self = Self {
        dark: true,
        paper: Color32::from_rgb(16, 25, 21),
        card: Color32::from_rgb(23, 35, 29),
        ink: Color32::from_rgb(232, 238, 228),
        muted: Color32::from_rgb(158, 175, 163),
        line: Color32::from_rgb(44, 62, 52),
        green: Color32::from_rgb(116, 201, 158),
        mint: Color32::from_rgb(31, 54, 44),
        hot: Color32::from_rgb(240, 150, 122),
        cold: Color32::from_rgb(128, 187, 224),
        wet: Color32::from_rgb(122, 196, 150),
        hot_tint: Color32::from_rgb(52, 33, 28),
        cold_tint: Color32::from_rgb(25, 41, 52),
        wet_tint: Color32::from_rgb(27, 47, 35),
        shadow: Color32::from_black_alpha(100),
        map: MapColors {
            water: Color32::from_rgb(12, 21, 17),
            land: Color32::from_rgb(36, 59, 47),
            coast: Color32::from_rgb(76, 111, 92),
            borders: Color32::from_rgb(52, 80, 66),
            grid: Color32::from_rgba_premultiplied(24, 31, 27, 40),
            ocean_names: Color32::from_rgb(104, 136, 118),
        },
    };

    /// The palette for the theme `visuals` belong to.
    pub fn of(visuals: &Visuals) -> &'static Self {
        if visuals.dark_mode {
            &Self::DARK
        } else {
            &Self::LIGHT
        }
    }

    /// Every color in the palette, for tests that look for one theme's colors in the other's.
    #[cfg(test)]
    pub fn all(&self) -> Vec<Color32> {
        let map = &self.map;
        vec![
            self.paper,
            self.card,
            self.ink,
            self.muted,
            self.line,
            self.green,
            self.mint,
            self.hot,
            self.cold,
            self.wet,
            self.hot_tint,
            self.cold_tint,
            self.wet_tint,
            self.shadow,
            map.water,
            map.land,
            map.coast,
            map.borders,
            map.grid,
            map.ocean_names,
        ]
    }

    /// egui's own colors and widget styles, taken from this palette.
    pub(super) fn visuals(&self) -> Visuals {
        let mut visuals = if self.dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.override_text_color = Some(self.ink);
        visuals.panel_fill = self.paper;
        visuals.window_fill = self.card;
        visuals.window_stroke = Stroke::new(1.0, self.line);
        visuals.window_corner_radius = CornerRadius::same(10);
        visuals.popup_shadow = Shadow {
            offset: [0, 5],
            blur: 14,
            spread: 0,
            color: self.shadow,
        };
        visuals.selection.bg_fill = self.mint;
        visuals.selection.stroke = Stroke::new(1.0, self.green);
        for (widget, background, border) in [
            (&mut visuals.widgets.noninteractive, self.card, self.line),
            (&mut visuals.widgets.inactive, self.card, self.line),
            (&mut visuals.widgets.hovered, self.mint, self.green),
            (&mut visuals.widgets.active, self.mint, self.green),
            (&mut visuals.widgets.open, self.mint, self.green),
        ] {
            widget.bg_fill = background;
            widget.weak_bg_fill = background;
            widget.bg_stroke = Stroke::new(1.0, border);
            widget.fg_stroke = Stroke::new(1.0, self.ink);
            widget.corner_radius = CornerRadius::same(7);
            widget.expansion = 0.0;
        }
        visuals
    }
}

/// The colors of the theme `ui` is drawn in.
pub fn colors(ui: &Ui) -> &'static Palette {
    Palette::of(ui.visuals())
}
