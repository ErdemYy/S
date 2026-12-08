//! Read-only probe of the real adapters (no change is made). Prints counts and states only — no names, SSIDs or
//! device ids. `cargo run -p s-control --example control_probe`
#[cfg(windows)]
fn main() {
    use s_control::os::Os;
    let os = s_control::win::WinOs;
    let t = std::time::Instant::now();
    let d = os.displays();
    println!(
        "displays {:?} n={} [{}] {} ms",
        d.avail,
        d.list.len(),
        d.list
            .iter()
            .map(|x| format!(
                "internal={} {}x{}@{} modes={} brightness={:?}/{:?}/{:?}",
                x.internal,
                x.mode.width,
                x.mode.height,
                x.mode.hz,
                x.modes.len(),
                x.brightness.avail,
                x.brightness.via,
                x.brightness.reason
            ))
            .collect::<Vec<_>>()
            .join("; "),
        t.elapsed().as_millis()
    );
    let t = std::time::Instant::now();
    let n = os.network();
    println!(
        "network conn={:?} adapters={} up={} wifi={:?} reason={:?} connected={} nets={} radios={:?} {} ms",
        n.connectivity,
        n.adapters.len(),
        n.adapters.iter().filter(|a| a.up).count(),
        n.wifi.avail,
        n.wifi.reason,
        n.wifi.connected.is_some(),
        n.wifi.networks.len(),
        n.radios
            .iter()
            .map(|r| format!("{:?} on={:?} ctl={}", r.kind, r.on, r.controllable))
            .collect::<Vec<_>>(),
        t.elapsed().as_millis()
    );
    let t = std::time::Instant::now();
    let v = os.devices();
    println!(
        "devices {:?} n={} kinds={:?} {} ms",
        v.avail,
        v.list.len(),
        v.list
            .iter()
            .map(|x| format!("{:?}/{:?}/conn={:?}", x.kind, x.bus, x.connected))
            .collect::<Vec<_>>(),
        t.elapsed().as_millis()
    );
    let p = os.power();
    println!(
        "power plans={} active={} sleep={} hibernate={}",
        p.plans.len(),
        p.plans.iter().filter(|x| x.active).count(),
        p.can_sleep,
        p.can_hibernate
    );
    let w = os.windows();
    println!("windows n={}", w.len());
}
#[cfg(not(windows))]
fn main() {}
