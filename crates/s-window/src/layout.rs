//! Ready-made layouts (Layout Studio presets). Each preset yields normalised slots per monitor; slots are filled
//! with the workspace's apps in order. Apps beyond the preset's slots keep "no layout" — never squeezed silently.
use crate::geom::NRect;
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Preset {
    Full,
    Split50,
    Split60,
    Split70,
    ThreeColumns,
    MainTwo,
    Quad,
    /// one full work-area slot per connected monitor
    MultiMonitor,
}

impl Preset {
    pub const ALL: [Preset; 8] = [
        Preset::Full,
        Preset::Split50,
        Preset::Split60,
        Preset::Split70,
        Preset::ThreeColumns,
        Preset::MainTwo,
        Preset::Quad,
        Preset::MultiMonitor,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
pub struct PresetSlot {
    /// index into the current monitor list
    pub monitor: u32,
    pub rect: NRect,
}

/// Slots of `preset` on monitor `on` (multi-monitor uses every monitor). `monitors` = number connected (≥ 1).
pub fn slots(preset: Preset, on: u32, monitors: u32) -> Vec<PresetSlot> {
    let s = |r: NRect| PresetSlot {
        monitor: on,
        rect: r,
    };
    let cols = |a: f64| {
        vec![
            s(NRect::new(0.0, 0.0, a, 1.0)),
            s(NRect::new(a, 0.0, 1.0 - a, 1.0)),
        ]
    };
    match preset {
        Preset::Full => vec![s(NRect::FULL)],
        Preset::Split50 => cols(0.5),
        Preset::Split60 => cols(0.6),
        Preset::Split70 => cols(0.7),
        Preset::ThreeColumns => (0..3)
            .map(|i| s(NRect::new(i as f64 / 3.0, 0.0, 1.0 / 3.0, 1.0)))
            .collect(),
        Preset::MainTwo => vec![
            s(NRect::new(0.0, 0.0, 0.6, 1.0)),
            s(NRect::new(0.6, 0.0, 0.4, 0.5)),
            s(NRect::new(0.6, 0.5, 0.4, 0.5)),
        ],
        Preset::Quad => vec![
            s(NRect::new(0.0, 0.0, 0.5, 0.5)),
            s(NRect::new(0.5, 0.0, 0.5, 0.5)),
            s(NRect::new(0.0, 0.5, 0.5, 0.5)),
            s(NRect::new(0.5, 0.5, 0.5, 0.5)),
        ],
        Preset::MultiMonitor => (0..monitors.max(1))
            .map(|m| PresetSlot {
                monitor: m,
                rect: NRect::FULL,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Rect, to_physical};

    #[test]
    fn every_preset_tiles_without_overlap_or_overflow() {
        let work = Rect::new(-1920, 0, 1920, 1032);
        for p in Preset::ALL {
            let sl = slots(p, 0, 2);
            assert!(!sl.is_empty());
            let rects: Vec<_> = sl
                .iter()
                .filter(|x| x.monitor == 0)
                .map(|x| to_physical(&x.rect, &work))
                .collect();
            for (i, a) in rects.iter().enumerate() {
                assert!(sl[i].rect.valid(), "{p:?}");
                assert!(
                    a.x >= work.x && a.right() <= work.right() && a.bottom() <= work.bottom(),
                    "{p:?} {a:?}"
                );
                for b in &rects[i + 1..] {
                    assert_eq!(a.overlap(b), 0, "{p:?}: {a:?} overlaps {b:?}");
                }
            }
            let covered: i64 = rects.iter().map(|r| r.area()).sum();
            assert_eq!(covered, work.area(), "{p:?} covers the work area exactly");
        }
    }

    #[test]
    fn split_ratios_and_multi_monitor() {
        assert_eq!(slots(Preset::Split70, 1, 2)[0].rect.w, 0.7);
        assert!(slots(Preset::Split70, 1, 2).iter().all(|s| s.monitor == 1));
        let mm = slots(Preset::MultiMonitor, 0, 3);
        assert_eq!(
            mm.iter().map(|s| s.monitor).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert_eq!(
            slots(Preset::MultiMonitor, 0, 0).len(),
            1,
            "always at least one monitor slot"
        );
    }
}
