//! SMBIOS (GetSystemFirmwareTable 'RSMB'): computer/board/BIOS identity and memory modules (type 17).
//! Read-only firmware table; no driver, no elevation. Parsing is pure and unit-tested.
use crate::model::{ComputerInfo, MemInventory, MemModule};
use s_core::MetricStatus;
use windows::Win32::System::SystemInformation::{FIRMWARE_TABLE_PROVIDER, GetSystemFirmwareTable};

const RSMB: u32 = u32::from_be_bytes(*b"RSMB");

pub fn read_raw() -> Option<Vec<u8>> {
    let n = unsafe { GetSystemFirmwareTable(FIRMWARE_TABLE_PROVIDER(RSMB), 0, None) };
    if n == 0 || n > 1 << 20 {
        return None;
    }
    let mut buf = vec![0u8; n as usize];
    let got = unsafe { GetSystemFirmwareTable(FIRMWARE_TABLE_PROVIDER(RSMB), 0, Some(&mut buf)) };
    (got == n).then_some(buf)
}

pub struct Structure<'a> {
    pub kind: u8,
    pub data: &'a [u8],
    pub strings: Vec<String>,
}

impl Structure<'_> {
    fn s(&self, off: usize) -> Option<String> {
        let i = *self.data.get(off)? as usize;
        if i == 0 {
            return None;
        }
        let v = self.strings.get(i - 1)?.trim();
        let bad = [
            "",
            "Not Specified",
            "To Be Filled By O.E.M.",
            "Default string",
            "Unknown",
            "None",
            "NO DIMM",
        ];
        (!bad.iter().any(|b| b.eq_ignore_ascii_case(v))).then(|| v.to_owned())
    }
    fn w(&self, off: usize) -> Option<u16> {
        Some(u16::from_le_bytes([
            *self.data.get(off)?,
            *self.data.get(off + 1)?,
        ]))
    }
    fn d(&self, off: usize) -> Option<u32> {
        Some(u32::from_le_bytes(
            self.data.get(off..off + 4)?.try_into().ok()?,
        ))
    }
}

/// Split the raw table (after the 8-byte RawSMBIOSData header) into structures.
pub fn parse(raw: &[u8]) -> Vec<Structure<'_>> {
    let mut out = Vec::new();
    if raw.len() < 8 {
        return out;
    }
    let len = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]) as usize;
    let t = &raw[8..(8 + len).min(raw.len())];
    let mut i = 0;
    while i + 4 <= t.len() {
        let kind = t[i];
        let flen = t[i + 1] as usize;
        if flen < 4 || i + flen > t.len() {
            break;
        }
        let data = &t[i..i + flen];
        let mut j = i + flen;
        let mut strings = Vec::new();
        // string-set ends with a double NUL (an empty set is just "\0\0")
        if j + 1 < t.len() && t[j] == 0 && t[j + 1] == 0 {
            j += 2;
        } else {
            loop {
                let start = j;
                while j < t.len() && t[j] != 0 {
                    j += 1;
                }
                if j >= t.len() {
                    break;
                }
                strings.push(String::from_utf8_lossy(&t[start..j]).into_owned());
                j += 1;
                if j < t.len() && t[j] == 0 {
                    j += 1;
                    break;
                }
            }
        }
        out.push(Structure {
            kind,
            data,
            strings,
        });
        if kind == 127 {
            break;
        }
        i = j;
    }
    out
}

fn mem_kind(t: u8) -> Option<&'static str> {
    Some(match t {
        0x12 => "DDR",
        0x13 => "DDR2",
        0x18 => "DDR3",
        0x1A => "DDR4",
        0x1B => "LPDDR",
        0x1C => "LPDDR2",
        0x1D => "LPDDR3",
        0x1E => "LPDDR4",
        0x22 => "DDR5",
        0x23 => "LPDDR5",
        _ => return None,
    })
}

fn form(f: u8) -> Option<&'static str> {
    Some(match f {
        0x09 => "DIMM",
        0x0D => "SODIMM",
        0x0F => "FB-DIMM",
        0x0B => "Row of chips",
        _ => return None,
    })
}

pub fn computer(st: &[Structure]) -> ComputerInfo {
    let mut c = ComputerInfo::default();
    for s in st {
        match s.kind {
            0 => {
                c.bios = match (s.s(0x04), s.s(0x05), s.s(0x08)) {
                    (v, Some(ver), date) => Some(
                        [v, Some(ver), date]
                            .into_iter()
                            .flatten()
                            .collect::<Vec<_>>()
                            .join(" · "),
                    ),
                    _ => None,
                }
            }
            1 => {
                c.manufacturer = s.s(0x04);
                c.model = s.s(0x05);
            }
            2 => {
                c.board_vendor = s.s(0x04);
                c.board = s.s(0x05);
            }
            _ => {}
        }
    }
    c
}

