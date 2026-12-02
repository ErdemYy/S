//! Local TCP/UDP endpoints (GetExtendedTcpTable / GetExtendedUdpTable, owner PID). READ_ONLY.
//! Only local listening/bound endpoints are reported; remote addresses are not collected (an established
//! connection is only counted). A listening port is not interpreted as "reachable from the internet", and the
//! port number is never used to guess the application.
use crate::model::PortRow;
use s_core::MetricStatus;
use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr};
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID,
    MIB_UDP6ROW_OWNER_PID, MIB_UDPROW_OWNER_PID, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};

const AF_INET: u32 = 2;
const AF_INET6: u32 = 23;
const LISTEN: u32 = 2;
const ESTABLISHED: u32 = 5;

pub fn bind_class(addr: &str) -> &'static str {
    match addr {
        "0.0.0.0" | "::" => "all",
        a if a.starts_with("127.") || a == "::1" => "loopback",
        _ => "specific",
    }
}

fn port_of(raw: u32) -> u16 {
    u16::from_be((raw & 0xFFFF) as u16)
}

fn table(tcp: bool, af: u32) -> Option<Vec<u64>> {
    let mut size = 0u32;
    let call = |buf: Option<*mut core::ffi::c_void>, size: &mut u32| unsafe {
        if tcp {
            GetExtendedTcpTable(buf, size, false, af, TCP_TABLE_OWNER_PID_ALL, 0)
        } else {
            GetExtendedUdpTable(buf, size, false, af, UDP_TABLE_OWNER_PID, 0)
        }
    };
    let _ = call(None, &mut size);
    for _ in 0..4 {
        if size == 0 || size > 32 * 1024 * 1024 {
            return None;
        }
        let mut buf = vec![0u64; (size as usize).div_ceil(8) + 64];
        let mut s = (buf.len() * 8) as u32;
        match call(Some(buf.as_mut_ptr() as *mut _), &mut s) {
            0 => return Some(buf),
            122 => size = s, // ERROR_INSUFFICIENT_BUFFER: the table grew
            _ => return None,
        }
    }
    None
}

/// Rows of a `MIB_*TABLE_OWNER_PID` buffer: `dwNumEntries: u32` followed by the row array.
///
/// # Safety
/// `buf` must hold a table of `T` rows written by GetExtended{Tcp,Udp}Table. The entry count is
/// additionally clamped to what fits in `buf`, so a bad count can never read past the buffer.
unsafe fn rows<T>(buf: &[u64]) -> &[T] {
    let offset = std::mem::align_of::<T>().max(4);
    let n = buf.first().map_or(0, |w| *w as u32 as usize);
    let cap = (buf.len() * 8).saturating_sub(offset) / std::mem::size_of::<T>().max(1);
    // u64 storage is 8-aligned; offset is a multiple of align_of::<T>() (T aligns to 4 or 8)
    let p = unsafe { (buf.as_ptr() as *const u8).add(offset) } as *const T;
    unsafe { std::slice::from_raw_parts(p, n.min(cap)) }
}

