//! Material Design 3 building blocks implemented directly on top of egui.

use eframe::egui::{
    self, Align2, Color32, FontFamily, FontId, Frame, Margin, Pos2, Rect, Response, RichText,
    Sense, Shadow, Stroke, StrokeKind, Ui, Vec2,
};

use super::icons::{paint_centered, Icon};
use super::theme::{heading_family, semibold_family, Palette};

pub const RADIUS_XS: u8 = 4;
pub const RADIUS_SM: u8 = 8;
pub const RADIUS_MD: u8 = 12;
pub const RADIUS_LG: u8 = 20;
pub const RADIUS_XL: u8 = 28;

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t) as u8,
    )
}

pub fn alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

pub fn card(ui: &mut Ui, palette: &Palette, add: impl FnOnce(&mut Ui)) -> Response {
    let response = Frame::new()
        .fill(palette.surface_container)
        .corner_radius(RADIUS_XL)
        .inner_margin(Margin::same(22))
        .stroke(Stroke::new(1.0, alpha(palette.outline_variant, 190)))
        .shadow(Shadow {
            offset: [0, 4],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(45),
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    response.response
}

pub fn hero_card(ui: &mut Ui, palette: &Palette, add: impl FnOnce(&mut Ui)) -> Response {
    Frame::new()
        .fill(palette.primary_container)
        .corner_radius(RADIUS_XL)
        .inner_margin(Margin::same(24))
        .stroke(Stroke::new(1.0, alpha(palette.primary, 90)))
        .shadow(Shadow {
            offset: [0, 6],
            blur: 22,
            spread: 0,
            color: Color32::from_black_alpha(55),
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        })
        .response
}

pub fn label(ui: &mut Ui, text: impl Into<String>, size: f32, color: Color32) {
    ui.label(
        RichText::new(text)
            .size(size)
            .color(color)
            .family(FontFamily::Proportional),
    );
}

pub fn strong(ui: &mut Ui, text: impl Into<String>, size: f32, color: Color32) {
    ui.label(
        RichText::new(text)
            .size(size)
            .color(color)
            .family(semibold_family()),
    );
}

pub fn display(ui: &mut Ui, text: impl Into<String>, size: f32, color: Color32) {
    ui.label(
        RichText::new(text)
            .size(size)
            .color(color)
            .family(heading_family()),
    );
}

pub fn muted(ui: &mut Ui, text: impl Into<String>, palette: &Palette) {
    label(ui, text, 12.0, palette.on_surface_variant);
}

pub fn gap(ui: &mut Ui, height: f32) {
    ui.add_space(height);
}

pub fn divider(ui: &mut Ui, palette: &Palette) {
    let rect = ui.available_rect_before_wrap();
    let y = rect.top() + 4.0;
    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(rect.left(), y - 1.0),
            Vec2::new(rect.width(), 2.0),
        ),
        1.0,
        alpha(palette.outline_variant, 170),
    );
    ui.add_space(9.0);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Filled,
    Tonal,
    Outlined,
    Text,
    Danger,
}

pub fn button(
    ui: &mut Ui,
    palette: &Palette,
    label_text: &str,
    kind: ButtonKind,
    enabled: bool,
) -> Response {
    button_with_icon(ui, palette, label_text, None, kind, enabled)
}

pub fn button_with_icon(
    ui: &mut Ui,
    palette: &Palette,
    label_text: &str,
    icon: Option<Icon>,
    kind: ButtonKind,
    enabled: bool,
) -> Response {
    let font = FontId::proportional(14.0);
    let text_width = ui.ctx().fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(label_text.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
    });
    let icon_space = if icon.is_some() { 22.0 } else { 0.0 };
    let padding = if kind == ButtonKind::Text { 10.0 } else { 20.0 };
    let height = 42.0;
    let width = text_width + icon_space + padding * 2.0;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hover = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        enabled && response.hovered(),
        0.12,
    );
    let pressed = enabled && response.is_pointer_button_down_on();
    let animation = ui
        .ctx()
        .animate_bool_with_time(response.id.with("press"), pressed, 0.08);
    let shrink = 1.0 - 0.025 * animation;
    let rect = Rect::from_center_size(rect.center(), rect.size() * shrink);

    let (bg, fg, border) = match kind {
        ButtonKind::Filled => (
            mix(palette.primary, palette.on_primary, 0.10 * hover),
            palette.on_primary,
            None,
        ),
        ButtonKind::Tonal => (
            mix(
                palette.secondary_container,
                palette.on_secondary_container,
                0.08 * hover,
            ),
            palette.on_secondary_container,
            None,
        ),
        ButtonKind::Outlined => (
            mix(Color32::TRANSPARENT, palette.primary, 0.08 * hover),
            palette.primary,
            Some(Stroke::new(1.0, palette.outline)),
        ),
        ButtonKind::Text => (
            mix(Color32::TRANSPARENT, palette.primary, 0.10 * hover),
            palette.primary,
            None,
        ),
        ButtonKind::Danger => (
            mix(palette.error, palette.on_error, 0.08 * hover),
            palette.on_error,
            None,
        ),
    };
    let bg = if enabled {
        bg
    } else {
        mix(bg, palette.surface_container, 0.65)
    };
    let painter = ui.painter();
    if hover > 0.01
        && matches!(
            kind,
            ButtonKind::Filled | ButtonKind::Tonal | ButtonKind::Danger
        )
    {
        painter.rect_filled(
            rect.translate(Vec2::new(0.0, 2.0 + 2.0 * hover))
                .expand(1.0),
            RADIUS_LG,
            alpha(palette.shadow, (32.0 * hover) as u8),
        );
    }
    if bg.a() > 0 {
        painter.rect_filled(rect, RADIUS_LG, bg);
    }
    if let Some(border) = border {
        painter.rect_stroke(rect, RADIUS_LG, border, StrokeKind::Inside);
    }
    let content_width = text_width + icon_space;
    let start_x = rect.center().x - content_width / 2.0;
    let mut text_color = fg;
    if !enabled {
        text_color = alpha(fg, 90);
    }
    if let Some(icon) = icon {
        paint_centered(
            painter,
            Pos2::new(start_x + 7.0, rect.center().y),
            17.0 + 2.0 * hover - 1.0 * animation,
            icon,
            text_color,
        );
    }
    painter.text(
        Pos2::new(start_x + icon_space, rect.center().y),
        Align2::LEFT_CENTER,
        label_text,
        font,
        text_color,
    );
    response
}

