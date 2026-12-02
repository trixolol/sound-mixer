use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, MAX_PATH};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetBitmapBits, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

use super::AppIconData;

pub struct IconCache {
    entries: HashMap<String, Option<AppIconData>>,
}

impl IconCache {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn get_or_extract(&mut self, exe_path: &str) -> Option<&AppIconData> {
        if !self.entries.contains_key(exe_path) {
            let extracted = extract_exe_icon(exe_path);
            self.entries.insert(exe_path.to_string(), extracted);
        }
        self.entries.get(exe_path).and_then(|v| v.as_ref())
    }

    pub fn snapshot_icons(&self) -> HashMap<String, AppIconData> {
        let mut out = HashMap::new();
        for (k, v) in &self.entries {
            if let Some(icon) = v {
                out.insert(k.clone(), icon.clone());
            }
        }
        out
    }
}

pub fn query_process_exe_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; MAX_PATH as usize * 2];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);

        if !ok || len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

fn extract_exe_icon(exe_path: &str) -> Option<AppIconData> {
    let mut wide_path: Vec<u16> = exe_path.encode_utf16().collect();
    wide_path.push(0);

    unsafe {
        let mut sfi = SHFILEINFOW::default();
        let res = SHGetFileInfoW(
            PCWSTR(wide_path.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut sfi),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if res == 0 || sfi.hIcon.is_invalid() {
            return None;
        }

        let icon_data = hicon_to_rgba(sfi.hIcon);
        let _ = DestroyIcon(sfi.hIcon);
        icon_data
    }
}

unsafe fn hicon_to_rgba(
    hicon: windows::Win32::UI::WindowsAndMessaging::HICON,
) -> Option<AppIconData> {
    let mut icon_info = ICONINFO::default();
    if GetIconInfo(hicon, &mut icon_info).is_err() {
        return None;
    }

    let result = read_icon_bitmaps(&icon_info);

    if !icon_info.hbmColor.is_invalid() {
        let _ = DeleteObject(icon_info.hbmColor);
    }
    if !icon_info.hbmMask.is_invalid() {
        let _ = DeleteObject(icon_info.hbmMask);
    }

    result
}

unsafe fn read_icon_bitmaps(icon_info: &ICONINFO) -> Option<AppIconData> {
    if icon_info.hbmColor.is_invalid() {
        return None;
    }

    let mut bmp = BITMAP::default();
    if GetObjectW(
        icon_info.hbmColor,
        size_of::<BITMAP>() as i32,
        Some((&mut bmp as *mut BITMAP).cast()),
    ) == 0
    {
        return None;
    }

    let width = bmp.bmWidth.max(1) as usize;
    let height = bmp.bmHeight.max(1) as usize;
    let mut bgra = vec![0u8; width * height * 4];

    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let hdc = GetDC(None);
    let scanlines = GetDIBits(
        hdc,
        icon_info.hbmColor,
        0,
        height as u32,
        Some(bgra.as_mut_ptr().cast::<c_void>()),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    let _ = ReleaseDC(None, hdc);

    if scanlines == 0 {
        return None;
    }

    let has_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);
    if !has_alpha && !icon_info.hbmMask.is_invalid() {
        apply_monochrome_mask(icon_info.hbmMask, width, height, &mut bgra);
    }

    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }

    Some(AppIconData {
        width,
        height,
        rgba: bgra,
    })
}

unsafe fn apply_monochrome_mask(
    hbm_mask: windows::Win32::Graphics::Gdi::HBITMAP,
    width: usize,
    height: usize,
    bgra: &mut [u8],
) {
    let mut mask_bmp = BITMAP::default();
    if GetObjectW(
        hbm_mask,
        size_of::<BITMAP>() as i32,
        Some((&mut mask_bmp as *mut BITMAP).cast()),
    ) == 0
    {
        return;
    }

    let stride = mask_bmp.bmWidthBytes.max(1) as usize;
    let mut mask_bits = vec![0u8; stride * height];
    let copied = GetBitmapBits(
        hbm_mask,
        mask_bits.len() as i32,
        mask_bits.as_mut_ptr().cast::<c_void>(),
    );
    if copied <= 0 {
        return;
    }

    for y in 0..height {
        for x in 0..width {
            let byte_idx = y * stride + (x / 8);
            let bit = 1u8 << (7 - (x % 8));
            let transparent = (mask_bits.get(byte_idx).copied().unwrap_or(0) & bit) != 0;
            bgra[(y * width + x) * 4 + 3] = if transparent { 0 } else { 255 };
        }
    }
}
