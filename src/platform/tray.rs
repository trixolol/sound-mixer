use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use eframe::egui;
use windows::core::w;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HBITMAP};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, GetWindowLongPtrW,
    PostMessageW, PostQuitMessage, RegisterClassExW, SetForegroundWindow, SetWindowLongPtrW,
    TrackPopupMenu, TranslateMessage, CW_USEDEFAULT, GWLP_USERDATA, HICON, ICONINFO, MF_STRING,
    MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_CLOSE, WM_COMMAND, WM_DESTROY,
    WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WM_USER, WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
};

use crate::audio::AudioCommand;
use crate::platform::backdrop::{hide_window, is_window_visible, show_and_focus};

const WM_TRAY_CALLBACK: u32 = WM_USER + 42;
const CMD_TOGGLE: usize = 1001;
const CMD_QUIT: usize = 1002;
const TRAY_UID: u32 = 1;

struct TrayContext {
    target_hwnd: isize,
    visible: Arc<AtomicBool>,
    quit_requested: Arc<AtomicBool>,
    audio_tx: Sender<AudioCommand>,
    egui_ctx: egui::Context,
    icon: HICON,
}

pub struct TrayController {
    tray_hwnd: isize,
    join_handle: Option<JoinHandle<()>>,
}

impl TrayController {
    pub fn spawn(
        target_hwnd: isize,
        visible: Arc<AtomicBool>,
        quit_requested: Arc<AtomicBool>,
        audio_tx: Sender<AudioCommand>,
        egui_ctx: egui::Context,
    ) -> Option<Self> {
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Option<isize>>();

        let join_handle = thread::Builder::new()
            .name("tray-loop".into())
            .spawn(move || {
                run_tray_loop(
                    target_hwnd,
                    visible,
                    quit_requested,
                    audio_tx,
                    egui_ctx,
                    ready_tx,
                );
            })
            .ok()?;

        let tray_hwnd = ready_rx.recv().ok().flatten()?;
        Some(Self {
            tray_hwnd,
            join_handle: Some(join_handle),
        })
    }

