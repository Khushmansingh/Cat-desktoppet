#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use std::time::Instant;

use crate::pet::{CatPet, ScreenBounds};
use crate::sprites::{CANVAS_H, CANVAS_W, SpriteBank, blit_frame, draw_heart};

type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type HMENU = *mut c_void;
type HDC = *mut c_void;
type HBITMAP = *mut c_void;
type HGDIOBJ = *mut c_void;
type LRESULT = isize;
type WPARAM = usize;
type LPARAM = isize;
type BOOL = i32;
type UINT = u32;
type DWORD = u32;
type WCHAR = u16;
type ATOM = u16;

type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;
type TIMERPROC = Option<unsafe extern "system" fn(HWND, UINT, usize, DWORD)>;

#[repr(C)]
#[derive(Clone, Copy)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SIZE {
    cx: i32,
    cy: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: UINT,
    wParam: WPARAM,
    lParam: LPARAM,
    time: DWORD,
    pt: POINT,
}

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: UINT,
    style: UINT,
    lpfnWndProc: WNDPROC,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: HINSTANCE,
    hIcon: HICON,
    hCursor: HCURSOR,
    hbrBackground: HBRUSH,
    lpszMenuName: *const WCHAR,
    lpszClassName: *const WCHAR,
    hIconSm: HICON,
}

#[repr(C)]
struct BITMAPINFOHEADER {
    biSize: DWORD,
    biWidth: i32,
    biHeight: i32,
    biPlanes: u16,
    biBitCount: u16,
    biCompression: DWORD,
    biSizeImage: DWORD,
    biXPelsPerMeter: i32,
    biYPelsPerMeter: i32,
    biClrUsed: DWORD,
    biClrImportant: DWORD,
}

#[repr(C)]
struct RGBQUAD {
    rgbBlue: u8,
    rgbGreen: u8,
    rgbRed: u8,
    rgbReserved: u8,
}

#[repr(C)]
struct BITMAPINFO {
    bmiHeader: BITMAPINFOHEADER,
    bmiColors: [RGBQUAD; 1],
}

#[repr(C)]
struct BLENDFUNCTION {
    BlendOp: u8,
    BlendFlags: u8,
    SourceConstantAlpha: u8,
    AlphaFormat: u8,
}

#[repr(C)]
struct NOTIFYICONDATAW {
    cbSize: DWORD,
    hWnd: HWND,
    uID: UINT,
    uFlags: UINT,
    uCallbackMessage: UINT,
    hIcon: HICON,
    szTip: [WCHAR; 128],
    dwState: DWORD,
    dwStateMask: DWORD,
    szInfo: [WCHAR; 256],
    uTimeoutOrVersion: UINT,
    szInfoTitle: [WCHAR; 64],
    dwInfoFlags: DWORD,
    guidItem: [u8; 16],
    hBalloonIcon: HICON,
}

const WS_POPUP: DWORD = 0x8000_0000;
const WS_VISIBLE: DWORD = 0x1000_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;
const WS_EX_LAYERED: DWORD = 0x0008_0000;
const WS_EX_NOACTIVATE: DWORD = 0x0800_0000;

const GWLP_USERDATA: i32 = -21;
const SPI_GETWORKAREA: UINT = 0x0030;
const IDI_APPLICATION: *const WCHAR = 32512 as *const WCHAR;

const BI_RGB: DWORD = 0;
const DIB_RGB_COLORS: UINT = 0;
const AC_SRC_OVER: u8 = 0x00;
const AC_SRC_ALPHA: u8 = 0x01;
const ULW_ALPHA: DWORD = 0x0000_0002;

const WM_DESTROY: UINT = 0x0002;
const WM_MOUSEACTIVATE: UINT = 0x0021;
const WM_TIMER: UINT = 0x0113;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_RBUTTONUP: UINT = 0x0205;
const WM_APP: UINT = 0x8000;
const WM_TRAYICON: UINT = WM_APP + 1;

const MA_NOACTIVATE: isize = 3;

const MF_STRING: UINT = 0x0000;
const MF_SEPARATOR: UINT = 0x0800;
const MF_UNCHECKED: UINT = 0x0000;
const MF_CHECKED: UINT = 0x0008;
const TPM_LEFTALIGN: UINT = 0x0000;
const TPM_BOTTOMALIGN: UINT = 0x0020;
const TPM_RETURNCMD: UINT = 0x0100;

const NIM_ADD: DWORD = 0x0000_0000;
const NIM_DELETE: DWORD = 0x0000_0002;
const NIF_MESSAGE: UINT = 0x0000_0001;
const NIF_ICON: UINT = 0x0000_0002;
const NIF_TIP: UINT = 0x0000_0004;

