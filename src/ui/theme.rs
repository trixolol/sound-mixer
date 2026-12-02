use eframe::egui::Color32;

pub const WINDOW_WIDTH: f32 = 468.0;
pub const WINDOW_PADDING_X: f32 = 22.0;
pub const WINDOW_PADDING_TOP: f32 = 18.0;
pub const WINDOW_PADDING_BOTTOM: f32 = 20.0;
pub const HEADER_HEIGHT: f32 = 34.0;
pub const HEADER_GAP: f32 = 14.0;
pub const ROW_HEIGHT: f32 = 44.0;
pub const ROW_GAP: f32 = 11.0;
pub const COLUMN_GAP: f32 = 12.0;
pub const LEFT_PILL_WIDTH: f32 = 180.0;
pub const MAX_BODY_HEIGHT: f32 = 380.0;

pub const PANEL_RADIUS: u8 = 22;
pub const PILL_RADIUS: u8 = 22;
pub const FILL_INSET: f32 = 4.0;

pub const GLASS_BASE: Color32 = Color32::from_rgba_premultiplied(18, 17, 21, 118);
pub const GLASS_BORDER: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 38);
pub const AMBIENT_WARM_GLOW: Color32 = Color32::from_rgba_premultiplied(255, 218, 186, 15);
pub const AMBIENT_BOTTOM_DIM: Color32 = Color32::from_rgba_premultiplied(8, 8, 12, 34);

pub const PILL_BG: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 17);
pub const PILL_BG_HOVER: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 29);
pub const PILL_BG_MUTED: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 9);
pub const PILL_BORDER: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 24);
pub const PILL_TOP_HIGHLIGHT: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 28);

pub const TRACK_BG: Color32 = Color32::from_rgba_premultiplied(10, 10, 14, 72);
pub const TRACK_BORDER: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 20);

pub const ACCENT_FILL: Color32 = Color32::from_rgb(52, 152, 255);
pub const ACCENT_FILL_HOVER: Color32 = Color32::from_rgb(72, 166, 255);
pub const ACCENT_GLOW: Color32 = Color32::from_rgba_premultiplied(52, 152, 255, 42);
pub const ACCENT_SHEEN: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 44);
pub const MUTED_FILL: Color32 = Color32::from_rgba_premultiplied(138, 145, 158, 105);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(245, 245, 247);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(184, 188, 198);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(142, 147, 158);
pub const ICON_SUBTLE: Color32 = Color32::from_rgba_premultiplied(245, 245, 247, 165);