pub fn icon_button(ui: &mut Ui, palette: &Palette, icon: Icon, enabled: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hover = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        enabled && response.hovered(),
        0.18,
    );
    let press = ui.ctx().animate_bool_with_time(
        response.id.with("press"),
        enabled && response.is_pointer_button_down_on(),
        0.08,
    );
    let radius = 19.0 + 3.0 * hover + 2.0 * press;
    if hover > 0.01 || press > 0.01 {
        ui.painter().circle_filled(
            rect.center(),
            radius,
            alpha(palette.on_surface, (18.0 * hover + 26.0 * press) as u8),
        );
    }
    let color = if enabled {
        mix(
            palette.on_surface_variant,
            palette.on_surface,
            (hover * 0.45).clamp(0.0, 1.0),
        )
    } else {
        alpha(palette.on_surface_variant, 75)
    };
    let scale = 1.0 + 0.07 * hover - 0.13 * press;
    paint_centered(ui.painter(), rect.center(), 20.0 * scale, icon, color);
    response
}

pub fn soft_separator(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(11.0, 24.0), Sense::hover());
    ui.painter().rect_filled(
        Rect::from_center_size(rect.center(), Vec2::new(2.0, 22.0)),
        1.0,
        alpha(palette.outline_variant, 150),
    );
}

pub fn chip(ui: &mut Ui, palette: &Palette, text: &str, selected: bool) -> Response {
    let font = FontId::proportional(13.0);
    let width = ui.ctx().fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
    }) + 26.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let progress = ui
        .ctx()
        .animate_bool_with_time(response.id.with("selected"), selected, 0.18);
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
    let bg = mix(
        palette.surface_container_highest,
        palette.secondary_container,
        progress,
    );
    let bg = mix(bg, palette.on_surface, 0.05 * hover);
    let fg = mix(
        palette.on_surface_variant,
        palette.on_secondary_container,
        progress,
    );
    let painter = ui.painter();
    painter.rect_filled(rect, 17.0, bg);
    painter.rect_stroke(
        rect,
        17.0,
        Stroke::new(
            if progress > 0.5 { 1.3 } else { 1.0 },
            if progress > 0.5 {
                alpha(palette.secondary, 180)
            } else {
                palette.outline_variant
            },
        ),
        StrokeKind::Inside,
    );
    if selected {
        paint_centered(
            painter,
            Pos2::new(rect.left() + 14.0, rect.center().y),
            14.0,
            Icon::Check,
            fg,
        );
    }
    painter.text(
        Pos2::new(
            rect.left() + if selected { 26.0 } else { 13.0 },
            rect.center().y,
        ),
        Align2::LEFT_CENTER,
        text,
        font,
        fg,
    );
    response
}

pub fn badge(ui: &mut Ui, palette: &Palette, text: &str, fg: Color32, bg: Color32) -> Response {
    let font = FontId::proportional(11.0);
    let width = ui.ctx().fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
    }) + 16.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::hover());
    ui.painter().rect_filled(rect, 12.0, bg);
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    let _ = palette;
    response
}

