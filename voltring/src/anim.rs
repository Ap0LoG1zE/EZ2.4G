//! 缓动曲线和随时间变化的数值。时间单位是毫秒，由调用方传入，方便换成虚拟时钟。

pub const POP_MS: f64 = 240.0;
pub const MORPH_AT: f64 = 140.0;
pub const MORPH_MS: f64 = 320.0;
pub const CELL_AT: f64 = 130.0;
pub const CELL_GAP: f64 = 60.0;
pub const CELL_MS: f64 = 300.0;
pub const SWEEP_MS: f64 = 650.0;
pub const HIDE_MS: f64 = 150.0;
pub const FADE_MS: f64 = 110.0;

/// 从 (0,0) 到 (1,1) 的三次贝塞尔，两个控制点为 (x1,y1)、(x2,y2)。
#[derive(Clone, Copy, Debug)]
pub struct Curve(pub f64, pub f64, pub f64, pub f64);

pub const DECELERATE: Curve = Curve(0.1, 0.9, 0.2, 1.0);
pub const STANDARD: Curve = Curve(0.55, 0.0, 0.1, 1.0);
pub const ACCELERATE: Curve = Curve(0.7, 0.0, 1.0, 0.5);
/// 改名框展开：柔和减速
pub const SOFT: Curve = Curve(0.25, 0.6, 0.2, 1.0);

impl Curve {
    pub fn value(self, p: f64) -> f64 {
        if p <= 0.0 {
            return 0.0;
        }
        if p >= 1.0 {
            return 1.0;
        }
        let at = |a: f64, b: f64, u: f64| {
            let v = 1.0 - u;
            3.0 * v * v * u * a + 3.0 * v * u * u * b + u * u * u
        };
        // x(u) 单调，二分即可，不会像牛顿法那样在平坦处发散
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if at(self.0, self.2, mid) < p {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        at(self.1, self.3, (lo + hi) / 2.0)
    }
}

pub fn progress(now: f64, start: f64, ms: f64, curve: Curve) -> f64 {
    if now >= start + ms {
        1.0
    } else if now > start {
        curve.value((now - start) / ms)
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Track {
    pub a: f64,
    pub b: f64,
    pub start: f64,
    pub ms: f64,
    pub curve: Curve,
}

impl Track {
    pub fn fixed(v: f64) -> Self {
        Track { a: v, b: v, start: 0.0, ms: 0.0, curve: DECELERATE }
    }

    pub fn new(a: f64, b: f64, start: f64, ms: f64, curve: Curve) -> Self {
        Track { a, b, start, ms, curve }
    }

    pub fn at(&self, now: f64) -> f64 {
        self.a + (self.b - self.a) * progress(now, self.start, self.ms, self.curve)
    }

    pub fn done(&self, now: f64) -> bool {
        now >= self.start + self.ms
    }

    /// 目标变了就从当前位置接着走，不会跳。
    pub fn retarget(&mut self, to: f64, now: f64, ms: f64, curve: Curve) {
        if self.b != to {
            *self = Track::new(self.at(now), to, now, ms, curve);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_have_exact_ends_and_are_monotonic() {
        for c in [DECELERATE, STANDARD, ACCELERATE] {
            assert_eq!(c.value(0.0), 0.0);
            assert_eq!(c.value(1.0), 1.0);
            let mut last = 0.0;
            for i in 0..=1000 {
                let v = c.value(i as f64 / 1000.0);
                assert!(v >= last - 1e-9, "{c:?} at {i}");
                last = v;
            }
        }
    }

    #[test]
    fn retarget_does_not_jump() {
        let mut t = Track::new(0.0, 100.0, 0.0, 320.0, STANDARD);
        let before = t.at(150.0);
        t.retarget(-50.0, 150.0, 320.0, STANDARD);
        assert!((t.at(150.0) - before).abs() < 1e-9);
        assert_eq!(t.at(470.0), -50.0);
    }
}
