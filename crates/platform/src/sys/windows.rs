//! Реализация для Windows: низкоуровневые хуки клавиатуры и мыши, SendInput,
//! слежение за активным окном, настройки указателя.
//!
//! Важно для хуков WH_*_LL: обработчик должен отвечать быстро (Windows молча
//! снимает хук, если он «задумался» дольше таймаута), поэтому внутри только
//! короткая логика без ввода-вывода.

use crate::keymap;
use crate::Handler;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use std::sync::mpsc;
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use strata_core::model::{InputId, PointerSettings};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, KEYBDINPUT, MOUSEINPUT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, GetMessageW, GetWindowTextW, GetWindowThreadProcessId,
    PeekMessageW, PostThreadMessageW, SetWindowsHookExW, SystemParametersInfoW,
    UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT,
};

pub const SUPPORTED: bool = true;

const WH_KEYBOARD_LL: i32 = 13;
const WH_MOUSE_LL: i32 = 14;
const HC_ACTION: i32 = 0;
const WM_QUIT: u32 = 0x0012;
const LLKHF_EXTENDED: u32 = 0x01;
const LLKHF_INJECTED: u32 = 0x10;
const LLMHF_INJECTED: u32 = 0x01;

static HANDLER: RwLock<Option<Arc<Handler>>> = RwLock::new(None);

