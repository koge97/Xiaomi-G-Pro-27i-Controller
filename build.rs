use std::{env, fs, path::PathBuf, process::Command};

const WINDRES: &str = "C:/Tools/w64devkit/bin";

fn main() {
    if env::var("CARGO_CFG_WINDOWS").is_err() {
        return; // command line only
    }
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("interface");
    resources();
}

/// Icon and version data that Windows shows in the file's properties.
fn resources() {
    println!("cargo:rerun-if-changed=icon/app.ico");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let version = env!("CARGO_PKG_VERSION");
    let numbers = format!("{},0", version.replace('.', ","));
    let icon = env::current_dir().unwrap().join("icon/app.ico").display().to_string().replace('\\', "/");
    let rc = format!(
        r#"#pragma code_page(65001)
1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "Xiaomi G Pro 27i Controller"
      VALUE "ProductName", "Xiaomi G Pro 27i Controller"
      VALUE "CompanyName", "Koge"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
      VALUE "OriginalFilename", "control-xiaomi.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
    );
    let (src, obj) = (out.join("app.rc"), out.join("app_res.o"));
    fs::write(&src, rc).unwrap();
    // windres needs the gcc in its folder; it is added to the PATH of this command only.
    let path = format!("{};{}", WINDRES.replace('/', "\\"), env::var("PATH").unwrap_or_default());
    let ok = Command::new(format!("{WINDRES}/windres.exe"))
        .env("PATH", path)
        .args(["-O", "coff", "-i"])
        .arg(&src)
        .arg("-o")
        .arg(&obj)
        .status()
        .is_ok_and(|s| s.success());
    assert!(ok, "windres could not embed the icon");
    println!("cargo:rustc-link-arg-bins={}", obj.display());
}
