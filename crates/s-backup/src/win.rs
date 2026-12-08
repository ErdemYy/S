//! Free space and the Recycle Bin.
use std::path::Path;

/// Free bytes available to the user on the volume that holds `p`; `None` = not known.
#[cfg(windows)]
pub fn free_space(p: &Path) -> Option<u64> {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::core::HSTRING;
    let mut free = 0u64;
    // SAFETY: the string and the out parameter live for the whole call.
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(p.as_os_str()), Some(&mut free), None, None) }
        .ok()?;
    Some(free)
}

/// Move one file to the Recycle Bin without any dialog. A volume that has no Recycle Bin deletes the file.
#[cfg(windows)]
pub fn recycle(p: &Path) -> bool {
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::UI::Shell::{
        FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOFX_RECYCLEONDELETE, FileOperation,
        IFileOperation, IShellItem, SHCreateItemFromParsingName,
    };
    use windows::core::HSTRING;
    let path = p.to_path_buf();
    // COM apartment of its own, so the caller's thread is not changed
    std::thread::spawn(move || {
        // SAFETY: COM is initialised on this fresh thread and released after every interface was dropped.
        unsafe {
            if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
                return false;
            }
            let r = (|| -> windows::core::Result<bool> {
                let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
                op.SetOperationFlags(
                    FOFX_RECYCLEONDELETE | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI,
                )?;
                let item: IShellItem =
                    SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
                op.DeleteItem(&item, None)?;
                op.PerformOperations()?;
                Ok(!op.GetAnyOperationsAborted()?.as_bool())
            })();
            CoUninitialize();
            r.unwrap_or(false) && !path.exists()
        }
    })
    .join()
    .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn free_space(_: &Path) -> Option<u64> {
    None
}
#[cfg(not(windows))]
pub fn recycle(_: &Path) -> bool {
    false
}
