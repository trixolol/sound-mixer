use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, Vec2,
};

use crate::audio::wasapi::{clamp_unit, format_volume_percent};
use crate::audio::AudioDevice;
use crate::ui::icons::{
    device_icon_for, icon_font_id, speaker_icon_for, ARROWS_CLOCKWISE, CHECK_CIRCLE, MUSIC_NOTE,
    PUSH_PIN, PUSH_PIN_SLASH, SLIDERS_HORIZONTAL, WAVE_SINE, X,
};
use crate::ui::theme::*;

pub enum HeaderAction {
    None,
    ToggleDeviceSwitcher,
    ToggleAlwaysOnTop,
    Refresh,
    Hide,
}

pub fn draw_glass_canvas(painter: &egui::Painter, rect: Rect) {
    let radius = CornerRadius::same(PANEL_RADIUS);
    painter.rect_filled(rect, radius, GLASS_BASE);

    let warm_rect = Rect::from_min_size(
        rect.min,
        Vec2::new(rect.width() * 0.72, rect.height() * 0.55),
    );
    painter.rect_filled(
        warm_rect,
        CornerRadius {
            nw: PANEL_RADIUS,
            ne: PANEL_RADIUS,
            sw: 0,
            se: 0,
        },
        AMBIENT_WARM_GLOW,
    );

    let bottom_rect = Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - rect.height() * 0.36),
        rect.max,
    );
    painter.rect_filled(
        bottom_rect,
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: PANEL_RADIUS,
            se: PANEL_RADIUS,
        },
        AMBIENT_BOTTOM_DIM,
    );

    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, GLASS_BORDER),
        StrokeKind::Inside,
    );
}

pub fn draw_header(
    ui: &mut egui::Ui,
    show_devices: bool,
    always_on_top: bool,
    panel_hovered: bool,
) -> HeaderAction {
    let mut action = HeaderAction::None;

    let (header_rect, drag_resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), HEADER_HEIGHT),
        Sense::drag(),
    );

    if drag_resp.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }

    let painter = ui.painter();
    let title = if show_devices {
        "Output Devices"
    } else {
        "Volume Mixer"
    };
    painter.text(
        Pos2::new(header_rect.left() + 2.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(20.0),
        TEXT_PRIMARY,
    );

    let btn_size = 28.0;
    let btn_gap = 4.0;
    let mut cursor_x = header_rect.right();

    let close_rect = Rect::from_center_size(
        Pos2::new(cursor_x - btn_size * 0.5, header_rect.center().y),
        Vec2::splat(btn_size),
    );
    cursor_x -= btn_size + btn_gap;

    let refresh_rect = Rect::from_center_size(
        Pos2::new(cursor_x - btn_size * 0.5, header_rect.center().y),
        Vec2::splat(btn_size),
    );
    cursor_x -= btn_size + btn_gap;

    let pin_rect = Rect::from_center_size(
        Pos2::new(cursor_x - btn_size * 0.5, header_rect.center().y),
        Vec2::splat(btn_size),
    );
    cursor_x -= btn_size + btn_gap;

    let route_rect = Rect::from_center_size(
        Pos2::new(cursor_x - btn_size * 0.5, header_rect.center().y),
        Vec2::splat(btn_size),
    );

    let route_icon = if show_devices {
        SLIDERS_HORIZONTAL
    } else {
        WAVE_SINE
    };
    if draw_header_icon_button(
        ui,
        route_rect,
        "route_toggle",
        route_icon,
        19.0,
        true,
        show_devices,
    )
    .on_hover_text(if show_devices {
        "Back to mixer"
    } else {
        "Switch output device"
    })
    .clicked()
    {
        action = HeaderAction::ToggleDeviceSwitcher;
    }

    let show_secondary = panel_hovered || always_on_top;
    if show_secondary {
        let pin_icon = if always_on_top {
            PUSH_PIN
        } else {
            PUSH_PIN_SLASH
        };
        if draw_header_icon_button(
            ui,
            pin_rect,
            "pin_toggle",
            pin_icon,
            16.0,
            true,
            always_on_top,
        )
        .on_hover_text(if always_on_top {
            "Always on top: On"
        } else {
            "Always on top: Off"
        })
        .clicked()
        {
            action = HeaderAction::ToggleAlwaysOnTop;
        }
    }

    if panel_hovered {
        if draw_header_icon_button(
            ui,
            refresh_rect,
            "refresh_btn",
            ARROWS_CLOCKWISE,
            16.0,
            true,
            false,
        )
        .on_hover_text("Refresh audio sessions")
        .clicked()
        {
            action = HeaderAction::Refresh;
        }

        if draw_header_icon_button(ui, close_rect, "hide_btn", X, 15.0, true, false)
            .on_hover_text("Hide to system tray (Esc)")
            .clicked()
        {
            action = HeaderAction::Hide;
        }
    }

    action
}

