//! The region selector: one native window over the whole virtual desktop, open only while the user selects. It reads the
//! mouse and keys that Windows sends to this window; there is no hook and no input outside it. It is excluded from
//! capture and destroyed before a frame is taken.

/// Physical virtual-screen pixels; x and y may be negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Area {
    pub fn from_points(a: (i32, i32), b: (i32, i32)) -> Area {
        Area {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            w: (a.0 - b.0).abs(),
            h: (a.1 - b.1).abs(),
        }
    }
    pub fn clamp(self, o: Area) -> Area {
        let (l, t) = (self.x.max(o.x), self.y.max(o.y));
        let r = (self.x + self.w).min(o.x + o.w);
        let b = (self.y + self.h).min(o.y + o.h);
        Area {
            x: l,
            y: t,
            w: (r - l).max(0),
            h: (b - t).max(0),
        }
    }
    pub fn union(self, o: Area) -> Area {
        if self.w <= 0 || self.h <= 0 {
            return o;
        }
        if o.w <= 0 || o.h <= 0 {
            return self;
        }
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Area {
            x,
            y,
            w: (self.x + self.w).max(o.x + o.w) - x,
            h: (self.y + self.h).max(o.y + o.h) - y,
        }
    }
    pub fn has(self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionError {
    /// one selector at a time
    Busy,
    /// an exclusive full-screen program is in front; a window cannot be put over it
    Fullscreen,
    Failed,
}

/// Smaller selections are treated as a click and ignored.
pub const MIN_SIDE: i32 = 8;

/// Blocks until the user finishes. `hint` is shown at the top of every monitor. `Ok(None)` = cancelled (Esc, right
/// click, another program came forward, the display layout changed, 60 seconds passed, or [`cancel`]).
pub fn select(hint: &str) -> Result<Option<Area>, RegionError> {
    #[cfg(windows)]
    return crate::win::overlay::select(hint);
    #[cfg(not(windows))]
    {
        let _ = hint;
        Err(RegionError::Failed)
    }
}
pub fn cancel() -> bool {
    #[cfg(windows)]
    return crate::win::overlay::cancel();
    #[cfg(not(windows))]
    false
}