pub fn list(names: &HashMap<u32, String>) -> Result<Vec<PortRow>, (MetricStatus, &'static str)> {
    let mut out: Vec<PortRow> = Vec::new();
    let mut conns: HashMap<(u32, u16), u32> = HashMap::new();
    let mut push = |proto: &str, v6: bool, addr: String, port: u16, state: u32, pid: u32| {
        if proto == "tcp" && state == ESTABLISHED {
            *conns.entry((pid, port)).or_insert(0) += 1;
            return;
        }
        if proto == "tcp" && state != LISTEN {
            return;
        }
        if !out
            .iter()
            .any(|r| r.proto == proto && r.addr == addr && r.port == port && r.pid == pid)
        {
            out.push(PortRow {
                proto: proto.into(),
                ipv6: v6,
                bind: bind_class(&addr).into(),
                addr,
                port,
                state: if proto == "tcp" { "listen" } else { "bound" }.into(),
                pid,
                process: names.get(&pid).cloned(),
                connections: 0,
            });
        }
    };
    let mut any = false;
    if let Some(b) = table(true, AF_INET) {
        any = true;
        for r in unsafe { rows::<MIB_TCPROW_OWNER_PID>(&b) } {
            push(
                "tcp",
                false,
                Ipv4Addr::from(r.dwLocalAddr.to_ne_bytes()).to_string(),
                port_of(r.dwLocalPort),
                r.dwState,
                r.dwOwningPid,
            );
        }
    }
    if let Some(b) = table(true, AF_INET6) {
        any = true;
        for r in unsafe { rows::<MIB_TCP6ROW_OWNER_PID>(&b) } {
            push(
                "tcp",
                true,
                Ipv6Addr::from(r.ucLocalAddr).to_string(),
                port_of(r.dwLocalPort),
                r.dwState,
                r.dwOwningPid,
            );
        }
    }
    if let Some(b) = table(false, AF_INET) {
        any = true;
        for r in unsafe { rows::<MIB_UDPROW_OWNER_PID>(&b) } {
            push(
                "udp",
                false,
                Ipv4Addr::from(r.dwLocalAddr.to_ne_bytes()).to_string(),
                port_of(r.dwLocalPort),
                0,
                r.dwOwningPid,
            );
        }
    }
    if let Some(b) = table(false, AF_INET6) {
        any = true;
        for r in unsafe { rows::<MIB_UDP6ROW_OWNER_PID>(&b) } {
            push(
                "udp",
                true,
                Ipv6Addr::from(r.ucLocalAddr).to_string(),
                port_of(r.dwLocalPort),
                0,
                r.dwOwningPid,
            );
        }
    }
    if !any {
        return Err((MetricStatus::Error, "sys.reason.osError"));
    }
    for r in out.iter_mut().filter(|r| r.proto == "tcp") {
        r.connections = conns.get(&(r.pid, r.port)).copied().unwrap_or(0);
    }
    out.sort_by_key(|r| (r.proto != "tcp", r.port, r.ipv6));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_count_is_clamped_to_the_buffer() {
        // synthetic buffer: header claims 1,000,000 rows, buffer holds room for 2 TCP rows only
        let row = std::mem::size_of::<MIB_TCPROW_OWNER_PID>();
        let mut buf = vec![0u64; (4 + 2 * row).div_ceil(8)];
        buf[0] = 1_000_000;
        assert_eq!(unsafe { rows::<MIB_TCPROW_OWNER_PID>(&buf) }.len(), 2);
        buf[0] = 1;
        assert_eq!(unsafe { rows::<MIB_TCPROW_OWNER_PID>(&buf) }.len(), 1);
        assert_eq!(unsafe { rows::<MIB_TCPROW_OWNER_PID>(&[]) }.len(), 0);
    }

    #[test]
    fn bind_classes_and_port_byte_order() {
        assert_eq!(bind_class("0.0.0.0"), "all");
        assert_eq!(bind_class("::"), "all");
        assert_eq!(bind_class("127.0.0.1"), "loopback");
        assert_eq!(bind_class("::1"), "loopback");
        assert_eq!(bind_class("192.168.1.5"), "specific");
        // 3000 in network byte order stored in the low 16 bits
        assert_eq!(port_of(u16::to_be(3000) as u32), 3000);
    }

    #[test]
    fn sees_a_real_listener() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let rows = list(&HashMap::new()).unwrap();
        let r = rows
            .iter()
            .find(|r| r.port == port && r.proto == "tcp")
            .expect("own listener visible");
        assert_eq!((r.bind.as_str(), r.pid), ("loopback", std::process::id()));
    }

    /// `cargo test -p s-system dump_tcp_listeners -- --ignored --nocapture` → "addr|port|pid" lines (diagnostics)
    #[test]
    #[ignore]
    fn dump_tcp_listeners() {
        for r in list(&HashMap::new())
            .unwrap()
            .iter()
            .filter(|r| r.proto == "tcp")
        {
            println!("TCP {}|{}|{}", r.addr, r.port, r.pid);
        }
    }
}
