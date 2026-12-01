//! NVIDIA Management Library, loaded **only** from System32 (`LOAD_LIBRARY_SEARCH_SYSTEM32`), where the NVIDIA
//! driver installs it. Nothing is downloaded, bundled or searched on PATH; the current directory and the app
//! directory are never searched (DLL planting). Only read functions are resolved — no set/clock/fan/power calls
//! exist in this file. Capability-based: if the DLL or a function is missing, the value is UNSUPPORTED.
use std::ffi::c_void;
use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{PCSTR, w};

type Dev = *mut c_void;
type FnVoid = unsafe extern "C" fn() -> i32;
type FnCount = unsafe extern "C" fn(*mut u32) -> i32;
type FnHandle = unsafe extern "C" fn(u32, *mut Dev) -> i32;
type FnU32Arg = unsafe extern "C" fn(Dev, u32, *mut u32) -> i32;
type FnU32 = unsafe extern "C" fn(Dev, *mut u32) -> i32;
type FnPci = unsafe extern "C" fn(Dev, *mut PciInfo) -> i32;

#[repr(C)]
struct PciInfo {
    bus_id_legacy: [u8; 16],
    domain: u32,
    bus: u32,
    device: u32,
    pci_device_id: u32,
    pci_sub_system_id: u32,
    bus_id: [u8; 32],
}

pub struct Nvml {
    lib: HMODULE,
    shutdown: FnVoid,
    temp: Option<FnU32Arg>,
    threshold: Option<FnU32Arg>,
    power: Option<FnU32>,
    clock: Option<FnU32Arg>,
    pub devices: Vec<NvDevice>,
}

pub struct NvDevice {
    h: Dev,
    /// (device << 16) | vendor — matches DXGI DeviceId/VendorId
    pub pci_device_id: u32,
    pub pci_sub_system_id: u32,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NvReading {
    pub temp_c: Option<f64>,
    pub slowdown_c: Option<f64>,
    pub power_w: Option<f64>,
    pub clock_core: Option<f64>,
    pub clock_mem: Option<f64>,
}

unsafe fn sym<T: Copy>(lib: HMODULE, name: &[u8]) -> Option<T> {
    let p = unsafe { GetProcAddress(lib, PCSTR(name.as_ptr())) }?;
    Some(unsafe { std::mem::transmute_copy::<_, T>(&p) })
}

impl Nvml {
    /// `None` when there is no NVIDIA driver (not an error).
    pub fn load() -> Option<Self> {
        let lib =
            unsafe { LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
        let init: Option<FnVoid> = unsafe { sym(lib, b"nvmlInit_v2\0") };
        let shutdown: Option<FnVoid> = unsafe { sym(lib, b"nvmlShutdown\0") };
        let count: Option<FnCount> = unsafe { sym(lib, b"nvmlDeviceGetCount_v2\0") };
        let handle: Option<FnHandle> = unsafe { sym(lib, b"nvmlDeviceGetHandleByIndex_v2\0") };
        let pci: Option<FnPci> = unsafe { sym(lib, b"nvmlDeviceGetPciInfo_v3\0") };
        let (Some(init), Some(shutdown), Some(count), Some(handle), Some(pci)) =
            (init, shutdown, count, handle, pci)
        else {
            unsafe {
                let _ = FreeLibrary(lib);
            }
            return None;
        };
        if unsafe { init() } != 0 {
            unsafe {
                let _ = FreeLibrary(lib);
            }
            return None;
        }
        let mut n = 0u32;
        let mut devices = Vec::new();
        if unsafe { count(&mut n) } == 0 {
            for i in 0..n.min(16) {
                let mut h: Dev = std::ptr::null_mut();
                if unsafe { handle(i, &mut h) } != 0 {
                    continue;
                }
                let mut p: PciInfo = unsafe { std::mem::zeroed() };
                if unsafe { pci(h, &mut p) } == 0 {
                    devices.push(NvDevice {
                        h,
                        pci_device_id: p.pci_device_id,
                        pci_sub_system_id: p.pci_sub_system_id,
                    });
                }
            }
        }
        Some(Self {
            lib,
            shutdown,
            temp: unsafe { sym(lib, b"nvmlDeviceGetTemperature\0") },
            threshold: unsafe { sym(lib, b"nvmlDeviceGetTemperatureThreshold\0") },
            power: unsafe { sym(lib, b"nvmlDeviceGetPowerUsage\0") },
            clock: unsafe { sym(lib, b"nvmlDeviceGetClockInfo\0") },
            devices,
        })
    }

    pub fn find(&self, vendor_id: u32, device_id: u32, subsys: u32) -> Option<usize> {
        let id = (device_id << 16) | (vendor_id & 0xFFFF);
        let same: Vec<usize> = self
            .devices
            .iter()
            .enumerate()
            .filter(|(_, d)| d.pci_device_id == id)
            .map(|(i, _)| i)
            .collect();
        match same.len() {
            0 => None,
            1 => Some(same[0]),
            _ => same
                .into_iter()
                .find(|i| self.devices[*i].pci_sub_system_id == subsys),
        }
    }

    pub fn read(&self, i: usize) -> NvReading {
        let Some(d) = self.devices.get(i) else {
            return NvReading::default();
        };
        let get_arg = |f: Option<FnU32Arg>, arg: u32| -> Option<f64> {
            let f = f?;
            let mut v = 0u32;
            (unsafe { f(d.h, arg, &mut v) } == 0).then_some(v as f64)
        };
        NvReading {
            temp_c: get_arg(self.temp, 0),          // NVML_TEMPERATURE_GPU
            slowdown_c: get_arg(self.threshold, 1), // NVML_TEMPERATURE_THRESHOLD_SLOWDOWN
            power_w: self.power.and_then(|f| {
                let mut mw = 0u32;
                (unsafe { f(d.h, &mut mw) } == 0).then_some(mw as f64 / 1000.0)
            }),
            clock_core: get_arg(self.clock, 0), // NVML_CLOCK_GRAPHICS
            clock_mem: get_arg(self.clock, 2),  // NVML_CLOCK_MEM
        }
    }
}

impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe {
            (self.shutdown)();
            let _ = FreeLibrary(self.lib);
        }
    }
}