    pub fn shutdown(&mut self) {
        if self.tray_hwnd != 0 {
            unsafe {
                let _ = PostMessageW(
                    HWND(self.tray_hwnd as *mut c_void),
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
            self.tray_hwnd = 0;
        }
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run_tray_loop(
    target_hwnd: isize,
    visible: Arc<AtomicBool>,
    quit_requested: Arc<AtomicBool>,
    audio_tx: Sender<AudioCommand>,
    egui_ctx: egui::Context,
    ready_tx: Sender<Option<isize>>,
) {
    unsafe {
        let hinstance: HINSTANCE = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
        let class_name = w!("SoundMixerTrayWindow");

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinstance,
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);

        let hwnd = match CreateWindowExW(
            Default::default(),
            class_name,
            w!("SoundMixerTray"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            None,
            None,
            hinstance,
            None,
        ) {
            Ok(h) => h,
            Err(_) => {
                let _ = ready_tx.send(None);
                return;
            }
        };

        let icon = create_speaker_tray_icon().unwrap_or_default();
        let ctx = Box::new(TrayContext {
            target_hwnd,
            visible,
            quit_requested,
            audio_tx,
            egui_ctx,
            icon,
        });
        let ctx_ptr = Box::into_raw(ctx);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ctx_ptr as isize);

        let mut nid = build_notify_icon_data(hwnd, icon);
        if !Shell_NotifyIconW(NIM_ADD, &mut nid).as_bool() {
            let _ = DestroyWindow(hwnd);
            let boxed = Box::from_raw(ctx_ptr);
            if !boxed.icon.is_invalid() {
                let _ = DestroyIcon(boxed.icon);
            }
            let _ = ready_tx.send(None);
            return;
        }

        let _ = ready_tx.send(Some(hwnd.0 as isize));

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let mut del_nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_UID,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &mut del_nid);

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayContext;
        if !ptr.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let boxed = Box::from_raw(ptr);
            if !boxed.icon.is_invalid() {
                let _ = DestroyIcon(boxed.icon);
            }
        }
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ctx_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayContext;

    match msg {
        WM_TRAY_CALLBACK => {
            let event = lparam.0 as u32;
            if let Some(ctx) = ctx_ptr.as_ref() {
                if event == WM_LBUTTONUP {
                    toggle_mixer_visibility(ctx);
                } else if event == WM_RBUTTONUP {
                    show_tray_menu(hwnd, ctx);
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            if let Some(ctx) = ctx_ptr.as_ref() {
                let cmd = wparam.0 & 0xFFFF;
                if cmd == CMD_TOGGLE {
                    toggle_mixer_visibility(ctx);
                } else if cmd == CMD_QUIT {
                    ctx.quit_requested.store(true, Ordering::SeqCst);
                    let _ = ctx.audio_tx.send(AudioCommand::Shutdown);
                    ctx.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn toggle_mixer_visibility(ctx: &TrayContext) {
    let currently_visible = is_window_visible(ctx.target_hwnd);
    if currently_visible {
        hide_window(ctx.target_hwnd);
        ctx.visible.store(false, Ordering::SeqCst);
        let _ = ctx.audio_tx.send(AudioCommand::SetVisible(false));
    } else {
        show_and_focus(ctx.target_hwnd);
        ctx.visible.store(true, Ordering::SeqCst);
        let _ = ctx.audio_tx.send(AudioCommand::SetVisible(true));
        let _ = ctx.audio_tx.send(AudioCommand::Refresh);
        ctx.egui_ctx.request_repaint();
    }
}

unsafe fn show_tray_menu(tray_hwnd: HWND, ctx: &TrayContext) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    let toggle_label = if is_window_visible(ctx.target_hwnd) {
        w!("Hide Volume Mixer")
    } else {
        w!("Show Volume Mixer")
    };
    let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE, toggle_label);
    let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, w!("Quit"));

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(tray_hwnd);
    let _ = TrackPopupMenu(
        menu,
        TPM_BOTTOMALIGN | TPM_LEFTALIGN | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        tray_hwnd,
        None,
    );
    let _ = PostMessageW(tray_hwnd, WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
}

fn build_notify_icon_data(hwnd: HWND, icon: HICON) -> NOTIFYICONDATAW {
    let mut tip = [0u16; 128];
    for (dst, src) in tip.iter_mut().zip("Volume Mixer".encode_utf16()) {
        *dst = src;
    }
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_UID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: icon,
        szTip: tip,
        ..Default::default()
    }
}

unsafe fn create_speaker_tray_icon() -> Option<HICON> {
    const SIZE: usize = 32;
    let mut bgra = vec![0u8; SIZE * SIZE * 4];
    let mut mask = vec![0u8; (SIZE / 8) * SIZE];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;

            let dx = (fx - 16.0).abs() - 10.0;
            let dy = (fy - 16.0).abs() - 10.0;
            let rounded_dist = dx.max(0.0).hypot(dy.max(0.0)) + dx.min(0.0).max(dy.min(0.0)) - 4.0;

            let in_badge = rounded_dist <= 0.5;
            let in_body = (7.0..=11.5).contains(&fx) && (12.0..=20.0).contains(&fy);
            let in_cone = (11.5..=17.0).contains(&fx) && {
                let t = (fx - 11.5) / 5.5;
                let half_h = 4.0 + t * 5.0;
                (fy - 16.0).abs() <= half_h
            };

            let r_dist = (fx - 16.0).hypot(fy - 16.0);
            let in_wave_angle = fx > 16.5 && (fy - 16.0).abs() <= (fx - 16.0) * 0.95;
            let in_wave_1 = in_wave_angle && (r_dist - 5.2).abs() <= 1.05;
            let in_wave_2 = in_wave_angle && (r_dist - 8.6).abs() <= 1.05;

            let idx = (y * SIZE + x) * 4;
            if in_body || in_cone || in_wave_1 || in_wave_2 {
                bgra[idx] = 247;
                bgra[idx + 1] = 245;
                bgra[idx + 2] = 245;
                bgra[idx + 3] = 255;
            } else if in_badge {
                let edge_alpha = ((0.5 - rounded_dist).clamp(0.0, 1.0) * 235.0) as u8;
                bgra[idx] = 255;
                bgra[idx + 1] = 152;
                bgra[idx + 2] = 52;
                bgra[idx + 3] = edge_alpha;
            } else {
                let byte_idx = y * (SIZE / 8) + (x / 8);
                mask[byte_idx] |= 1 << (7 - (x % 8));
            }
        }
    }

    let color_bmp: HBITMAP =
        CreateBitmap(SIZE as i32, SIZE as i32, 1, 32, Some(bgra.as_ptr().cast()));
    let mask_bmp: HBITMAP =
        CreateBitmap(SIZE as i32, SIZE as i32, 1, 1, Some(mask.as_ptr().cast()));

    let info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };
    let icon = CreateIconIndirect(&info).ok();

    let _ = DeleteObject(color_bmp);
    let _ = DeleteObject(mask_bmp);
    icon
}
