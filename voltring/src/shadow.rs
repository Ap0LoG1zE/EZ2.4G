//! 阴影和描边。高斯阴影横竖可分离，两张一维表相乘即可，面板范围内挖空。

// 系统快速设置面板的阴影（实测拟合）：不透明度、模糊 σ、向下偏移
const SHADOWS: [(f32, f32, f32); 2] = [(0.33, 6.1, 9.1), (0.27, 2.05, 2.2)];
pub const CORNER: f32 = 8.0;

/// 面板在缓冲区里的位置，物理像素。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panel {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

/// 面板大小没变时阴影可以沿用，只需把四个圆角里被内容盖过的像素还原。
#[derive(Default)]
pub struct Cache {
    key: Option<(Panel, u8)>,
    corners: Vec<u32>,
}

impl Cache {
    /// buf 换了新的要调用。
    pub fn clear(&mut self) {
        self.key = None;
    }

    pub fn draw(&mut self, buf: &mut [u32], stride: usize, p: Panel, margin: usize, scale: f32, edge: u8) {
        let r = ((CORNER * scale).ceil() as usize).min(p.w / 2).min(p.h / 2);
        let rows = (p.y..p.y + r).chain(p.y + p.h - r..p.y + p.h);
        let spans = rows.flat_map(|y| [y * stride + p.x, y * stride + p.x + p.w - r]);
        if self.key == Some((p, edge)) {
            for (start, saved) in spans.zip(self.corners.chunks_exact(r.max(1))) {
                buf[start..start + r].copy_from_slice(saved);
            }
        } else {
            render(buf, stride, p.w + 2 * margin, p.h + 2 * margin, p, scale, edge);
            self.corners.clear();
            for start in spans {
                self.corners.extend_from_slice(&buf[start..start + r]);
            }
            self.key = Some((p, edge));
        }
    }
}

fn erf(x: f32) -> f32 {
    // Abramowitz–Stegun 7.1.26
    let t = 1.0 / (1.0 + 0.327_591_1 * x.abs());
    let poly = t * (0.254_829_6 + t * (-0.284_496_72 + t * (1.421_413_8 + t * (-1.453_152 + t * 1.061_405_4))));
    (1.0 - poly * (-x * x).exp()).copysign(x)
}

fn ramp(len: usize, a: f32, b: f32, sigma: f32, scale: f32, peak: f32) -> Vec<f32> {
    let k = 1.0 / (sigma * std::f32::consts::SQRT_2);
    (0..len)
        .map(|i| {
            let m = (i as f32 + 0.5) / scale;
            ((erf((m - a) * k) - erf((m - b) * k)) / 2.0).max(0.0) * peak
        })
        .collect()
}

/// 圆角矩形在像素中心 (px,py) 处的覆盖率。
pub fn coverage(px: f32, py: f32, l: f32, t: f32, r: f32, b: f32, radius: f32) -> f32 {
    let (hw, hh) = ((r - l) / 2.0, (b - t) / 2.0);
    let rad = radius.min(hw).min(hh);
    let qx = (px - (l + hw)).abs() - (hw - rad);
    let qy = (py - (t + hh)).abs() - (hh - rad);
    let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad;
    (0.5 - d).clamp(0.0, 1.0)
}

/// 覆盖写入整个缓冲区（预乘 BGRA，阴影是纯黑所以只有 alpha）。
pub fn render(buf: &mut [u32], stride: usize, width: usize, height: usize, p: Panel, scale: f32, edge: u8) {
    let (l, t) = (p.x as f32 / scale, p.y as f32 / scale);
    let (r, b) = ((p.x + p.w) as f32 / scale, (p.y + p.h) as f32 / scale);
    let tables: Vec<(Vec<f32>, Vec<f32>)> = SHADOWS
        .iter()
        .map(|&(alpha, sigma, drop)| {
            (ramp(width, l, r, sigma, scale, 1.0), ramp(height, t + drop, b + drop, sigma, scale, alpha))
        })
        .collect();
    let line = scale.round().max(1.0);
    let radius = CORNER * scale;
    let (pl, pt) = (p.x as f32, p.y as f32);
    let (pr, pb) = ((p.x + p.w) as f32, (p.y + p.h) as f32);
    let corner = radius.ceil() as usize;
    let edge = f32::from(edge) / 255.0;
    for y in 0..height {
        let row = &mut buf[y * stride..y * stride + width];
        let (v0, v1) = (tables[0].1[y], tables[1].1[y]);
        // 这一行里整段都在面板内部的区间，直接清零
        let inner = if y >= p.y && y < p.y + p.h {
            let near_corner = y < p.y + corner || y + corner >= p.y + p.h;
            let inset = if near_corner { corner } else { 0 };
            let a = (p.x + inset).min(width);
            a..(p.x + p.w).saturating_sub(inset).clamp(a, width)
        } else {
            0..0
        };
        for x in (0..inner.start).chain(inner.end..width) {
            let s0 = tables[0].0[x] * v0;
            let s1 = tables[1].0[x] * v1;
            let mut a = s0 + s1 * (1.0 - s0);
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            if px > pl - line - 1.0 && px < pr + line + 1.0 && py > pt - line - 1.0 && py < pb + line + 1.0 {
                let outer = coverage(px, py, pl - line, pt - line, pr + line, pb + line, radius + line);
                a += edge * outer * (1.0 - a);
                a *= 1.0 - coverage(px, py, pl, pt, pr, pb, radius);
            }
            // 逐像素不用 round()：基线 x86_64 上它是函数调用
            row[x] = ((a * 255.0 + 0.5) as u32) << 24;
        }
        row[inner].fill(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_interior_is_empty_and_outside_is_shaded() {
        for scale in [1.0, 1.5, 2.0] {
            let m = (28.0 * scale) as usize;
            let p = Panel { x: m, y: m, w: 200, h: 100 };
            let (w, h) = (p.w + 2 * m, p.h + 2 * m);
            let mut buf = vec![u32::MAX; w * h];
            render(&mut buf, w, w, h, p, scale, 51);
            let r = (CORNER * scale).ceil() as usize;
            for y in m..m + p.h {
                for x in m..m + p.w {
                    let corner = (x < m + r || x >= m + p.w - r) && (y < m + r || y >= m + p.h - r);
                    if !corner {
                        assert_eq!(buf[y * w + x], 0, "({x},{y})");
                    }
                }
            }
            assert!(buf[(m + p.h + 2) * w + w / 2] >> 24 > 20);
            assert!(buf[0] >> 24 < 3);
        }
    }
}