const TIMER_ID: usize = 1;
const MENU_CHASE: usize = 1001;
const MENU_SLEEP: usize = 1002;
const MENU_PLAY: usize = 1003;
const MENU_STRETCH: usize = 1004;
const MENU_PAUSE: usize = 1005;
const MENU_QUIT: usize = 1006;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(lpModuleName: *const WCHAR) -> HINSTANCE;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: *const WCHAR,
        lpWindowName: *const WCHAR,
        dwStyle: DWORD,
        X: i32,
        Y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(nExitCode: i32);
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn LoadIconW(hInstance: HINSTANCE, lpIconName: *const WCHAR) -> HICON;
    fn SetTimer(hWnd: HWND, nIDEvent: usize, uElapse: UINT, lpTimerFunc: TIMERPROC) -> usize;
    fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    fn SetCapture(hWnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
    fn SystemParametersInfoW(uiAction: UINT, uiParam: UINT, pvParam: *mut c_void, fWinIni: UINT)
    -> BOOL;
    fn UpdateLayeredWindow(
        hWnd: HWND,
        hdcDst: HDC,
        pptDst: *const POINT,
        psize: *const SIZE,
        hdcSrc: HDC,
        pptSrc: *const POINT,
        crKey: DWORD,
        pblend: *const BLENDFUNCTION,
        dwFlags: DWORD,
    ) -> BOOL;
    fn CreatePopupMenu() -> HMENU;
    fn AppendMenuW(
        hMenu: HMENU,
        uFlags: UINT,
        uIDNewItem: usize,
        lpNewItem: *const WCHAR,
    ) -> BOOL;
    fn TrackPopupMenu(
        hMenu: HMENU,
        uFlags: UINT,
        x: i32,
        y: i32,
        nReserved: i32,
        hWnd: HWND,
        prcRect: *const RECT,
    ) -> BOOL;
    fn DestroyMenu(hMenu: HMENU) -> BOOL;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: i32) -> isize;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: UINT,
        ppvBits: *mut *mut c_void,
        hSection: *mut c_void,
        offset: DWORD,
    ) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn Shell_NotifyIconW(dwMessage: DWORD, lpData: *mut NOTIFYICONDATAW) -> BOOL;
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub fn get_work_area() -> ScreenBounds {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rc as *mut RECT as *mut c_void, 0);
    }
    ScreenBounds {
        left: rc.left as f32,
        top: rc.top as f32,
        right: rc.right as f32,
        bottom: rc.bottom as f32,
    }
}

pub fn get_cursor() -> (f32, f32) {
    let mut pt = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut pt);
    }
    (pt.x as f32, pt.y as f32)
}

struct AppState {
    sprites: SpriteBank,
    pet: CatPet,
    canvas: Vec<u8>,
    mem_dc: HDC,
    dib_bmp: HBITMAP,
    dib_bits: *mut u8,
    last_tick: Instant,

    dragging: bool,
    drag_moved: bool,
    drag_start_cursor: (i32, i32),
    drag_offset: (f32, f32),
}

impl AppState {
    unsafe fn new() -> Self {
        let sprites = SpriteBank::load();
        let bounds = get_work_area();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1234567);
        let pet = CatPet::new(bounds, seed);

        let mem_dc = CreateCompatibleDC(null_mut());
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: CANVAS_W as i32,
                biHeight: -(CANVAS_H as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [RGBQUAD {
                rgbBlue: 0,
                rgbGreen: 0,
                rgbRed: 0,
                rgbReserved: 0,
            }],
        };

        let mut bits: *mut c_void = null_mut();
        let dib_bmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        SelectObject(mem_dc, dib_bmp);

        Self {
            sprites,
            pet,
            canvas: vec![0u8; CANVAS_W * CANVAS_H * 4],
            mem_dc,
            dib_bmp,
            dib_bits: bits as *mut u8,
            last_tick: Instant::now(),
            dragging: false,
            drag_moved: false,
            drag_start_cursor: (0, 0),
            drag_offset: (0.0, 0.0),
        }
    }

    unsafe fn render(&mut self, hwnd: HWND) {
        let kind = self.pet.anim_kind();
        let frames = self.sprites.frames(kind);
        let idx = self.pet.frame_idx.min(frames.len().saturating_sub(1));
        blit_frame(&mut self.canvas, &frames[idx], self.pet.facing_right);

        for h in &self.pet.hearts {
            let t = h.life / h.max_life;
            let alpha = if t < 0.2 {
                t / 0.2
            } else {
                1.0 - (t - 0.2) / 0.8
            };
            draw_heart(&mut self.canvas, h.x as i32, h.y as i32, alpha);
        }

        std::ptr::copy_nonoverlapping(self.canvas.as_ptr(), self.dib_bits, self.canvas.len());

        let dst_pt = POINT {
            x: self.pet.x.round() as i32,
            y: self.pet.y.round() as i32,
        };
        let src_pt = POINT { x: 0, y: 0 };
        let size = SIZE {
            cx: CANVAS_W as i32,
            cy: CANVAS_H as i32,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA,
        };

        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            &dst_pt,
            &size,
            self.mem_dc,
            &src_pt,
            0,
            &blend,
            ULW_ALPHA,
        );
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.dib_bmp);
            DeleteDC(self.mem_dc);
        }
    }
}