pub fn switch(ui: &mut Ui, palette: &Palette, value: &mut bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(52.0, 32.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.clicked() {
        *value = !*value;
    }
    let progress = ui
        .ctx()
        .animate_bool_with_time(response.id.with("on"), *value, 0.18);
    let track = mix(palette.surface_container_highest, palette.primary, progress);
    let painter = ui.painter();
    painter.rect_filled(rect, 16.0, track);
    if *value {
        painter.rect_stroke(
            rect,
            16.0,
            Stroke::new(1.0, alpha(palette.primary, 120)),
            StrokeKind::Inside,
        );
    } else {
        painter.rect_stroke(
            rect,
            16.0,
            Stroke::new(2.0, palette.outline),
            StrokeKind::Inside,
        );
    }
    let thumb_x = rect.left() + 8.0 + progress * 20.0;
    let thumb_color = if *value {
        palette.on_primary
    } else {
        palette.outline
    };
    painter.circle_filled(
        Pos2::new(thumb_x, rect.center().y),
        if *value { 10.0 } else { 8.0 },
        thumb_color,
    );
    response
}

pub fn donut(
    ui: &mut Ui,
    palette: &Palette,
    diameter: f32,
    fraction: f32,
    center_text: &str,
    caption: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    let fraction = fraction.clamp(0.0, 1.0);
    let center = rect.center();
    let radius = diameter / 2.0 - 8.0;
    let painter = ui.painter();
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(8.0, palette.surface_container_highest),
    );
    if fraction > 0.001 {
        let steps = (48.0 * fraction).max(3.0) as usize;
        let mut points = Vec::with_capacity(steps + 1);
        for step in 0..=steps {
            let angle = -std::f32::consts::FRAC_PI_2
                + std::f32::consts::TAU * fraction * step as f32 / steps as f32;
            points.push(Pos2::new(
                center.x + angle.cos() * radius,
                center.y + angle.sin() * radius,
            ));
        }
        painter.add(egui::Shape::line(points, Stroke::new(8.0, palette.primary)));
    }
    painter.text(
        center - Vec2::new(0.0, 6.0),
        Align2::CENTER_CENTER,
        center_text,
        FontId::new(20.0, semibold_family()),
        palette.on_surface,
    );
    painter.text(
        center + Vec2::new(0.0, 14.0),
        Align2::CENTER_CENTER,
        caption,
        FontId::proportional(10.0),
        palette.on_surface_variant,
    );
    response
}

pub fn progress(ui: &mut Ui, palette: &Palette, fraction: f32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, palette.surface_container_highest);
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction > 0.0 {
        let filled = Rect::from_min_size(rect.min, Vec2::new(width * fraction, 6.0));
        painter.rect_filled(filled, 3.0, palette.primary);
    }
}

pub fn metric_card(
    ui: &mut Ui,
    palette: &Palette,
    icon: Icon,
    tint: Color32,
    label_text: &str,
    value: &str,
    detail: &str,
) {
    card(ui, palette, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
            ui.painter()
                .circle_filled(rect.center(), 20.0, alpha(tint, 44));
            paint_centered(ui.painter(), rect.center(), 21.0, icon, tint);
            ui.add_space(10.0);
            ui.vertical(|ui| {
                label(ui, label_text, 11.0, palette.on_surface_variant);
                display(ui, value, 20.0, palette.on_surface);
                label(ui, detail, 11.0, palette.on_surface_variant);
            });
        });
    });
}

pub fn field(ui: &mut Ui, palette: &Palette, label_text: &str, value: &mut String, hint: &str) {
    label(ui, label_text, 12.0, palette.on_surface_variant);
    let mut focused = false;
    let mut hovered = false;
    let frame = Frame::new()
        .fill(palette.surface_container_lowest)
        .corner_radius(18)
        .inner_margin(Margin::symmetric(16, 12))
        .stroke(Stroke::new(1.0, palette.outline_variant))
        .show(ui, |ui| {
            let response = ui.add(
                egui::TextEdit::singleline(value)
                    .hint_text(hint)
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .margin(Margin::same(0)),
            );
            focused = response.has_focus();
            hovered = response.hovered();
        });
    let stroke = if focused {
        Stroke::new(1.8, palette.primary)
    } else if hovered {
        Stroke::new(1.2, palette.outline)
    } else {
        Stroke::new(1.0, palette.outline_variant)
    };
    ui.painter().rect_stroke(
        frame.response.rect.expand(if focused { 1.0 } else { 0.0 }),
        18.0,
        stroke,
        StrokeKind::Inside,
    );
}

pub fn danger_banner(ui: &mut Ui, palette: &Palette, text: &str) {
    Frame::new()
        .fill(palette.error_container)
        .corner_radius(16)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                paint_centered(
                    ui.painter(),
                    Pos2::new(ui.cursor().left() + 9.0, ui.cursor().top() + 9.0),
                    18.0,
                    Icon::Warning,
                    palette.on_error_container,
                );
                ui.add_space(26.0);
                label(ui, text, 12.0, palette.on_error_container);
            });
        });
}

pub fn empty_state(ui: &mut Ui, palette: &Palette, icon: Icon, title: &str, body: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(28.0);
        paint_centered(
            ui.painter(),
            ui.cursor().center() + Vec2::new(0.0, 0.0),
            1.0,
            icon,
            palette.outline,
        );
        ui.add_space(8.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
        paint_centered(ui.painter(), rect.center(), 42.0, icon, palette.outline);
        ui.add_space(8.0);
        display(ui, title, 18.0, palette.on_surface);
        label(ui, body, 12.0, palette.on_surface_variant);
        ui.add_space(28.0);
    });
}

pub fn shadow_card() -> Shadow {
    Shadow {
        offset: [0, 4],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(60),
    }
}
