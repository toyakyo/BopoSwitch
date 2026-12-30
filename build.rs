//! 把圖示、版本資訊和 manifest（高 DPI、asInvoker）編進 exe。
//! 只在目標是 Windows 時執行；不影響執行時的資源占用。

use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=res");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let res = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("res");
    let p = |name: &str| res.join(name).to_string_lossy().replace('\\', "/");
    let ver = env::var("CARGO_PKG_VERSION").unwrap();
    let mut n = ver.split('.').map(|x| x.parse::<u16>().unwrap_or(0));
    let (a, b, c) = (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0));

    // 圖示編號：1 = 一般（也是 exe 圖示），2 = 暫停；win/mod.rs 以同樣編號載入
    let rc = format!(
        r#"1 ICON "{ico}"
2 ICON "{ico_paused}"
1 24 "{manifest}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},0
PRODUCTVERSION {a},{b},{c},0
FILEFLAGSMASK 0x3F
FILEFLAGS 0
FILEOS 0x40004
FILETYPE 1
FILESUBTYPE 0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040404B0"
    BEGIN
      VALUE "FileDescription", "BopoSwitch - Zhuyin auto switch"
      VALUE "FileVersion", "{ver}"
      VALUE "InternalName", "BopoSwitch"
      VALUE "LegalCopyright", "Copyright (c) 2026 Toya Kyo (Go-OnSoft). GPL-3.0-only"
      VALUE "OriginalFilename", "BopoSwitch.exe"
      VALUE "ProductName", "BopoSwitch"
      VALUE "ProductVersion", "{ver}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0404, 1200
  END
END
"#,
        ico = p("boposwitch.ico"),
        ico_paused = p("boposwitch-paused.ico"),
        manifest = p("BopoSwitch.manifest"),
    );
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("boposwitch.rc");
    fs::write(&out, rc).unwrap();
    embed_resource::compile(&out, embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