unsafe fn show_context_menu(hwnd: HWND, state: &mut AppState) {
    let menu = CreatePopupMenu();
    let chase_flag = if state.pet.always_chase {
        MF_CHECKED
    } else {
        MF_UNCHECKED
    };
    let pause_label = if state.pet.paused {
        "Resume Cat"
    } else {
        "Pause Cat"
    };

    AppendMenuW(menu, MF_STRING | chase_flag, MENU_CHASE, wide("Chase Mouse Cursor").as_ptr());
    AppendMenuW(menu, MF_STRING, MENU_SLEEP, wide("Nap on Taskbar").as_ptr());
    AppendMenuW(menu, MF_STRING, MENU_PLAY, wide("Play").as_ptr());
    AppendMenuW(menu, MF_STRING, MENU_STRETCH, wide("Stretch").as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, MENU_PAUSE, wide(pause_label).as_ptr());
    AppendMenuW(menu, MF_STRING, MENU_QUIT, wide("Quit").as_ptr());

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(menu);

    let bounds = get_work_area();
    match cmd as usize {
        MENU_CHASE => {
            state.pet.always_chase = !state.pet.always_chase;
            if state.pet.always_chase {
                state.pet.command_chase(bounds);
            }
        }
        MENU_SLEEP => state.pet.command_sleep_on_taskbar(bounds),
        MENU_PLAY => state.pet.command_play(bounds),
        MENU_STRETCH => state.pet.command_stretch(bounds),
        MENU_PAUSE => state.pet.paused = !state.pet.paused,
        MENU_QUIT => {
            DestroyWindow(hwnd);
        }
        _ => {}
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;

    match msg {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE,
        WM_TIMER => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                let now = Instant::now();
                let dt = now.duration_since(state.last_tick).as_secs_f32();
                state.last_tick = now;

                let bounds = get_work_area();
                let (cx, cy) = get_cursor();
                state.pet.update(dt, bounds, cx, cy);
                state.render(hwnd);
            }
            0
        }
        WM_LBUTTONDOWN => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                state.dragging = true;
                state.drag_moved = false;
                state.drag_start_cursor = (pt.x, pt.y);
                state.drag_offset = (pt.x as f32 - state.pet.x, pt.y as f32 - state.pet.y);
                SetCapture(hwnd);
            }
            0
        }
        WM_MOUSEMOVE => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                if state.dragging {
                    let mut pt = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut pt);
                    let dx = (pt.x - state.drag_start_cursor.0).abs();
                    let dy = (pt.y - state.drag_start_cursor.1).abs();
                    if !state.drag_moved && (dx > 5 || dy > 5) {
                        state.drag_moved = true;
                        state.pet.start_drag();
                    }
                    if state.drag_moved {
                        state.pet.x = pt.x as f32 - state.drag_offset.0;
                        state.pet.y = pt.y as f32 - state.drag_offset.1;
                        state.render(hwnd);
                    }
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                if state.dragging {
                    state.dragging = false;
                    ReleaseCapture();
                    let bounds = get_work_area();
                    if state.drag_moved {
                        state.pet.end_drag(bounds);
                    } else {
                        state.pet.on_click(bounds);
                    }
                    state.render(hwnd);
                }
            }
            0
        }
        WM_RBUTTONUP => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                show_context_menu(hwnd, state);
            }
            0
        }
        WM_TRAYICON => {
            let event = (lparam & 0xFFFF) as UINT;
            if event == WM_RBUTTONUP || event == WM_LBUTTONUP {
                if !ptr.is_null() {
                    let state = &mut *ptr;
                    show_context_menu(hwnd, state);
                }
            }
            0
        }
        WM_DESTROY => {
            if !ptr.is_null() {
                let _ = Box::from_raw(ptr);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run() {
    unsafe {
        let hinstance = GetModuleHandleW(null());
        let class_name = wide("TabbyCatDesktopPetClass");
        let title = wide("Tabby Cat");

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };

        RegisterClassExW(&wc);

        let ex_style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(
            ex_style,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_VISIBLE,
            100,
            100,
            CANVAS_W as i32,
            CANVAS_H as i32,
            null_mut(),
            null_mut(),
            hinstance,
            null_mut(),
        );

        let mut state = Box::new(AppState::new());
        state.render(hwnd);
        let state_ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

        // Register System Tray icon
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAYICON;
        nid.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
        let tip = wide("Tabby Desktop Pet (Right-click for menu)");
        let copy_len = tip.len().min(nid.szTip.len());
        nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);
        Shell_NotifyIconW(NIM_ADD, &mut nid);

        SetTimer(hwnd, TIMER_ID, 16, None);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        Shell_NotifyIconW(NIM_DELETE, &mut nid);
    }
}
