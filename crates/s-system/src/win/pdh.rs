//! Minimal PDH query wrapper. Counters are added with their **English** path (`PdhAddEnglishCounterW`) so the
//! same code works on localized Windows (this machine is Turkish). A query lives on the sampler thread only.
use super::{pwstr, wide};
use windows::Win32::System::Performance::{
    PDH_FMT, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER,
    PDH_HQUERY, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue, PdhOpenQueryW,
};
use windows::core::PCWSTR;

const PDH_MORE_DATA: u32 = 0x8000_07D2;
/// PDH_FMT_NOCAP100 (0x8000): utility counters may exceed 100 — S clamps explicitly where it reports.
const FMT: PDH_FMT = PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000);

pub struct Query {
    h: PDH_HQUERY,
    counters: Vec<Option<PDH_HCOUNTER>>,
    /// number of successful collections (rate counters need ≥ 2)
    pub collected: u32,
}

impl Query {
    pub fn open() -> Option<Self> {
        let mut h = PDH_HQUERY::default();
        let r = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut h) };
        (r == 0).then_some(Self {
            h,
            counters: Vec::new(),
            collected: 0,
        })
    }
    /// Adds a counter; returns its index. A missing counter (old driver, no GPU …) is kept as `None`.
    pub fn add(&mut self, path: &str) -> usize {
        let w = wide(path);
        let mut c = PDH_HCOUNTER::default();
        let r = unsafe { PdhAddEnglishCounterW(self.h, PCWSTR(w.as_ptr()), 0, &mut c) };
        self.counters.push((r == 0).then_some(c));
        self.counters.len() - 1
    }
    pub fn has(&self, i: usize) -> bool {
        self.counters.get(i).is_some_and(Option::is_some)
    }
    pub fn collect(&mut self) -> bool {
        let ok = unsafe { PdhCollectQueryData(self.h) } == 0;
        if ok {
            self.collected = self.collected.saturating_add(1);
        }
        ok
    }
    pub fn value(&self, i: usize) -> Option<f64> {
        let c = (*self.counters.get(i)?)?;
        let mut v = PDH_FMT_COUNTERVALUE::default();
        let r = unsafe { PdhGetFormattedCounterValue(c, FMT, None, &mut v) };
        if r != 0 || v.CStatus > 1 {
            return None;
        }
        let d = unsafe { v.Anonymous.doubleValue };
        d.is_finite().then_some(d)
    }
    /// All instances of a wildcard counter: (instance name, value). Invalid instances are skipped.
    pub fn array(&self, i: usize) -> Option<Vec<(String, f64)>> {
        let c = (*self.counters.get(i)?)?;
        let mut size = 0u32;
        let mut count = 0u32;
        let r = unsafe { PdhGetFormattedCounterArrayW(c, FMT, &mut size, &mut count, None) };
        if r != PDH_MORE_DATA || size == 0 {
            return if r == 0 { Some(vec![]) } else { None };
        }
        // u64 storage keeps the item array 8-byte aligned
        let mut buf = vec![0u64; (size as usize).div_ceil(8) + 1];
        let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        let r = unsafe { PdhGetFormattedCounterArrayW(c, FMT, &mut size, &mut count, Some(items)) };
        if r != 0 {
            return None;
        }
        let mut out = Vec::with_capacity(count as usize);
        for k in 0..count as usize {
            let it = unsafe { &*items.add(k) };
            if it.FmtValue.CStatus > 1 {
                continue;
            }
            let v = unsafe { it.FmtValue.Anonymous.doubleValue };
            if v.is_finite() {
                out.push((unsafe { pwstr(it.szName.0) }, v));
            }
        }
        Some(out)
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.h);
        }
    }
}
