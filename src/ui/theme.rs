//! Material Design 3 tokens and typography for LinHex.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, TextStyle, Theme,
};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub secondary: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub tertiary: Color32,
    pub tertiary_container: Color32,
    pub on_tertiary_container: Color32,
    pub surface: Color32,
    pub surface_dim: Color32,
    pub surface_container_lowest: Color32,
    pub surface_container_low: Color32,
    pub surface_container: Color32,
    pub surface_container_high: Color32,
    pub surface_container_highest: Color32,
    pub on_surface: Color32,
    pub on_surface_variant: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,
    pub error: Color32,
    pub on_error: Color32,
    pub error_container: Color32,
    pub on_error_container: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub shadow: Color32,
    pub scrim: Color32,
    pub inverse_surface: Color32,
    pub on_inverse_surface: Color32,
}

/// Builds a complete Material 3 role set from five user-chosen colours.
pub fn palette(colors: &crate::settings::Colors, dark: bool) -> Palette {
    let primary = crate::settings::color(colors.primary);
    let secondary = crate::settings::color(colors.secondary);
    let tertiary = crate::settings::color(colors.tertiary);
    let surface = crate::settings::color(colors.surface);
    let error = crate::settings::color(colors.error);
    let on_surface = contrast(surface);
    let on_primary = contrast(primary);
    let on_error = contrast(error);

    let primary_container = blend(surface, primary, if dark { 0.32 } else { 0.16 });
    let secondary_container = blend(surface, secondary, if dark { 0.28 } else { 0.14 });
    let tertiary_container = blend(surface, tertiary, if dark { 0.28 } else { 0.14 });
    let error_container = blend(surface, error, if dark { 0.32 } else { 0.16 });

    let (lowest, low, container, high, highest) = if dark {
        (
            blend(surface, Color32::BLACK, 0.25),
            blend(surface, Color32::WHITE, 0.05),
            blend(surface, Color32::WHITE, 0.09),
            blend(surface, Color32::WHITE, 0.14),
            blend(surface, Color32::WHITE, 0.20),
        )
    } else {
        (
            Color32::WHITE,
            blend(surface, Color32::BLACK, 0.03),
            blend(surface, Color32::BLACK, 0.06),
            blend(surface, Color32::BLACK, 0.10),
            blend(surface, Color32::BLACK, 0.14),
        )
    };

    Palette {
        primary,
        on_primary,
        primary_container,
        on_primary_container: contrast(primary_container),
        secondary,
        secondary_container,
        on_secondary_container: contrast(secondary_container),
        tertiary,
        tertiary_container,
        on_tertiary_container: contrast(tertiary_container),
        surface,
        surface_dim: if dark {
            blend(surface, Color32::BLACK, 0.30)
        } else {
            blend(surface, Color32::BLACK, 0.12)
        },
        surface_container_lowest: lowest,
        surface_container_low: low,
        surface_container: container,
        surface_container_high: high,
        surface_container_highest: highest,
        on_surface,
        on_surface_variant: blend(on_surface, surface, 0.24),
        outline: blend(on_surface, surface, 0.45),
        outline_variant: blend(on_surface, surface, 0.70),
        error,
        on_error,
        error_container,
        on_error_container: contrast(error_container),
        success: if dark {
            Color32::from_rgb(0x9C, 0xD6, 0x7D)
        } else {
            Color32::from_rgb(0x38, 0x6A, 0x20)
        },
        warning: if dark {
            Color32::from_rgb(0xF2, 0xC1, 0x2B)
        } else {
            Color32::from_rgb(0x7A, 0x59, 0x00)
        },
        shadow: Color32::from_black_alpha(if dark { 160 } else { 70 }),
        scrim: Color32::from_black_alpha(if dark { 150 } else { 110 }),
        inverse_surface: on_surface,
        on_inverse_surface: surface,
    }
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
    )
}

fn contrast(background: Color32) -> Color32 {
    let linear = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(background.r())
        + 0.7152 * linear(background.g())
        + 0.0722 * linear(background.b());
    if luminance > 0.45 {
        Color32::from_rgb(0x14, 0x17, 0x12)
    } else {
        Color32::from_rgb(0xF5, 0xF7, 0xF1)
    }
}

pub fn heading_family() -> FontFamily {
    FontFamily::Name("Heading".into())
}

pub fn semibold_family() -> FontFamily {
    FontFamily::Name("Semibold".into())
}

