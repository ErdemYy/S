//! Windows' own file dialogs and "show in folder". Every call starts from an explicit user action in the browser
//! interface. Downloaded files are opened only by the user's click (after a warning for programs and scripts).
use crate::util::wide;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog,
    IFileDialog, IFileOpenDialog, IFileSaveDialog, ILCreateFromPathW, ILFree, IShellItem,
    SHCreateItemFromParsingName, SHOpenFolderAndSelectItems, SIGDN_FILESYSPATH, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

fn result_path(d: &IFileDialog) -> Option<PathBuf> {
    unsafe {
        let item: IShellItem = d.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}

fn set_folder(d: &IFileDialog, dir: &Path) {
    let w = wide(&dir.to_string_lossy());
    unsafe {
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(w.as_ptr()), None)
        {
            let _ = d.SetFolder(&item);
        }
    }
}

/// "Save as": the user picks the file; existing files need Windows' overwrite confirmation.
pub fn save(owner: HWND, dir: &Path, name: &str, filter: Option<(&str, &str)>) -> Option<PathBuf> {
    unsafe {
        let d: IFileSaveDialog =
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let base: IFileDialog = windows::core::Interface::cast(&d).ok()?;
        let opts = base.GetOptions().ok()?;
        base.SetOptions(opts | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT)
            .ok()?;
        set_folder(&base, dir);
        let n = wide(name);
        let _ = base.SetFileName(PCWSTR(n.as_ptr()));
        let (fname, fspec);
        if let Some((label, spec)) = filter {
            fname = wide(label);
            fspec = wide(spec);
            let f = [COMDLG_FILTERSPEC {
                pszName: PCWSTR(fname.as_ptr()),
                pszSpec: PCWSTR(fspec.as_ptr()),
            }];
            let _ = base.SetFileTypes(&f);
        }
        base.Show(Some(owner)).ok()?;
        result_path(&base)
    }
}

/// Picks one existing file (bookmark import).
pub fn open(owner: HWND, label: &str, spec: &str) -> Option<PathBuf> {
    unsafe {
        let d: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let base: IFileDialog = windows::core::Interface::cast(&d).ok()?;
        let opts = base.GetOptions().ok()?;
        base.SetOptions(opts | FOS_FORCEFILESYSTEM).ok()?;
        let (l, s) = (wide(label), wide(spec));
        let f = [COMDLG_FILTERSPEC {
            pszName: PCWSTR(l.as_ptr()),
            pszSpec: PCWSTR(s.as_ptr()),
        }];
        let _ = base.SetFileTypes(&f);
        base.Show(Some(owner)).ok()?;
        result_path(&base)
    }
}

/// Picks a folder (download folder setting).
pub fn folder(owner: HWND, start: &Path) -> Option<PathBuf> {
    unsafe {
        let d: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let base: IFileDialog = windows::core::Interface::cast(&d).ok()?;
        let opts = base.GetOptions().ok()?;
        base.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
            .ok()?;
        set_folder(&base, start);
        base.Show(Some(owner)).ok()?;
        result_path(&base)
    }
}

/// Explorer with the file selected (no command line is built).
pub fn reveal(p: &Path) -> bool {
    let w = wide(&p.to_string_lossy());
    unsafe {
        let pidl = ILCreateFromPathW(PCWSTR(w.as_ptr()));
        if pidl.is_null() {
            return false;
        }
        let ok = SHOpenFolderAndSelectItems(pidl, None, 0).is_ok();
        ILFree(Some(pidl));
        ok
    }
}

/// Opens a finished download with its associated program — only on the user's explicit request.
pub fn open_file(owner: HWND, p: &Path) -> bool {
    let w = wide(&p.to_string_lossy());
    let r = unsafe {
        ShellExecuteW(
            Some(owner),
            w!("open"),
            PCWSTR(w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    r.0 as isize > 32
}
