// 任务栏设置里的显示名来自版本资源；GNU 工具链没有 windres，这里直接拼一个 .res
use std::{env, fs, path::PathBuf};

fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn pad(v: &mut Vec<u8>) {
    while v.len() % 4 != 0 {
        v.push(0);
    }
}

// VERSIONINFO 的通用节点：长度、值长度、类型、键名、值、子节点
fn node(key: &str, value: &[u8], value_len: u16, text: u16, children: &[Vec<u8>]) -> Vec<u8> {
    let mut v = vec![0, 0];
    v.extend(value_len.to_le_bytes());
    v.extend(text.to_le_bytes());
    v.extend(wide(key));
    pad(&mut v);
    v.extend(value);
    for c in children {
        pad(&mut v);
        v.extend(c);
    }
    let len = (v.len() as u16).to_le_bytes();
    v[..2].copy_from_slice(&len);
    v
}

fn string(key: &str, value: &str) -> Vec<u8> {
    node(key, &wide(value), value.encode_utf16().count() as u16 + 1, 1, &[])
}

// .res 里一条资源：头固定 32 字节（类型和名称都用序号）
fn entry(kind: u16, name: u16, lang: u16, data: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend((data.len() as u32).to_le_bytes());
    v.extend(32u32.to_le_bytes());
    for id in [kind, name] {
        v.extend(0xFFFFu16.to_le_bytes());
        v.extend(id.to_le_bytes());
    }
    v.extend(0u32.to_le_bytes());
    v.extend(0x30u16.to_le_bytes());
    v.extend(lang.to_le_bytes());
    v.extend([0; 8]);
    v.extend(data);
    pad(&mut v);
    v
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=app.ico");
    let mut fixed = Vec::new();
    for d in [0xFEEF04BDu32, 0x10000, 1, 0, 1, 0, 0x3F, 0, 0x40004, 1, 0, 0, 0] {
        fixed.extend(d.to_le_bytes());
    }
    let strings = [
        string("FileDescription", "Voltring"),
        string("ProductName", "Voltring"),
        string("FileVersion", "0.1.0"),
        string("ProductVersion", "0.1.0"),
        string("OriginalFilename", "Voltring.exe"),
    ];
    let table = node("080404b0", &[], 0, 1, &strings);
    let info = node("StringFileInfo", &[], 0, 1, &[table]);
    let translation = node("Translation", &[0x04, 0x08, 0xB0, 0x04], 4, 0, &[]);
    let var = node("VarFileInfo", &[], 0, 1, &[translation]);
    let root = node("VS_VERSION_INFO", &fixed, fixed.len() as u16, 0, &[info, var]);

    let mut res = entry(0, 0, 0, &[]);
    // 空白头的内存标志是 0
    res[20..22].fill(0);
    res.extend(entry(16, 1, 0x0804, &root));
    // .ico 里每张图各成一条资源（3），再加一条目录（14）；目录项末尾的文件偏移换成资源序号
    let ico = fs::read("app.ico").unwrap();
    let count = usize::from(ico[4]);
    let mut group = ico[..6].to_vec();
    for i in 0..count {
        let item = &ico[6 + 16 * i..22 + 16 * i];
        let number = |at: usize| u32::from_le_bytes(item[at..at + 4].try_into().unwrap()) as usize;
        let id = i as u16 + 1;
        res.extend(entry(3, id, 0, &ico[number(12)..number(12) + number(8)]));
        group.extend(&item[..12]);
        group.extend(id.to_le_bytes());
    }
    res.extend(entry(14, 1, 0, &group));
    let path = PathBuf::from(env::var("OUT_DIR").unwrap()).join("version.res");
    fs::write(&path, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", path.display());
}
