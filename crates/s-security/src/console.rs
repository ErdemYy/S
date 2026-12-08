//! Processes S started itself: Job Objects and graceful Ctrl+C (Phase 15; shared with the developer tools since
//! Phase 22, ADR-0032). Console attach / detach and the "ignore Ctrl+C" attribute belong to the whole S process, so
//! every engine that starts or interrupts console programs must use the one lock in this module.
#[cfg(windows)]
pub use win::*;

#[cfg(windows)]
mod win {
    use std::os::windows::io::AsRawHandle;
    use std::sync::Mutex;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Console::{
        AttachConsole, CTRL_C_EVENT, FreeConsole, GenerateConsoleCtrlEvent, SetConsoleCtrlHandler,
    };
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectBasicAccountingInformation, JobObjectBasicProcessIdList,
        JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
        TerminateJobObject,
    };

    pub struct Job(HANDLE);
    // SAFETY: a job handle may be used from any thread
    unsafe impl Send for Job {}
    // SAFETY: the kernel serialises operations on a job object
    unsafe impl Sync for Job {}

    impl Job {
        /// A new, empty job. `kill_on_close`: everything left in it ends when S closes the handle (or dies).
        pub fn new(kill_on_close: bool) -> Option<Job> {
            // SAFETY: plain Win32 calls on a handle S owns
            unsafe {
                let h = CreateJobObjectW(None, None).ok()?;
                let job = Job(h);
                if kill_on_close {
                    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                    SetInformationJobObject(
                        h,
                        JobObjectExtendedLimitInformation,
                        &info as *const _ as *const _,
                        std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                    )
                    .ok()?;
                }
                Some(job)
            }
        }
        /// Put a process S holds a handle to into the job.
        pub fn assign(&self, process: HANDLE) -> bool {
            // SAFETY: both handles are owned by S for the duration of the call
            unsafe { AssignProcessToJobObject(self.0, process).is_ok() }
        }
        /// `None` when the job cannot be used (the child still runs, S still holds its process handle).
        pub fn attach(child: &std::process::Child) -> Option<Job> {
            let j = Job::new(true)?;
            j.assign(HANDLE(child.as_raw_handle())).then_some(j)
        }
        pub fn terminate(&self) {
            // SAFETY: S's own job handle
            unsafe {
                let _ = TerminateJobObject(self.0, 1);
            }
        }
        /// Process ids currently in the job (at most 256 are listed).
        pub fn pids(&self) -> Vec<u32> {
            // JOBOBJECT_BASIC_PROCESS_ID_LIST: two u32 counters, then the ids (usize)
            let mut buf = [0usize; 257];
            // SAFETY: the buffer is aligned for the structure and its size is passed
            let ok = unsafe {
                QueryInformationJobObject(
                    Some(self.0),
                    JobObjectBasicProcessIdList,
                    buf.as_mut_ptr() as *mut _,
                    std::mem::size_of_val(&buf) as u32,
                    None,
                )
            };
            // ERROR_MORE_DATA still fills the part that fits
            let _ = ok;
            let listed = (buf[0] >> 32).min(256);
            buf[1..=listed].iter().map(|p| *p as u32).collect()
        }
        /// (running processes, CPU time used by the whole tree so far in ms)
        pub fn usage(&self) -> Option<(u32, f64)> {
            let mut i = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
            // SAFETY: the structure matches the information class
            unsafe {
                QueryInformationJobObject(
                    Some(self.0),
                    JobObjectBasicAccountingInformation,
                    &mut i as *mut _ as *mut _,
                    std::mem::size_of_val(&i) as u32,
                    None,
                )
                .ok()?;
            }
            Some((
                i.ActiveProcesses,
                (i.TotalUserTime + i.TotalKernelTime) as f64 / 10_000.0,
            ))
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: closed once (a kill-on-close job ends anything left of its tree)
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    /// Console attach / detach and the Ctrl+C attribute are process-wide: one delivery or spawn at a time.
    /// Holds the time of the last Ctrl+C delivery.
    static CONSOLE: Mutex<Option<std::time::Instant>> = Mutex::new(None);

    pub fn console_guard() -> std::sync::MutexGuard<'static, Option<std::time::Instant>> {
        CONSOLE.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The control event reaches S asynchronously; S's attribute stays "ignore" for a while after a delivery.
    const SETTLE: std::time::Duration = std::time::Duration::from_millis(500);

    /// ORC-10: Windows children inherit the "ignore Ctrl+C" attribute (`SetConsoleCtrlHandler(NULL, TRUE)`).
    /// S keeps it set for itself (the Ctrl+C it delivers must never end S), so a task started while it was set
    /// never received the graceful interrupt and cancel / exit fell back to the timeout. Around each spawn (under
    /// the console lock, so no delivery overlaps) S clears it so the task starts with normal Ctrl+C processing,
    /// then sets it again.
    pub fn settle(last: &Option<std::time::Instant>) {
        if let Some(t) = last {
            let since = t.elapsed();
            if since < SETTLE {
                std::thread::sleep(SETTLE - since);
            }
        }
    }

    pub fn inheritable_ctrl_c(normal: bool) {
        // SAFETY: toggling the documented per-process attribute of S itself
        unsafe {
            let _ = SetConsoleCtrlHandler(None, !normal);
        }
    }

    /// Deliver Ctrl+C to the task's own console only. S (a GUI process without a console) briefly attaches to it;
    /// S itself ignores Ctrl+C so the event never affects S.
    pub fn ctrl_c(pid: u32) -> bool {
        let mut g = console_guard();
        // SAFETY: documented console API sequence; S ignores console control events for its own process
        unsafe {
            let _ = SetConsoleCtrlHandler(None, true);
            let _ = FreeConsole();
            if AttachConsole(pid).is_err() {
                return false;
            }
            let ok = GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0).is_ok();
            let _ = FreeConsole();
            *g = Some(std::time::Instant::now());
            ok
        }
    }
}

#[cfg(not(windows))]
pub use other::*;

#[cfg(not(windows))]
mod other {
    pub struct Job;
    impl Job {
        pub fn attach(_: &std::process::Child) -> Option<Job> {
            None
        }
        pub fn terminate(&self) {}
    }
    pub fn ctrl_c(_: u32) -> bool {
        false
    }
    pub fn console_guard() -> Option<std::time::Instant> {
        None
    }
    pub fn settle(_: &Option<std::time::Instant>) {}
    pub fn inheritable_ctrl_c(_: bool) {}
}