pub fn memory(st: &[Structure]) -> MemInventory {
    let mut modules = Vec::new();
    let mut slots = 0u32;
    let mut saw_array = false;
    for s in st {
        if s.kind == 16 {
            saw_array = true;
            slots += s.w(0x0D).unwrap_or(0) as u32;
        }
        if s.kind != 17 {
            continue;
        }
        let size = s.w(0x0C).unwrap_or(0);
        if size == 0 || size == 0xFFFF {
            continue; // empty slot / unknown
        }
        let bytes = if size == 0x7FFF {
            s.d(0x1C).unwrap_or(0) as f64 * 1024.0 * 1024.0
        } else if size & 0x8000 != 0 {
            (size & 0x7FFF) as f64 * 1024.0
        } else {
            size as f64 * 1024.0 * 1024.0
        };
        let speed = s.w(0x15).filter(|v| *v != 0 && *v != 0xFFFF).map(u32::from);
        let conf = s.w(0x20).filter(|v| *v != 0 && *v != 0xFFFF).map(u32::from);
        modules.push(MemModule {
            slot: match (s.s(0x10), s.s(0x11)) {
                (Some(d), Some(b)) => Some(format!("{b} · {d}")),
                (d, b) => d.or(b),
            },
            capacity_bytes: bytes,
            kind: s
                .data
                .get(0x12)
                .and_then(|t| mem_kind(*t))
                .map(str::to_owned),
            speed_mts: speed,
            configured_mts: conf,
            manufacturer: s.s(0x17),
            part: s.s(0x1A),
            form: s.data.get(0x0E).and_then(|f| form(*f)).map(str::to_owned),
        });
    }
    if modules.is_empty() {
        return MemInventory {
            status: MetricStatus::Unsupported,
            reason: Some("sys.reason.smbiosNoModules".into()),
            modules,
            slots_total: None,
        };
    }
    MemInventory {
        status: MetricStatus::Available,
        reason: None,
        modules,
        slots_total: saw_array.then_some(slots).filter(|n| *n > 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(structs: &[Vec<u8>]) -> Vec<u8> {
        let body: Vec<u8> = structs.concat();
        let mut raw = vec![0, 3, 4, 0];
        raw.extend_from_slice(&(body.len() as u32).to_le_bytes());
        raw.extend(body);
        raw
    }

    #[test]
    fn parses_memory_modules_and_board() {
        // type 2 baseboard: strings "ACME", "B650"
        let mut t2 = vec![2u8, 0x08, 0x01, 0x00, 1, 2, 0, 0];
        t2.extend_from_slice(b"ACME\0B650\0\0");
        // type 17: 16 GB DDR5 SODIMM 5600, locator "DIMM A", maker "Hynix", part "HMCG"
        let mut t17 = vec![0u8; 0x22];
        t17[0] = 17;
        t17[1] = 0x22;
        t17[0x0C..0x0E].copy_from_slice(&16384u16.to_le_bytes());
        t17[0x0E] = 0x0D;
        t17[0x10] = 1;
        t17[0x12] = 0x22;
        t17[0x15..0x17].copy_from_slice(&5600u16.to_le_bytes());
        t17[0x17] = 2;
        t17[0x1A] = 3;
        t17.extend_from_slice(b"DIMM A\0Hynix\0HMCG\0\0");
        // empty slot
        let mut empty = vec![0u8; 0x22];
        empty[0] = 17;
        empty[1] = 0x22;
        empty.extend_from_slice(b"\0\0");
        let raw = table(&[t2, t17, empty, vec![127, 4, 0, 0, 0, 0]]);
        let st = parse(&raw);
        let c = computer(&st);
        assert_eq!(
            (c.board_vendor.as_deref(), c.board.as_deref()),
            (Some("ACME"), Some("B650"))
        );
        let m = memory(&st);
        assert_eq!(m.status, MetricStatus::Available);
        assert_eq!(m.modules.len(), 1, "empty slot is not a module");
        let x = &m.modules[0];
        assert_eq!(x.capacity_bytes, 16.0 * 1024.0 * 1024.0 * 1024.0);
        assert_eq!(
            (x.kind.as_deref(), x.form.as_deref(), x.speed_mts),
            (Some("DDR5"), Some("SODIMM"), Some(5600))
        );
        assert_eq!(
            (
                x.slot.as_deref(),
                x.manufacturer.as_deref(),
                x.part.as_deref()
            ),
            (Some("DIMM A"), Some("Hynix"), Some("HMCG"))
        );
    }

    #[test]
    fn no_modules_is_unsupported_not_zero() {
        let m = memory(&parse(&table(&[vec![127, 4, 0, 0, 0, 0]])));
        assert_eq!(m.status, MetricStatus::Unsupported);
        assert!(m.modules.is_empty());
        assert!(parse(&[1, 2]).is_empty());
    }
}
