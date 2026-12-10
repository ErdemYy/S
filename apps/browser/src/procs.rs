//! Memory and CPU of one process, read-only (limited query right). Used for the browser's own processes only: SBrowser
//! itself and the PIDs WebView2 reports for this environment.
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

pub struct Sample {
    pub private: u64,
    pub working_set: u64,
    /// kernel + user time, 100 ns units
    pub cpu_100ns: u64,
}

fn ft(f: FILETIME) -> u64 {
    (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)
}

pub fn sample(pid: u32) -> Option<Sample> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut m = PROCESS_MEMORY_COUNTERS_EX {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..Default::default()
        };
        let mem =
            GetProcessMemoryInfo(h, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, m.cb).is_ok();
        let (mut c, mut e, mut k, mut u) = Default::default();
        let t = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u).is_ok();
        let _ = CloseHandle(h);
        (mem && t).then(|| Sample {
            private: m.PrivateUsage as u64,
            working_set: m.WorkingSetSize as u64,
            cpu_100ns: ft(k) + ft(u),
        })
    }
}
