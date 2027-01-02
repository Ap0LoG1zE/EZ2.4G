//! 软件模式 Direct2D + DirectWrite，画进自己的 DIB；另有 PNG 输出。不创建 D3D 设备。

use std::{cell::RefCell, collections::HashMap, ffi::c_void, mem::ManuallyDrop, path::Path};

use windows::{
    Foundation::Numerics::Matrix3x2,
    Win32::{
        Foundation::{GENERIC_WRITE, HANDLE, HWND, POINT, SIZE},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
            Imaging::*,
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::WindowsAndMessaging::{CopyImage, IMAGE_BITMAP, LR_CREATEDIBSECTION, ULW_ALPHA, UpdateLayeredWindow},
    },
    core::{HSTRING, Result, w},
};

use crate::{shadow::coverage, theme::Color};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn inset(&self, d: f32) -> Rect {
        rect(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d)
    }

    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
}

fn color(c: Color) -> D2D1_COLOR_F {
    let f = |v: u8| f32::from(v) / 255.0;
    D2D1_COLOR_F { r: f(c.r), g: f(c.g), b: f(c.b), a: f(c.a) }
}

fn premultiplied(c: Color) -> u32 {
    let mul = |v: u8| (u32::from(v) * u32::from(c.a) + 127) / 255;
    (u32::from(c.a) << 24) | (mul(c.r) << 16) | (mul(c.g) << 8) | mul(c.b)
}

/// 预乘像素整体乘以覆盖率。
fn scaled(p: u32, k: f32) -> u32 {
    let ch = |shift: u32| (((p >> shift) & 255) as f32 * k + 0.5) as u32;
    (ch(24) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

fn point(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

/// 预乘 BGRA 的自上而下 DIB 和它的内存 DC。
pub struct Canvas {
    pub dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    pub width: usize,
    pub height: usize,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        unsafe {
            let dc = CreateCompatibleDC(None);
            let bitmap = match CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, HANDLE::default(), 0) {
                Ok(b) => b,
                Err(e) => {
                    let _ = DeleteDC(dc);
                    return Err(e);
                }
            };
            let old = SelectObject(dc, bitmap);
            Ok(Canvas { dc, bitmap, old, bits: bits.cast(), width, height })
        }
    }

    /// 供 CreateIconIndirect 使用的独立副本。
    pub fn bitmap_copy(&self) -> Result<HBITMAP> {
        let copy = unsafe { CopyImage(HANDLE(self.bitmap.0), IMAGE_BITMAP, 0, 0, LR_CREATEDIBSECTION)? };
        Ok(HBITMAP(copy.0))
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.width * self.height)
        }
    }

    /// 把左上角 size 大小的内容提交给分层窗口，位置和大小一起换，不会闪。
    pub fn present(&self, hwnd: HWND, pos: (i32, i32), size: (i32, i32)) {
        let dst = POINT { x: pos.0, y: pos.1 };
        let size = SIZE { cx: size.0, cy: size.1 };
        let src = POINT::default();
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe {
            let _ = UpdateLayeredWindow(hwnd, None, Some(&dst), Some(&size), self.dc, Some(&src), None, Some(&blend), ULW_ALPHA);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap);
            let _ = DeleteDC(self.dc);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    Text(u8),
    Bold(u8),
    Icon(u8),
}

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// D2D 画进这张 WIC 位图，再把面板那一块拷进 DIB。
/// 不用 DC render target：它每帧整块读写 DC，绑定尺寸一变内存还会一直往上涨。
struct Target {
    width: u32,
    height: u32,
    bitmap: IWICBitmap,
    rt: ID2D1RenderTarget,
    brush: ID2D1SolidColorBrush,
}

pub struct Gfx {
    factory: ID2D1Factory,
    wic: IWICImagingFactory,
    target: Option<Target>,
    round_cap: ID2D1StrokeStyle,
    dwrite: IDWriteFactory,
    family: &'static str,
    icons: &'static str,
    formats: RefCell<HashMap<Font, IDWriteTextFormat>>,
}

