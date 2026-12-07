//! Windows parts of voice: capture devices and Windows' microphone permission (read only), WASAPI microphone
//! capture, OneCore text-to-speech and WASAPI playback. Nothing here runs unless the shell starts it.
pub mod capture;
pub mod devices;
pub mod hash;
pub mod http;
pub mod play;
pub mod tts;

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

pub(crate) struct Com(bool);
impl Com {
    pub fn mta() -> Com {
        // SAFETY: per-thread COM initialisation, balanced in Drop
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: balances the successful CoInitializeEx above on the same thread
            unsafe { CoUninitialize() };
        }
    }
}
