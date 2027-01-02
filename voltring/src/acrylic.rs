//! 垫在界面窗口下面的亚克力窗口：Windows.UI.Composition 画刷加圆角裁剪。
//! 首选在 HostBackdrop 上叠亮度层和着色层，不行就只用 HostBackdrop。

use windows::{
    Foundation::{IPropertyValue, Numerics::Vector2, PropertyValue},
    Graphics::Effects::{IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl},
    System::DispatcherQueueController,
    UI::Composition::{
        CompositionBrush, CompositionEffectSourceParameter, Compositor, Desktop::DesktopWindowTarget,
        RectangleClip, SpriteVisual,
    },
    Win32::{
        Foundation::{BOOL, E_INVALIDARG, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        Graphics::{
            Direct2D::{
                CLSID_D2D1Blend, CLSID_D2D1Flood,
                Common::{D2D1_BLEND_MODE, D2D1_BLEND_MODE_COLOR, D2D1_BLEND_MODE_LUMINOSITY},
            },
            Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute},
        },
        System::{
            LibraryLoader::GetModuleHandleW,
            WinRT::{
                Composition::ICompositorDesktopInterop,
                CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
                Graphics::Direct2D::{GRAPHICS_EFFECT_PROPERTY_MAPPING, IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl},
            },
        },
        UI::WindowsAndMessaging::*,
    },
    core::{GUID, HSTRING, Interface, PCWSTR, Result, h, implement, w},
};

use crate::theme::{Color, Recipe};

/// D2D 的 Blend 效果：input 0 是底，input 1 叠在上面。
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Blend {
    mode: D2D1_BLEND_MODE,
    inputs: [IGraphicsEffectSource; 2],
}

/// D2D 的 Flood 效果：一块纯色。
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Flood {
    color: [f32; 4],
}

impl IGraphicsEffectSource_Impl for Blend_Impl {}
impl IGraphicsEffectSource_Impl for Flood_Impl {}

impl IGraphicsEffect_Impl for Blend_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }

    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}

impl IGraphicsEffect_Impl for Flood_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }

    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for Blend_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(CLSID_D2D1Blend)
    }

    // 只有做动画的属性才需要按名字查
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_INVALIDARG.into())
    }

    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(1)
    }

    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateUInt32(self.mode.0 as u32)?.cast(),
            _ => Err(E_INVALIDARG.into()),
        }
    }

    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        self.inputs.get(index as usize).cloned().ok_or_else(|| E_INVALIDARG.into())
    }

    fn GetSourceCount(&self) -> Result<u32> {
        Ok(2)
    }
}

impl IGraphicsEffectD2D1Interop_Impl for Flood_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(CLSID_D2D1Flood)
    }

    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_INVALIDARG.into())
    }

    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(1)
    }

    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingleArray(&self.color)?.cast(),
            _ => Err(E_INVALIDARG.into()),
        }
    }

    fn GetSource(&self, _: u32) -> Result<IGraphicsEffectSource> {
        Err(E_INVALIDARG.into())
    }

    fn GetSourceCount(&self) -> Result<u32> {
        Ok(0)
    }
}

fn flood(color: Color) -> IGraphicsEffectSource {
    let f = |v: u8| f32::from(v) / 255.0;
    Flood { color: [f(color.r), f(color.g), f(color.b), f(color.a)] }.into()
}

/// 和 WinUI 的亚克力一样叠两层：先换亮度，再着色。
/// D2D 这两个混合模式的名字和实际效果是反的：换亮度要用 COLOR，着色要用 LUMINOSITY。
fn layered_brush(compositor: &Compositor, recipe: Recipe) -> Result<CompositionBrush> {
    let host = compositor.CreateHostBackdropBrush()?;
    let backdrop = CompositionEffectSourceParameter::Create(h!("Backdrop"))?;
    let luminosity: IGraphicsEffectSource =
        Blend { mode: D2D1_BLEND_MODE_COLOR, inputs: [backdrop.cast()?, flood(recipe.luminosity)] }.into();
    let tinted: IGraphicsEffect = Blend { mode: D2D1_BLEND_MODE_LUMINOSITY, inputs: [luminosity, flood(recipe.tint)] }.into();
    let brush = compositor.CreateEffectFactory(&tinted)?.CreateBrush()?;
    brush.SetSourceParameter(h!("Backdrop"), &host)?;
    brush.cast()
}

extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// 两层配方齐全，颜色全部由材质给出，内容层不铺底色
    Layered,
    /// 只有 HostBackdrop，内容层要盖一层 tint
    Plain,
}

pub struct Acrylic {
    pub hwnd: HWND,
    pub kind: Kind,
    recipe: Recipe,
    compositor: Compositor,
    // 要活着画面才在
    _target: DesktopWindowTarget,
    sprite: SpriteVisual,
    clip: RectangleClip,
    size: (i32, i32, f32),
}

thread_local! {
    // 每个线程只能建一次调度队列
    static QUEUE: std::cell::OnceCell<Option<DispatcherQueueController>> = const { std::cell::OnceCell::new() };
}

fn brush(compositor: &Compositor, recipe: Recipe) -> Result<(CompositionBrush, Kind)> {
    match layered_brush(compositor, recipe) {
        Ok(b) => Ok((b, Kind::Layered)),
        Err(e) => {
            eprintln!("效果画刷不可用: {e}");
            Ok((compositor.CreateHostBackdropBrush()?.cast()?, Kind::Plain))
        }
    }
}

impl Acrylic {
    /// 系统不支持时返回错误，界面改用纯色底。
    pub fn new(recipe: Recipe) -> Result<Self> {
        QUEUE.with(|q| {
            q.get_or_init(|| unsafe {
                CreateDispatcherQueueController(DispatcherQueueOptions {
                    dwSize: size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_NONE,
                })
                .ok()
            });
        });
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = w!("VoltringAcrylic");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, ..Default::default() });
            // 不参与激活、不进任务栏、没有普通绘图表面
            let ex = WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_TRANSPARENT;
            let hwnd = CreateWindowExW(ex, class, w!(""), WS_POPUP, 0, 0, 1, 1, None, None, instance, None)?;
            let build = || -> Result<Self> {
                let on = BOOL(1);
                DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, (&raw const on).cast(), 4)?;
                let compositor = Compositor::new()?;
                let desktop: ICompositorDesktopInterop = compositor.cast()?;
                let target = desktop.CreateDesktopWindowTarget(hwnd, false)?;
                let sprite = compositor.CreateSpriteVisual()?;
                let (content, kind) = brush(&compositor, recipe)?;
                sprite.SetBrush(&content)?;
                let clip = compositor.CreateRectangleClip()?;
                sprite.SetClip(&clip)?;
                target.SetRoot(&sprite)?;
                Ok(Acrylic { hwnd, kind, recipe, compositor, _target: target, sprite, clip, size: (0, 0, 0.0) })
            };
            build().inspect_err(|_| {
                let _ = DestroyWindow(hwnd);
            })
        }
    }

    /// 深浅色切换后换一套配方。
    pub fn set_recipe(&mut self, recipe: Recipe) {
        if recipe == self.recipe {
            return;
        }
        if let Ok((content, kind)) = brush(&self.compositor, recipe)
            && self.sprite.SetBrush(&content).is_ok()
        {
            self.recipe = recipe;
            self.kind = kind;
        }
    }

    /// 坐标都是物理像素；排在 after 后面。
    pub fn place(&mut self, x: i32, y: i32, w: i32, h: i32, radius: f32, after: HWND) {
        if (w, h, radius) != self.size {
            self.size = (w, h, radius);
            let r = Vector2 { X: radius, Y: radius };
            let apply = || -> Result<()> {
                self.sprite.SetSize(Vector2 { X: w as f32, Y: h as f32 })?;
                self.clip.SetRight(w as f32)?;
                self.clip.SetBottom(h as f32)?;
                self.clip.SetTopLeftRadius(r)?;
                self.clip.SetTopRightRadius(r)?;
                self.clip.SetBottomLeftRadius(r)?;
                self.clip.SetBottomRightRadius(r)
            };
            let _ = apply();
        }
        unsafe {
            let _ = SetWindowPos(self.hwnd, after, x, y, w, h, SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        }
    }

    pub fn show(&self, on: bool) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
}

impl Drop for Acrylic {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
