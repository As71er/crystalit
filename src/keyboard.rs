use std::sync::mpsc::{Receiver, Sender};
use std::thread::JoinHandle;

use thiserror::Error;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, PostThreadMessageW, WM_HOTKEY, WM_QUIT,
};

const HOTKEY_ID: i32 = 1; // May change it if there are more hotkeys

#[derive(Debug, Error)]
pub enum HotkeyError {
    #[error("Windows API error")]
    Windows(#[from] windows::core::Error),
    #[error("an error has occurred while registering the hotkey")]
    Register(#[source] windows::core::Error),
    #[error("hotkey thread failed to start")]
    ThreadStart,
}

#[derive(Debug)]
pub enum HotkeyEvent {
    Triggered,
}

pub struct HotkeyHandle {
    receiver: Receiver<HotkeyEvent>,
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl HotkeyHandle {
    pub fn spawn(mods: u32, key: u32) -> Result<Self, HotkeyError> {
        let (tx_event, rx_event) = std::sync::mpsc::channel();
        let (tx_msg, rx_msg) = std::sync::mpsc::channel();

        let thread = std::thread::spawn(move || {
            let thread_id = unsafe { GetCurrentThreadId() };
            let h_mods = HOT_KEY_MODIFIERS(mods) | MOD_NOREPEAT;

            let register_result = unsafe { RegisterHotKey(None, HOTKEY_ID, h_mods, key) }
                .map_err(HotkeyError::Register);

            if let Err(e) = register_result {
                tx_msg.send(Err(e)).ok();
                return;
            }

            tx_msg.send(Ok(thread_id)).ok();

            Self::message_loop(&tx_event);

            let _ = unsafe { UnregisterHotKey(None, HOTKEY_ID) };
        });

        match rx_msg.recv() {
            Ok(Ok(thread_id)) => Ok(HotkeyHandle {
                receiver: rx_event,
                thread_id,
                thread: Some(thread),
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => {
                let _ = thread.join();
                Err(HotkeyError::ThreadStart)
            }
        }
    }

    pub fn try_recv(&self) -> Option<HotkeyEvent> {
        self.receiver.try_recv().ok()
    }

    fn message_loop(tx: &Sender<HotkeyEvent>) {
        let mut msg = MSG::default();

        while unsafe { GetMessageW(&mut msg, None, 0, 0) }.into() {
            if msg.message == WM_HOTKEY {
                tx.send(HotkeyEvent::Triggered).ok();
            }
        }
    }
}

impl Drop for HotkeyHandle {
    fn drop(&mut self) {
        // GetMessageW blocks indefinitely so WM_QUIT makes return 0
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }

        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

// not completed capture logic by using windows api
//static CAPTURED: Mutex<(u32, Option<u32>)> = Mutex::new((0, None));
/*
fn vk_to_mod_flag(vk: u32) -> Option<u32> {
    match vk {
        v if v == VK_LMENU.0 as u32 || v == VK_RMENU.0 as u32 => Some(MOD_ALT.0),
        v if v == VK_LCONTROL.0 as u32 || v == VK_RCONTROL.0 as u32 => Some(MOD_CONTROL.0),
        v if v == VK_LSHIFT.0 as u32 || v == VK_RSHIFT.0 as u32 => Some(MOD_SHIFT.0),
        _ => None,
    }
}

pub fn set_key() -> Option<(u32, u32)> {
    let handle: HHOOK = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0).unwrap() };

    let mut msg = MSG::default();

    println!("Waiting for input");

    while unsafe { GetMessageW(&mut msg, None, 0, 0).into() } {}

    unsafe { UnhookWindowsHookEx(handle).unwrap() };

    let (modifiers, key) = *CAPTURED.lock().unwrap();
    key.map(|k| (modifiers, k))
}

unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let modifiers = [
        VK_LMENU.0 as u32,
        VK_RMENU.0 as u32,
        VK_LCONTROL.0 as u32,
        VK_RCONTROL.0 as u32,
        VK_LSHIFT.0 as u32,
        VK_RSHIFT.0 as u32,
    ];

    let next = || unsafe { CallNextHookEx(None, code, wparam, lparam) };

    if code < 0 {
        return next();
    }

    let info = unsafe { (lparam.0 as *const KBDLLHOOKSTRUCT).read() };
    let is_keydown = wparam.0 as u32 == WM_KEYDOWN || wparam.0 as u32 == WM_SYSKEYDOWN;

    if !is_keydown {
        return next();
    }

    let vk_code = info.vkCode;
    let mut captured = CAPTURED.lock().unwrap();

    if modifiers.contains(&vk_code) {
        if let Some(flag) = vk_to_mod_flag(vk_code) {
            match captured.0 & flag != 0 {
                true => captured.0 = 0,
                false => captured.0 |= flag,
            }
        }
        return next();
    }

    captured.1 = Some(vk_code);

    unsafe { PostQuitMessage(0) };

    next()
}
 */