pub fn install(ctx: &egui::Context, dark: bool, palette: &Palette) {
    install_fonts(ctx);
    ctx.set_theme(if dark { Theme::Dark } else { Theme::Light });
    ctx.all_styles_mut(|style| {
        style.visuals.dark_mode = dark;
        style.visuals.panel_fill = palette.surface;
        style.visuals.window_fill = palette.surface_container_low;
        style.visuals.window_stroke = egui::Stroke::new(1.0, palette.outline_variant);
        style.visuals.window_corner_radius = egui::CornerRadius::same(28);
        style.visuals.menu_corner_radius = egui::CornerRadius::same(18);
        style.visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(16);
        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(16);
        style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(16);
        style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(16);
        style.visuals.widgets.open.corner_radius = egui::CornerRadius::same(16);
        style.visuals.extreme_bg_color = palette.surface_container_lowest;
        style.visuals.faint_bg_color = palette.surface_container_low;
        style.visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(
            palette.primary.r(),
            palette.primary.g(),
            palette.primary.b(),
            90,
        );
        style.visuals.selection.stroke = egui::Stroke::new(1.0, palette.primary);
        style.visuals.hyperlink_color = palette.primary;
        style.visuals.warn_fg_color = palette.warning;
        style.visuals.error_fg_color = palette.error;
        style.visuals.override_text_color = Some(palette.on_surface);
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(14.0, 8.0);
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.scroll.floating = true;
        style.text_styles = [
            (TextStyle::Heading, FontId::new(28.0, heading_family())),
            (TextStyle::Body, FontId::proportional(14.0)),
            (TextStyle::Button, FontId::proportional(14.0)),
            (TextStyle::Small, FontId::proportional(12.0)),
            (TextStyle::Monospace, FontId::monospace(12.0)),
        ]
        .into();
    });
}

fn install_fonts(ctx: &egui::Context) {
    let mut definitions = FontDefinitions::default();
    let home = std::env::var("HOME").unwrap_or_default();
    let local_inter = format!("{home}/.local/share/fonts/inir/inter/Inter-Regular.ttf");
    let local_semibold = format!("{home}/.local/share/fonts/inir/inter/Inter-SemiBold.ttf");
    let regular = find_font(&[
        local_inter.as_str(),
        "/usr/share/fonts/TTF/Inter-Regular.ttf",
        "/usr/share/fonts/inter/Inter-Regular.ttf",
        "/usr/share/fonts/truetype/inter/Inter-Regular.ttf",
    ])
    .or_else(|| fc_match("Inter"));
    let cjk = find_font(&[
        "/usr/share/fonts/adobe-source-han-sans/SourceHanSansCN-Regular.otf",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    ])
    .or_else(|| fc_match("Noto Sans CJK SC"))
    .or_else(|| fc_match("sans-serif:lang=zh-cn"));

    let bold = find_font(&[
        local_semibold.as_str(),
        "/usr/share/fonts/TTF/Inter-SemiBold.ttf",
    ])
    .or_else(|| find_font(&["/usr/share/fonts/adobe-source-han-sans/SourceHanSansCN-Bold.otf"]));

    if let Some(bytes) = regular.clone() {
        definitions
            .font_data
            .insert("linhex-latin".into(), Arc::new(FontData::from_owned(bytes)));
    }
    if let Some(bytes) = cjk.clone() {
        definitions
            .font_data
            .insert("linhex-cjk".into(), Arc::new(FontData::from_owned(bytes)));
    }
    if let Some(bytes) = bold {
        definitions.font_data.insert(
            "linhex-semibold".into(),
            Arc::new(FontData::from_owned(bytes)),
        );
    }

    if regular.is_some() || cjk.is_some() {
        let proportional = definitions
            .families
            .entry(FontFamily::Proportional)
            .or_default();
        let mut fallback = proportional.clone();
        proportional.clear();
        if regular.is_some() {
            proportional.push("linhex-latin".into());
        }
        if cjk.is_some() {
            proportional.push("linhex-cjk".into());
        }
        proportional.append(&mut fallback);
    }

    let mut heading = Vec::new();
    if definitions.font_data.contains_key("linhex-semibold") {
        heading.push("linhex-semibold".to_string());
    } else if regular.is_some() {
        heading.push("linhex-latin".to_string());
    }
    if cjk.is_some() {
        heading.push("linhex-cjk".to_string());
    }
    if heading.is_empty() {
        heading = definitions
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
    }
    definitions
        .families
        .insert(heading_family(), heading.clone());
    definitions.families.insert(semibold_family(), heading);

    if cjk.is_some() {
        let monospace = definitions
            .families
            .entry(FontFamily::Monospace)
            .or_default();
        monospace.push("linhex-cjk".into());
    }
    ctx.set_fonts(definitions);
}

fn find_font(paths: &[&str]) -> Option<Vec<u8>> {
    paths.iter().find_map(|path| std::fs::read(path).ok())
}

fn fc_match(pattern: &str) -> Option<Vec<u8>> {
    let output = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", pattern])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path.is_empty() {
        return None;
    }
    std::fs::read(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_visible_contrast() {
        for (_, light, dark) in crate::settings::PRESETS {
            for (colors, is_dark) in [(light, false), (dark, true)] {
                let p = palette(colors, is_dark);
                assert_ne!(p.primary, p.on_primary);
                assert_ne!(p.surface, p.on_surface);
                assert_ne!(p.surface_container_low, p.on_surface);
            }
        }
    }
}
