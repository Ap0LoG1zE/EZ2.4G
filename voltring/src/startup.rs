//! 开机自启：在“启动”文件夹放一个指向本程序的快捷方式，不写注册表。
//! 文件夹由调用方给出，测试时换成临时目录。只认自己的“Voltring.lnk”，别的一概不碰。

use std::{
    io,
    path::{Path, PathBuf},
};

use windows::{
    Win32::{
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile, STGM_READ},
        UI::Shell::{FOLDERID_Startup, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, SLGP_RAWPATH, ShellLink},
    },
    core::{HSTRING, Interface, Result},
};

const FILE: &str = "Voltring.lnk";
pub const ARGUMENT: &str = "--startup";

/// 当前用户的“启动”文件夹。
pub fn folder() -> Option<PathBuf> {
    unsafe {
        let text = SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DEFAULT, None).ok()?;
        let path = text.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(text.0.cast()));
        path
    }
}

fn link() -> Result<IShellLinkW> {
    unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
}

/// 读快捷方式的 (目标, 参数)。
fn read(path: &Path) -> Result<(String, String)> {
    let link = link()?;
    let (mut target, mut args) = ([0u16; 1024], [0u16; 64]);
    unsafe {
        link.cast::<IPersistFile>()?.Load(&HSTRING::from(path), STGM_READ)?;
        link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
        link.GetArguments(&mut args)?;
    }
    let text = |w: &[u16]| String::from_utf16_lossy(&w[..w.iter().position(|&c| c == 0).unwrap_or(w.len())]);
    Ok((text(&target), text(&args)))
}

/// 快捷方式存在并且指向这个程序。程序挪过位置后旧快捷方式不算数，再打开一次开关就会改过来。
pub fn enabled(dir: &Path, exe: &Path) -> bool {
    let want = exe.to_string_lossy().to_lowercase();
    let path = dir.join(FILE);
    path.is_file() && read(&path).is_ok_and(|(target, _)| target.to_lowercase() == want)
}

pub fn set(dir: &Path, exe: &Path, on: bool) -> io::Result<()> {
    let path = dir.join(FILE);
    if !on {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    std::fs::create_dir_all(dir)?;
    let save = || -> Result<()> {
        let link = link()?;
        unsafe {
            link.SetPath(&HSTRING::from(exe))?;
            link.SetArguments(&HSTRING::from(ARGUMENT))?;
            if let Some(parent) = exe.parent() {
                link.SetWorkingDirectory(&HSTRING::from(parent))?;
            }
            link.cast::<IPersistFile>()?.Save(&HSTRING::from(path.as_path()), true)
        }
    };
    save().map_err(|e| io::Error::other(e.message()))
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    use super::*;

    #[test]
    fn shortcut_round_trip_in_a_temporary_folder() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join(format!("开机启动_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let exe = std::env::current_exe().unwrap();
        assert!(!enabled(&dir, &exe));
        set(&dir, &exe, false).unwrap();
        set(&dir, &exe, true).unwrap();
        assert!(enabled(&dir, &exe));
        let (target, args) = read(&dir.join(FILE)).unwrap();
        assert_eq!((target.to_lowercase(), args.as_str()), (exe.to_string_lossy().to_lowercase(), ARGUMENT));
        // 指向别处的同名快捷方式不算开着
        assert!(!enabled(&dir, &dir.join("别的.exe")));
        std::fs::write(dir.join("2.4G.lnk"), b"x").unwrap();
        set(&dir, &exe, false).unwrap();
        assert!(!enabled(&dir, &exe));
        assert!(dir.join("2.4G.lnk").exists(), "不能动别的快捷方式");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
