//! Native folder picker (Phase 04). The only way a discovery root enters S: the user chooses a folder in the
//! Windows dialog. The frontend can ask for the dialog but cannot pass a path. Runs on its own STA thread.
//! Test mode only (`S_TEST_DATA_DIR` valid): `S_TEST_PICK_FOLDER` answers the dialog with a folder that must also
//! sit directly in the temp directory with the `s-test-` prefix — automated QA never sees the user's folders.
use std::path::PathBuf;

pub const TEST_ENV: &str = "S_TEST_PICK_FOLDER";
/// Test mode only: answers the executable dialog with a file inside a `s-test-*` folder directly in temp. Several
/// files may be given separated by `;` — each call returns the next one (cycling).
pub const TEST_FILE_ENV: &str = "S_TEST_PICK_FILE";
static TEST_FILE_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Test mode only: answers the document dialog with a file inside a `s-test-*` folder directly in temp.
pub const TEST_DOC_ENV: &str = "S_TEST_PICK_DOC";

#[derive(Clone, Copy)]
enum Filter {
    Exe,
    Document,
    Backup,
    Image,
    /// Phase 27: any file (Note Studio refuses programs itself)
    Any,
    Notes,
}

/// Native "open file" dialog for one file of any type (Phase 27 attachments). `Ok(None)` = cancelled.
pub fn pick_any(owner: Option<isize>, title: &str) -> Result<Option<PathBuf>, ()> {
    pick_one(owner, title, Filter::Any)
}

/// Native "open file" dialog for one Markdown or text file (Phase 27 import).
pub fn pick_notes(owner: Option<isize>, title: &str) -> Result<Option<PathBuf>, ()> {
    pick_one(owner, title, Filter::Notes)
}

/// Native "open file" dialog for one image (Phase 23). The file is untrusted: only its content decides what it is.
pub fn pick_image(owner: Option<isize>, title: &str) -> Result<Option<PathBuf>, ()> {
    pick_one(owner, title, Filter::Image)
}

/// Native "open file" dialog for one S backup (Phase 21). The file is untrusted: `s-backup` vets it.
pub fn pick_backup(owner: Option<isize>, title: &str) -> Result<Option<PathBuf>, ()> {
    pick_one(owner, title, Filter::Backup)
}

/// Native "open file" dialog limited to executables (Phase 05: user-selected workspace apps). Shortcuts are not
/// followed (the chosen file itself is returned and vetted by `s-security::apps`). `Ok(None)` = cancelled.
pub fn pick_exe(owner: Option<isize>, title: &str) -> Result<Option<PathBuf>, ()> {
    if crate::datadir::test_data_dir().is_some() {
        let all = std::env::var(TEST_FILE_ENV).unwrap_or_default();
        let list: Vec<&str> = all.split(';').filter(|x| !x.is_empty()).collect();
        if list.is_empty() {
            return Ok(None);
        }
        let i = TEST_FILE_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % list.len();
        return Ok(Some(PathBuf::from(list[i])).filter(|p| {
            p.parent()
                .and_then(|d| crate::datadir::validate(d, &std::env::temp_dir()))
                .is_some()
        }));
    }
    let title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    std::thread::Builder::new()
        .name("s-file-picker".into())
        .spawn(move || file_dialog(owner, &title, Filter::Exe))
        .map_err(|_| ())?
        .join()
        .map_err(|_| ())?
}

/// Native "open file" dialog for one document (Phase 08 knowledge source). The returned file is vetted by the
/// knowledge engine (supported type, not a sensitive name, not in a forbidden location). `Ok(None)` = cancelled.
pub fn pick_document(owner: Option<isize>, title: &str) -> Result<Option<PathBuf>, ()> {
    pick_one(owner, title, Filter::Document)
}

fn pick_one(owner: Option<isize>, title: &str, filter: Filter) -> Result<Option<PathBuf>, ()> {
    if crate::datadir::test_data_dir().is_some() {
        return Ok(std::env::var_os(TEST_DOC_ENV)
            .map(PathBuf::from)
            .filter(|p| {
                p.parent()
                    .and_then(|d| crate::datadir::validate(d, &std::env::temp_dir()))
                    .is_some()
            }));
    }
    let title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    std::thread::Builder::new()
        .name("s-doc-picker".into())
        .spawn(move || file_dialog(owner, &title, filter))
        .map_err(|_| ())?
        .join()
        .map_err(|_| ())?
}

#[cfg(windows)]
fn file_dialog(owner: Option<isize>, title: &[u16], filter: Filter) -> Result<Option<PathBuf>, ()> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
        CoInitializeEx, CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_NODEREFERENCELINKS,
        FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    use windows::core::{PCWSTR, w};
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let res = (|| -> Result<Option<PathBuf>, ()> {
            let d: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).map_err(|_| ())?;
            let opts = d.GetOptions().map_err(|_| ())?;
            d.SetOptions(
                opts | FOS_FILEMUSTEXIST
                    | FOS_FORCEFILESYSTEM
                    | FOS_NOCHANGEDIR
                    | FOS_NODEREFERENCELINKS,
            )
            .map_err(|_| ())?;
            let spec = match filter {
                Filter::Exe => COMDLG_FILTERSPEC {
                    pszName: w!("Programs (*.exe)"),
                    pszSpec: w!("*.exe"),
                },
                Filter::Backup => COMDLG_FILTERSPEC {
                    pszName: w!("S Backup (*.sbackup)"),
                    pszSpec: w!("*.sbackup"),
                },
                Filter::Image => COMDLG_FILTERSPEC {
                    pszName: w!("Images (png, jpg, webp, bmp)"),
                    pszSpec: w!("*.png;*.jpg;*.jpeg;*.webp;*.bmp"),
                },
                Filter::Document => COMDLG_FILTERSPEC {
                    pszName: w!("Documents (md, txt, pdf, docx, pptx, xlsx)"),
                    pszSpec: w!("*.md;*.markdown;*.txt;*.pdf;*.docx;*.pptx;*.xlsx"),
                },
                Filter::Any => COMDLG_FILTERSPEC {
                    pszName: w!("All files"),
                    pszSpec: w!("*.*"),
                },
                Filter::Notes => COMDLG_FILTERSPEC {
                    pszName: w!("Notes (md, txt)"),
                    pszSpec: w!("*.md;*.markdown;*.txt"),
                },
            };
            d.SetFileTypes(&[spec]).map_err(|_| ())?;
            let _ = d.SetTitle(PCWSTR(title.as_ptr()));
            let hwnd = owner.map(|h| HWND(h as *mut _));
            if d.Show(hwnd).is_err() {
                return Ok(None);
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
fn file_dialog(
    _owner: Option<isize>,
    _title: &[u16],
    _filter: Filter,
) -> Result<Option<PathBuf>, ()> {
    Err(())
}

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