fn draw_header_icon_button(
    ui: &mut egui::Ui,
    rect: Rect,
    id: &str,
    glyph: char,
    size: f32,
    visible: bool,
    active: bool,
) -> egui::Response {
    let resp = ui.interact(rect, ui.id().with(id), Sense::click());
    if !visible {
        return resp;
    }

    let painter = ui.painter();
    if resp.hovered() || active {
        let bg = if active {
            Color32::from_rgba_premultiplied(52, 152, 255, 48)
        } else {
            PILL_BG_HOVER
        };
        painter.rect_filled(rect, CornerRadius::same(14), bg);
        painter.rect_stroke(
            rect,
            CornerRadius::same(14),
            Stroke::new(1.0_f32, PILL_BORDER),
            StrokeKind::Inside,
        );
    }

    let color = if active {
        ACCENT_FILL_HOVER
    } else if resp.hovered() {
        TEXT_PRIMARY
    } else {
        ICON_SUBTLE
    };

    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph.to_string(),
        icon_font_id(size),
        color,
    );

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub enum RowInteraction {
    None,
    ToggleMute,
    SetVolume(f32),
    DragEnded,
}

#[allow(clippy::too_many_arguments)]
pub fn draw_mixer_row(
    ui: &mut egui::Ui,
    id_salt: &str,
    label: &str,
    volume: f32,
    muted: bool,
    peak: f32,
    is_master: bool,
    app_icon: Option<&TextureHandle>,
) -> RowInteraction {
    let mut result = RowInteraction::None;
    let total_width = ui.available_width();
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(total_width, ROW_HEIGHT), Sense::hover());

    let left_rect = Rect::from_min_size(row_rect.min, Vec2::new(LEFT_PILL_WIDTH, ROW_HEIGHT));
    let right_rect = Rect::from_min_max(
        Pos2::new(left_rect.right() + COLUMN_GAP, row_rect.top()),
        row_rect.max,
    );

    let left_resp = ui
        .interact(
            left_rect,
            ui.id().with(id_salt).with("mute"),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if muted {
            "Click to unmute"
        } else {
            "Click to mute"
        });

    if left_resp.clicked() {
        result = RowInteraction::ToggleMute;
    }

    let painter = ui.painter();
    let left_bg = if muted {
        PILL_BG_MUTED
    } else if left_resp.hovered() {
        PILL_BG_HOVER
    } else {
        PILL_BG
    };

    let pill_radius = CornerRadius::same(PILL_RADIUS);
    painter.rect_filled(left_rect, pill_radius, left_bg);
    painter.rect_stroke(
        left_rect,
        pill_radius,
        Stroke::new(1.0_f32, PILL_BORDER),
        StrokeKind::Inside,
    );
    if !muted {
        painter.line_segment(
            [
                Pos2::new(left_rect.left() + 20.0, left_rect.top() + 1.2),
                Pos2::new(left_rect.right() - 20.0, left_rect.top() + 1.2),
            ],
            Stroke::new(1.0_f32, PILL_TOP_HIGHLIGHT),
        );
    }

    let icon_center = Pos2::new(left_rect.left() + 23.0, left_rect.center().y);
    let icon_tint = if muted { TEXT_MUTED } else { TEXT_PRIMARY };

    if is_master {
        let glyph = speaker_icon_for(volume, muted);
        painter.text(
            icon_center,
            Align2::CENTER_CENTER,
            glyph.to_string(),
            icon_font_id(18.0),
            icon_tint,
        );
    } else if let Some(tex) = app_icon {
        let icon_rect = Rect::from_center_size(icon_center, Vec2::splat(20.0));
        let tint = if muted {
            Color32::from_rgba_premultiplied(180, 180, 190, 115)
        } else {
            Color32::WHITE
        };
        painter.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            tint,
        );
    } else {
        let glyph = if muted {
            speaker_icon_for(volume, true)
        } else {
            MUSIC_NOTE
        };
        painter.text(
            icon_center,
            Align2::CENTER_CENTER,
            glyph.to_string(),
            icon_font_id(17.0),
            icon_tint,
        );
    }

    let text_left = left_rect.left() + 42.0;
    let text_right = left_rect.right() - 14.0;
    let max_text_w = (text_right - text_left).max(16.0);
    let text_color = if muted { TEXT_MUTED } else { TEXT_PRIMARY };

    let galley = painter.layout(
        label.to_string(),
        FontId::proportional(14.0),
        text_color,
        max_text_w,
    );
    let clipped_painter = painter.with_clip_rect(Rect::from_min_max(
        Pos2::new(text_left, left_rect.top()),
        Pos2::new(text_right, left_rect.bottom()),
    ));
    let galley_pos = Pos2::new(text_left, left_rect.center().y - galley.size().y * 0.5);
    clipped_painter.galley(galley_pos, galley, text_color);

    let slider_resp = ui
        .interact(
            right_rect,
            ui.id().with(id_salt).with("slider"),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);

    painter.rect_filled(right_rect, pill_radius, TRACK_BG);
    painter.rect_stroke(
        right_rect,
        pill_radius,
        Stroke::new(1.0_f32, TRACK_BORDER),
        StrokeKind::Inside,
    );

    let inner_rect = right_rect.shrink(FILL_INSET);
    let inner_h = inner_rect.height();
    let clamped_vol = clamp_unit(volume);

    if slider_resp.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 0.1 {
            let step = if ui.input(|i| i.modifiers.shift) {
                0.05
            } else {
                0.02
            };
            let next_vol = clamp_unit(clamped_vol + scroll_y.signum() * step);
            result = RowInteraction::SetVolume(next_vol);
        }
    }

    if slider_resp.clicked() || slider_resp.dragged() {
        if let Some(pos) = slider_resp.interact_pointer_pos() {
            let min_x = inner_rect.left() + inner_h * 0.5;
            let max_x = inner_rect.right() - inner_h * 0.5;
            let span = (max_x - min_x).max(1.0);
            let ratio = ((pos.x - min_x) / span).clamp(0.0, 1.0);
            result = RowInteraction::SetVolume(ratio);
        }
    } else if slider_resp.drag_stopped() {
        result = RowInteraction::DragEnded;
    }

    let fill_width = inner_h + (inner_rect.width() - inner_h).max(0.0) * clamped_vol;
    let fill_rect = Rect::from_min_size(inner_rect.min, Vec2::new(fill_width, inner_h));
    let fill_radius = CornerRadius::same((inner_h * 0.5).round() as u8);

    if !muted {
        let glow_rect = fill_rect.expand(1.5);
        painter.rect_filled(glow_rect, fill_radius, ACCENT_GLOW);
    }

    let base_fill = if muted {
        MUTED_FILL
    } else if slider_resp.hovered() || slider_resp.dragged() {
        ACCENT_FILL_HOVER
    } else {
        ACCENT_FILL
    };
    painter.rect_filled(fill_rect, fill_radius, base_fill);

    if !muted && peak > 0.02 {
        let peak_alpha = (peak.clamp(0.0, 1.0) * 42.0) as u8;
        let peak_width = (fill_width * peak.clamp(0.0, 1.0)).max(inner_h.min(fill_width));
        let peak_rect = Rect::from_min_size(inner_rect.min, Vec2::new(peak_width, inner_h));
        painter.rect_filled(
            peak_rect,
            fill_radius,
            Color32::from_rgba_premultiplied(255, 255, 255, peak_alpha),
        );
    }

    let highlight_rect = Rect::from_min_size(
        Pos2::new(fill_rect.left() + 6.0, fill_rect.top() + 1.5),
        Vec2::new((fill_rect.width() - 12.0).max(0.0), 3.0),
    );
    if highlight_rect.width() > 6.0 && !muted {
        painter.rect_filled(highlight_rect, CornerRadius::same(2), ACCENT_SHEEN);
    }

    let pct_text = format!("{}", format_volume_percent(clamped_vol));
    let text_x = inner_rect.left() + 13.0;
    painter.text(
        Pos2::new(text_x, inner_rect.center().y),
        Align2::LEFT_CENTER,
        pct_text,
        FontId::proportional(13.0),
        if muted { TEXT_SECONDARY } else { TEXT_PRIMARY },
    );

    result
}

