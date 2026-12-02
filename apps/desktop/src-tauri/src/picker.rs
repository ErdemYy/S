//! Native folder picker (Phase 04). The only way a discovery root enters S: the user chooses a folder in the
//! Windows dialog. The frontend can ask for the dialog but cannot pass a path. Runs on its own STA thread.
//! Test mode only (`S_TEST_DATA_DIR` valid): `S_TEST_PICK_FOLDER` answers the dialog with a folder that must also
//! sit directly in the temp directory with the `s-test-` prefix — automated QA never sees the user's folders.
use std::path::PathBuf;

pub const TEST_ENV: &str = "S_TEST_PICK_FOLDER";

/// `Ok(None)` = the user cancelled.
pub fn pick_folder(owner: Option<isize>, title: &str) -> Result<Option<PathBuf>, ()> {
    if crate::datadir::test_data_dir().is_some() {
        return Ok(std::env::var_os(TEST_ENV)
            .map(PathBuf::from)
            .and_then(|p| crate::datadir::validate(&p, &std::env::temp_dir())));
    }
    let title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    std::thread::Builder::new()
        .name("s-folder-picker".into())
        .spawn(move || dialog(owner, &title))
        .map_err(|_| ())?
        .join()
        .map_err(|_| ())?
}

#[cfg(windows)]
fn dialog(owner: Option<isize>, title: &[u16]) -> Result<Option<PathBuf>, ()> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
        CoInitializeEx, CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog,
        IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    use windows::core::PCWSTR;
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let res = (|| -> Result<Option<PathBuf>, ()> {
            let d: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).map_err(|_| ())?;
            let opts = d.GetOptions().map_err(|_| ())?;
            d.SetOptions(
                opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR,
            )
            .map_err(|_| ())?;
            let _ = d.SetTitle(PCWSTR(title.as_ptr()));
            let hwnd = owner.map(|h| HWND(h as *mut _));
            if d.Show(hwnd).is_err() {
                return Ok(None); // cancelled (or closed)
            }
            let item = d.GetResult().map_err(|_| ())?;
            let p = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(|_| ())?;
            let s = p.to_string().map_err(|_| ());
            CoTaskMemFree(Some(p.0 as *const _));
            Ok(Some(PathBuf::from(s?)))
        })();
        if init.is_ok() {
            CoUninitialize();
        }
        res
    }
}

#[cfg(not(windows))]
fn dialog(_owner: Option<isize>, _title: &[u16]) -> Result<Option<PathBuf>, ()> {
    Err(())
}
