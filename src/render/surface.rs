//! Safe Rust bridge to `native/surface.m` (double-buffered IOSurface + CALayer).
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{ffi::c_void, ptr::NonNull};
use winit::window::Window;

unsafe extern "C" {
    fn mr_surface_create(ns_view: *mut c_void, scale: f64) -> *mut c_void;
    fn mr_surface_next_ready(handle: *mut c_void, width: u32, height: u32) -> bool;
    fn mr_surface_begin_frame(
        handle: *mut c_void,
        width: u32,
        height: u32,
        scale: f64,
        out_ptr: *mut *mut u8,
        out_stride: *mut u32,
    ) -> bool;
    fn mr_surface_end_frame(handle: *mut c_void, present: bool);
    fn mr_surface_release(handle: *mut c_void);
    fn mr_surface_destroy(handle: *mut c_void);
    fn mr_set_app_icon(rgba: *const u8, width: u32, height: u32, title: *const libc::c_char);
}

pub struct Surface {
    raw: NonNull<c_void>,
}

pub struct LockedFrame<'a> {
    surface: &'a mut Surface,
    pub pixels: &'a mut [u32],
    pub width: usize,
    pub height: usize,
    pub stride_px: usize,
    presented: bool,
}

impl Surface {
    pub fn new(window: &Window) -> Result<Self, String> {
        let handle = window
            .window_handle()
            .map_err(|e| format!("failed to get window handle: {e}"))?;
        let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
            return Err("expected an AppKit window handle on macOS".into());
        };
        let scale = window.scale_factor();
        // SAFETY: `ns_view` is a valid AppKit NSView owned by `window` on the main thread.
        let raw = unsafe { mr_surface_create(appkit.ns_view.as_ptr(), scale) };
        let raw = NonNull::new(raw).ok_or_else(|| "failed to create CALayer surface".to_owned())?;
        Ok(Self { raw })
    }

    /// Returns `true` when the next back `IOSurface` is no longer in use by WindowServer
    /// (or when surfaces will be newly allocated for `width × height`).
    pub fn next_ready(&self, width: u32, height: u32) -> bool {
        // SAFETY: `self.raw` is valid and used exclusively on the main thread.
        unsafe { mr_surface_next_ready(self.raw.as_ptr(), width, height) }
    }

    pub fn begin_frame(&mut self, width: u32, height: u32, scale: f64) -> Option<LockedFrame<'_>> {
        if width == 0 || height == 0 {
            return None;
        }
        let mut ptr: *mut u8 = std::ptr::null_mut();
        let mut stride_bytes: u32 = 0;
        // SAFETY: `self.raw` is valid and used exclusively on the main thread.
        let ok = unsafe {
            mr_surface_begin_frame(
                self.raw.as_ptr(),
                width,
                height,
                scale,
                &raw mut ptr,
                &raw mut stride_bytes,
            )
        };
        if !ok || ptr.is_null() || stride_bytes % 4 != 0 {
            return None;
        }
        let stride_px = (stride_bytes / 4) as usize;
        let len = stride_px.checked_mul(height as usize)?;
        // SAFETY: `IOSurfaceLock` succeeded; base address is 16-byte aligned and covers
        // `stride_bytes * height` bytes until `mr_surface_end_frame` unlocks it.
        let pixels = unsafe { std::slice::from_raw_parts_mut(ptr.cast::<u32>(), len) };
        Some(LockedFrame {
            surface: self,
            pixels,
            width: width as usize,
            height: height as usize,
            stride_px,
            presented: false,
        })
    }

    /// Release both IOSurfaces and clear `layer.contents` (0 B IOSurface while hidden).
    pub fn release(&mut self) {
        // SAFETY: `self.raw` is valid on the main thread.
        unsafe { mr_surface_release(self.raw.as_ptr()) };
    }
}

impl LockedFrame<'_> {
    pub fn present(mut self) {
        self.presented = true;
        // SAFETY: `self.surface.raw` is currently locked by this frame.
        unsafe { mr_surface_end_frame(self.surface.raw.as_ptr(), true) };
    }
}

impl Drop for LockedFrame<'_> {
    fn drop(&mut self) {
        if !self.presented {
            // SAFETY: Ensure the IOSurface is always unlocked even on early return/unwind.
            unsafe { mr_surface_end_frame(self.surface.raw.as_ptr(), false) };
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: Destroys and frees the retained Obj-C `MRSurface` once.
        unsafe { mr_surface_destroy(self.raw.as_ptr()) };
    }
}

pub fn set_app_icon(icon: Option<&egui::IconData>, title: &str) {
    let title_c = std::ffi::CString::new(title).ok();
    let title_ptr = title_c.as_ref().map_or(std::ptr::null(), |s| s.as_ptr());
    let (ptr, w, h) = match icon {
        Some(icon) if !icon.is_empty() => (icon.rgba.as_ptr(), icon.width, icon.height),
        _ => (std::ptr::null(), 0, 0),
    };
    // SAFETY: Called on the main thread; Obj-C copies the pixel bytes and title immediately.
    unsafe { mr_set_app_icon(ptr, w, h, title_ptr) };
}