fn pick_family(dwrite: &IDWriteFactory, names: &[&'static str]) -> &'static str {
    let mut fonts = None;
    unsafe {
        if dwrite.GetSystemFontCollection(&mut fonts, false).is_ok()
            && let Some(fonts) = fonts
        {
            for name in names {
                let (mut index, mut found) = (0, Default::default());
                if fonts.FindFamilyName(&HSTRING::from(*name), &mut index, &mut found).is_ok() && found.as_bool() {
                    return name;
                }
            }
        }
    }
    names[names.len() - 1]
}

impl Gfx {
    pub fn new() -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let round_cap = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    miterLimit: 10.0,
                    ..Default::default()
                },
                None,
            )?;
            // 独立工厂：释放时字体缓存跟着走
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?;
            let family = pick_family(&dwrite, &["Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI"]);
            let icons = pick_family(&dwrite, &["Segoe Fluent Icons", "Segoe MDL2 Assets"]);
            Ok(Gfx { factory, wic, target: None, round_cap, dwrite, family, icons, formats: RefCell::default() })
        }
    }

    fn format(&self, font: Font) -> Result<IDWriteTextFormat> {
        if let Some(f) = self.formats.borrow().get(&font) {
            return Ok(f.clone());
        }
        let (family, px, weight) = match font {
            Font::Text(px) => (self.family, px, DWRITE_FONT_WEIGHT_NORMAL),
            Font::Bold(px) => (self.family, px, DWRITE_FONT_WEIGHT_SEMI_BOLD),
            Font::Icon(px) => (self.icons, px, DWRITE_FONT_WEIGHT_NORMAL),
        };
        let px = f32::from(px);
        unsafe {
            let f = self.dwrite.CreateTextFormat(
                &HSTRING::from(family),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                px,
                w!("zh-cn"),
            )?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            // 行框固定用 Segoe UI 的度量，中文回退字体不会把基线顶偏
            let (height, baseline) = match font {
                Font::Icon(_) => (px, px),
                _ => (px * 1.330, px * 1.079),
            };
            f.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, height, baseline)?;
            let sign = self.dwrite.CreateEllipsisTrimmingSign(&f)?;
            let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
            f.SetTrimming(&trimming, &sign)?;
            self.formats.borrow_mut().insert(font, f.clone());
            Ok(f)
        }
    }

    pub fn measure(&self, text: &str, font: Font) -> f32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let run = || -> Result<f32> {
            unsafe {
                let layout = self.dwrite.CreateTextLayout(&wide, &self.format(font)?, 4000.0, 100.0)?;
                let mut m = DWRITE_TEXT_METRICS::default();
                layout.GetMetrics(&mut m)?;
                Ok(m.widthIncludingTrailingWhitespace)
            }
        };
        run().unwrap_or(0.0)
    }

    /// 开始画一帧。width、height 是整块画布的大小，尺寸不变就一直用同一个目标；
    /// panel 是这一帧要用到的像素范围，直接铺上底色。
    pub fn begin(&mut self, width: usize, height: usize, panel: (usize, usize), scale: f32, fill: Color) -> Result<()> {
        let (width, height) = (width as u32, height as u32);
        if self.target.as_ref().is_none_or(|t| t.width != width || t.height != height) {
            self.target = None;
            unsafe {
                let bitmap = self.wic.CreateBitmap(width, height, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
                let rt = self.factory.CreateWicBitmapRenderTarget(
                    &bitmap,
                    &D2D1_RENDER_TARGET_PROPERTIES {
                        r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                        ..Default::default()
                    },
                )?;
                rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                let brush = rt.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?;
                self.target = Some(Target { width, height, bitmap, rt, brush });
            }
        }
        // 底色直接写内存，比让 D2D Clear 快
        unsafe {
            let area = WICRect { X: 0, Y: 0, Width: panel.0.min(width as usize) as i32, Height: panel.1.min(height as usize) as i32 };
            let lock = self.target().bitmap.Lock(&area, WICBitmapLockWrite.0 as u32)?;
            let (mut len, mut data) = (0, std::ptr::null_mut());
            lock.GetDataPointer(&mut len, &mut data)?;
            let stride = lock.GetStride()? as usize / 4;
            let pixels = std::slice::from_raw_parts_mut(data.cast::<u32>(), len as usize / 4);
            let value = premultiplied(fill);
            for row in 0..area.Height as usize {
                pixels[row * stride..][..area.Width as usize].fill(value);
            }
        }
        unsafe {
            let rt = self.rt();
            rt.SetDpi(96.0 * scale, 96.0 * scale);
            rt.BeginDraw();
            rt.SetTransform(&Matrix3x2::identity());
        }
        Ok(())
    }

    // 只在 begin 成功之后调用
    fn target(&self) -> &Target {
        self.target.as_ref().expect("begin 之前不能绘制")
    }

    fn rt(&self) -> &ID2D1RenderTarget {
        &self.target().rt
    }

    pub fn end(&self) -> Result<()> {
        unsafe { self.rt().EndDraw(None, None) }
    }

    /// 把画好内容左上角 w×h 叠到 dst 的 (x, y) 处（预乘 BGRA），四角按圆角裁掉。
    pub fn blend_into(&self, dst: &mut [u32], stride: usize, (x, y, w, h): (usize, usize, usize, usize), radius: f32) -> Result<()> {
        let target = self.target();
        let (w, h) = (w.min(target.width as usize), h.min(target.height as usize));
        let area = WICRect { X: 0, Y: 0, Width: w as i32, Height: h as i32 };
        let corner = (radius.ceil() as usize).min(w / 2).min(h / 2);
        unsafe {
            let lock = target.bitmap.Lock(&area, WICBitmapLockRead.0 as u32)?;
            let (mut len, mut data) = (0, std::ptr::null_mut());
            lock.GetDataPointer(&mut len, &mut data)?;
            let src_stride = lock.GetStride()? as usize / 4;
            let src = std::slice::from_raw_parts(data.cast::<u32>(), len as usize / 4);
            for row in 0..h {
                let from = &src[row * src_stride..][..w];
                let to = &mut dst[(y + row) * stride + x..][..w];
                // 圆角以外直接覆盖，下面的阴影在面板内部本来就是空的
                let cut = if row < corner || row + corner >= h { corner } else { 0 };
                to[cut..w - cut].copy_from_slice(&from[cut..w - cut]);
                for i in (0..cut).chain(w - cut..w) {
                    let cover = coverage(i as f32 + 0.5, row as f32 + 0.5, 0.0, 0.0, w as f32, h as f32, radius);
                    to[i] = over(scaled(from[i], cover), to[i]);
                }
            }
        }
        Ok(())
    }

    pub fn offset(&self, x: f32, y: f32) {
        unsafe { self.rt().SetTransform(&Matrix3x2::translation(x, y)) }
    }

    pub fn push_clip(&self, r: Rect) {
        unsafe { self.rt().PushAxisAlignedClip(&r.d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) }
    }

    pub fn pop_clip(&self) {
        unsafe { self.rt().PopAxisAlignedClip() }
    }

    /// 整组透明度：组内图形先合成再整体淡化。
    pub fn push_opacity(&self, bounds: Rect, opacity: f32) {
        let params = D2D1_LAYER_PARAMETERS {
            contentBounds: bounds.d2d(),
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        unsafe { self.rt().PushLayer(&params, None) }
    }

    pub fn pop_opacity(&self) {
        unsafe { self.rt().PopLayer() }
    }

    fn paint(&self, c: Color) -> &ID2D1SolidColorBrush {
        unsafe { self.target().brush.SetColor(&color(c)) };
        &self.target().brush
    }

    pub fn fill_round(&self, r: Rect, radius: f32, c: Color) {
        let rr = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius };
        unsafe { self.rt().FillRoundedRectangle(&rr, self.paint(c)) }
    }

    pub fn stroke_round(&self, r: Rect, radius: f32, width: f32, c: Color) {
        let rr = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius };
        unsafe { self.rt().DrawRoundedRectangle(&rr, self.paint(c), width, None) }
    }

    pub fn line(&self, a: (f32, f32), b: (f32, f32), width: f32, c: Color) {
        unsafe { self.rt().DrawLine(point(a.0, a.1), point(b.0, b.1), self.paint(c), width, None) }
    }

    pub fn fill_circle(&self, x: f32, y: f32, r: f32, c: Color) {
        let e = D2D1_ELLIPSE { point: point(x, y), radiusX: r, radiusY: r };
        unsafe { self.rt().FillEllipse(&e, self.paint(c)) }
    }

    pub fn stroke_circle(&self, x: f32, y: f32, r: f32, width: f32, c: Color) {
        let e = D2D1_ELLIPSE { point: point(x, y), radiusX: r, radiusY: r };
        unsafe { self.rt().DrawEllipse(&e, self.paint(c), width, None) }
    }

    /// 从 12 点方向顺时针画 turn（0～1 圈）的圆弧，两端圆头。
    pub fn arc(&self, x: f32, y: f32, r: f32, turn: f32, width: f32, c: Color) {
        let turn = turn.min(0.9999);
        let end = turn * std::f32::consts::TAU;
        let build = || -> Result<ID2D1PathGeometry> {
            unsafe {
                let path = self.factory.CreatePathGeometry()?;
                let sink = path.Open()?;
                sink.BeginFigure(point(x, y - r), D2D1_FIGURE_BEGIN_HOLLOW);
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: point(x + r * end.sin(), y - r * end.cos()),
                    size: D2D_SIZE_F { width: r, height: r },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: if turn > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                });
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                sink.Close()?;
                Ok(path)
            }
        };
        if let Ok(path) = build() {
            unsafe { self.rt().DrawGeometry(&path, self.paint(c), width, &self.round_cap) }
        }
    }

    pub fn text(&self, text: &str, font: Font, r: Rect, align: Align, c: Color) {
        let Ok(format) = self.format(font) else { return };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let align = match align {
            Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
            Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
        };
        unsafe {
            let _ = format.SetTextAlignment(align);
            self.rt().DrawText(&wide, &format, &r.d2d(), self.paint(c), D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
    }
}

/// 预乘 BGRA 的 src 盖在 dst 上。
pub fn over(src: u32, dst: u32) -> u32 {
    let keep = 255 - (src >> 24);
    let mix = |shift: u32| (((src >> shift) & 255) + (((dst >> shift) & 255) * keep + 127) / 255).min(255) << shift;
    mix(24) | mix(16) | mix(8) | mix(0)
}

/// 把不透明的 BGRA 像素存成 PNG。
pub fn save_png(path: &Path, width: u32, height: u32, pixels: &[u32]) -> Result<()> {
    let bytes: Vec<u8> = pixels.iter().flat_map(|p| p.to_le_bytes()).collect();
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = wic.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;
        let encoder = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(windows::core::Error::empty)?;
        frame.Initialize(None)?;
        frame.SetSize(width, height)?;
        let mut format = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut format)?;
        frame.WritePixels(height, width * 4, &bytes)?;
        frame.Commit()?;
        encoder.Commit()?;
    }
    Ok(())
}