/// Передаёт событие обработчику. `true` — событие надо подавить.
fn dispatch(input: &InputId, down: bool) -> bool {
    let handler = HANDLER.read().ok().and_then(|g| g.clone());
    match handler {
        Some(h) => h(input, down),
        None => false,
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION {
        let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
        // Собственные (внедрённые) нажатия не трогаем, иначе получится цикл.
        if kb.flags & LLKHF_INJECTED == 0 {
            let w = wparam as u32;
            let down = w == 0x0100 || w == 0x0104; // WM_KEYDOWN, WM_SYSKEYDOWN
            let up = w == 0x0101 || w == 0x0105; // WM_KEYUP, WM_SYSKEYUP
            if down || up {
                let ext = kb.flags & LLKHF_EXTENDED != 0;
                if let Some(name) = keymap::from_scancode(kb.scanCode as u16, ext) {
                    if dispatch(&InputId::new(name), down) {
                        return 1;
                    }
                }
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION {
        let w = wparam as u32;
        // Движение мыши самое частое событие: отсекаем его первым.
        if w != 0x0200 {
            let m = &*(lparam as *const MSLLHOOKSTRUCT);
            if m.flags & LLMHF_INJECTED == 0 {
                let x_button = (m.mouseData >> 16) & 0xFFFF;
                let event = match w {
                    0x0201 => Some(("MouseLeft", true)),
                    0x0202 => Some(("MouseLeft", false)),
                    0x0204 => Some(("MouseRight", true)),
                    0x0205 => Some(("MouseRight", false)),
                    0x0207 => Some(("MouseMiddle", true)),
                    0x0208 => Some(("MouseMiddle", false)),
                    0x020B | 0x020C => {
                        let down = w == 0x020B;
                        match x_button {
                            1 => Some(("MouseSide1", down)),
                            2 => Some(("MouseSide2", down)),
                            _ => None,
                        }
                    }
                    _ => None,
                };
                if let Some((name, down)) = event {
                    if dispatch(&InputId::new(name), down) {
                        return 1;
                    }
                }
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

/// Хуки живут в своём потоке с циклом сообщений. Drop снимает их.
pub struct Hooks {
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl Hooks {
    pub fn install(handler: Arc<Handler>) -> Result<Hooks, String> {
        if let Ok(mut g) = HANDLER.write() {
            *g = Some(handler);
        }
        let (tx, rx) = mpsc::channel::<Result<u32, String>>();
        let join = thread::Builder::new()
            .name("strata-hooks".into())
            .spawn(move || unsafe {
                let module = GetModuleHandleW(std::ptr::null());
                let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), module, 0);
                if kb.is_null() {
                    let _ = tx.send(Err(format!(
                        "не удалось установить хук клавиатуры (код {})",
                        GetLastError()
                    )));
                    return;
                }
                let ms = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), module, 0);
                if ms.is_null() {
                    let _ = tx.send(Err(format!(
                        "не удалось установить хук мыши (код {})",
                        GetLastError()
                    )));
                    UnhookWindowsHookEx(kb);
                    return;
                }
                let mut msg: MSG = zeroed();
                // Создаём очередь сообщений потока до того, как сообщим его id,
                // иначе PostThreadMessageW при быстром выключении может не дойти.
                PeekMessageW(&mut msg, null_mut(), 0, 0, 0);
                let _ = tx.send(Ok(GetCurrentThreadId()));
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {}
                UnhookWindowsHookEx(kb);
                UnhookWindowsHookEx(ms);
            })
            .map_err(|e| e.to_string())?;

        match rx.recv() {
            Ok(Ok(thread_id)) => Ok(Hooks {
                thread_id,
                join: Some(join),
            }),
            Ok(Err(e)) => {
                let _ = join.join();
                Err(e)
            }
            Err(_) => Err("поток хуков завершился неожиданно".into()),
        }
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        unsafe {
            PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
        if let Ok(mut g) = HANDLER.write() {
            *g = None;
        }
    }
}

/// Внедряет нажатие или отпускание. Клавиши идут по скан-кодам, как у
/// настоящей клавиатуры (игры с DirectInput читают именно их).
pub fn inject(input: &InputId, down: bool) {
    let name = input.0.as_str();
    unsafe {
        let mut i: INPUT = zeroed();
        if let Some((flags, data)) = mouse_event(name, down) {
            i.r#type = 0; // INPUT_MOUSE
            i.Anonymous.mi = MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            };
        } else if let Some((scan, ext)) = keymap::to_scancode(name) {
            let mut flags = 0x0008; // KEYEVENTF_SCANCODE
            if ext {
                flags |= 0x0001; // KEYEVENTF_EXTENDEDKEY
            }
            if !down {
                flags |= 0x0002; // KEYEVENTF_KEYUP
            }
            i.r#type = 1; // INPUT_KEYBOARD
            i.Anonymous.ki = KEYBDINPUT {
                wVk: 0,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            };
        } else {
            return;
        }
        SendInput(1, &i, size_of::<INPUT>() as i32);
    }
}

fn mouse_event(name: &str, down: bool) -> Option<(u32, u32)> {
    let (d, u, data) = match name {
        "MouseLeft" => (0x0002, 0x0004, 0),
        "MouseRight" => (0x0008, 0x0010, 0),
        "MouseMiddle" => (0x0020, 0x0040, 0),
        "MouseSide1" => (0x0080, 0x0100, 1),
        "MouseSide2" => (0x0080, 0x0100, 2),
        _ => return None,
    };
    Some((if down { d } else { u }, data))
}

/// Процесс и заголовок активного окна. Имя процесса пустое, если Windows
/// не даёт его узнать (например, у защищённых процессов).
pub fn foreground() -> Option<(String, String)> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut tbuf = [0u16; 512];
        let n = GetWindowTextW(hwnd, tbuf.as_mut_ptr(), tbuf.len() as i32);
        let title = String::from_utf16_lossy(&tbuf[..n.max(0) as usize]);

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
        if handle.is_null() {
            return Some((String::new(), title));
        }
        let mut size = 1024u32;
        let mut pbuf = vec![0u16; size as usize];
        let ok = QueryFullProcessImageNameW(handle, 0, pbuf.as_mut_ptr(), &mut size);
        CloseHandle(handle);
        if ok == 0 {
            return Some((String::new(), title));
        }
        let path = String::from_utf16_lossy(&pbuf[..size as usize]);
        let exe = path.rsplit('\\').next().unwrap_or("").to_owned();
        Some((exe, title))
    }
}

const SPI_GETMOUSE: u32 = 0x0003;
const SPI_SETMOUSE: u32 = 0x0004;
const SPI_GETMOUSESPEED: u32 = 0x0070;
const SPI_SETMOUSESPEED: u32 = 0x0071;

/// Меняет скорость и ускорение указателя только на время сессии
/// (без записи в профиль пользователя) и возвращает прежние значения.
/// Если приложение аварийно закроется, значения вернутся после выхода
/// из Windows или перезагрузки.
pub struct PointerGuard {
    original: Option<(u32, [i32; 3])>,
    applied: bool,
}

impl PointerGuard {
    pub fn new() -> Self {
        unsafe {
            let mut speed = 0u32;
            let mut accel = [0i32; 3];
            let ok_speed = SystemParametersInfoW(
                SPI_GETMOUSESPEED,
                0,
                &mut speed as *mut u32 as *mut c_void,
                0,
            );
            let ok_accel =
                SystemParametersInfoW(SPI_GETMOUSE, 0, accel.as_mut_ptr() as *mut c_void, 0);
            let original = (ok_speed != 0 && ok_accel != 0).then_some((speed, accel));
            Self {
                original,
                applied: false,
            }
        }
    }

    pub fn apply(&mut self, settings: Option<PointerSettings>) {
        let Some(s) = settings else {
            self.restore();
            return;
        };
        if self.original.is_none() {
            return;
        }
        unsafe {
            SystemParametersInfoW(SPI_SETMOUSESPEED, 0, s.speed as usize as *mut c_void, 0);
            // Пороги 6 и 10 и «1» — стандартные значения Windows для включённого ускорения.
            let mut accel: [i32; 3] = if s.enhance_precision {
                [6, 10, 1]
            } else {
                [0, 0, 0]
            };
            SystemParametersInfoW(SPI_SETMOUSE, 0, accel.as_mut_ptr() as *mut c_void, 0);
        }
        self.applied = true;
    }

    fn restore(&mut self) {
        if !self.applied {
            return;
        }
        if let Some((speed, mut accel)) = self.original {
            unsafe {
                SystemParametersInfoW(SPI_SETMOUSESPEED, 0, speed as usize as *mut c_void, 0);
                SystemParametersInfoW(SPI_SETMOUSE, 0, accel.as_mut_ptr() as *mut c_void, 0);
            }
        }
        self.applied = false;
    }
}

impl Default for PointerGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for PointerGuard {
    fn drop(&mut self) {
        self.restore();
    }
}