pub fn draw_device_switcher(ui: &mut egui::Ui, devices: &[AudioDevice]) -> Option<String> {
    let mut selected = None;
    let total_width = ui.available_width();
    let pill_radius = CornerRadius::same(PILL_RADIUS);

    if devices.is_empty() {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(total_width, ROW_HEIGHT), Sense::hover());
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "No active output devices",
            FontId::proportional(13.5),
            TEXT_SECONDARY,
        );
        return None;
    }

    for (idx, dev) in devices.iter().enumerate() {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(total_width, ROW_HEIGHT), Sense::hover());
        let resp = ui
            .interact(rect, ui.id().with("dev").with(&dev.id), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);

        if resp.clicked() {
            selected = Some(dev.id.clone());
        }

        let painter = ui.painter();
        let bg = if dev.is_default {
            Color32::from_rgba_premultiplied(52, 152, 255, 36)
        } else if resp.hovered() {
            PILL_BG_HOVER
        } else {
            PILL_BG
        };
        let border = if dev.is_default {
            Color32::from_rgba_premultiplied(72, 166, 255, 115)
        } else {
            PILL_BORDER
        };

        painter.rect_filled(rect, pill_radius, bg);
        painter.rect_stroke(
            rect,
            pill_radius,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );

        let icon_pos = Pos2::new(rect.left() + 23.0, rect.center().y);
        painter.text(
            icon_pos,
            Align2::CENTER_CENTER,
            device_icon_for(&dev.name).to_string(),
            icon_font_id(18.0),
            if dev.is_default {
                ACCENT_FILL_HOVER
            } else {
                TEXT_PRIMARY
            },
        );

        let text_left = rect.left() + 46.0;
        let text_right = rect.right() - 42.0;
        let max_w = (text_right - text_left).max(20.0);
        let galley = painter.layout(
            dev.name.clone(),
            FontId::proportional(13.5),
            TEXT_PRIMARY,
            max_w,
        );
        let clipped = painter.with_clip_rect(Rect::from_min_max(
            Pos2::new(text_left, rect.top()),
            Pos2::new(text_right, rect.bottom()),
        ));
        clipped.galley(
            Pos2::new(text_left, rect.center().y - galley.size().y * 0.5),
            galley,
            TEXT_PRIMARY,
        );

        if dev.is_default {
            painter.text(
                Pos2::new(rect.right() - 22.0, rect.center().y),
                Align2::CENTER_CENTER,
                CHECK_CIRCLE.to_string(),
                icon_font_id(18.0),
                ACCENT_FILL_HOVER,
            );
        }

        if idx + 1 < devices.len() {
            ui.add_space(ROW_GAP);
        }
    }

    selected
}
