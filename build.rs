use std::{env, fs, path::PathBuf, process::Command};

const WINDRES: &str = "C:/Tools/w64devkit/bin";

fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("interfaz");
    resources();
}

/// Icono y datos de versión que muestra Windows en las propiedades del archivo.
fn resources() {
    println!("cargo:rerun-if-changed=icono/app.ico");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let version = env!("CARGO_PKG_VERSION");
    let numbers = format!("{},0", version.replace('.', ","));
    let icon = env::current_dir().unwrap().join("icono/app.ico").display().to_string().replace('\\', "/");
    let rc = format!(
        r#"#pragma code_page(65001)
1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "0C0A04B0"
    BEGIN
      VALUE "FileDescription", "Control Xiaomi G Pro 27i"
      VALUE "ProductName", "Control Xiaomi G Pro 27i"
      VALUE "CompanyName", "Koge"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
      VALUE "OriginalFilename", "control-xiaomi.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0C0A, 1200
  END
END
"#
    );
    let (src, obj) = (out.join("app.rc"), out.join("app_res.o"));
    fs::write(&src, rc).unwrap();
    // windres necesita el gcc de su carpeta; solo se añade al PATH de este comando.
    let path = format!("{};{}", WINDRES.replace('/', "\\"), env::var("PATH").unwrap_or_default());
    let ok = Command::new(format!("{WINDRES}/windres.exe"))
        .env("PATH", path)
        .args(["-O", "coff", "-i"])
        .arg(&src)
        .arg("-o")
        .arg(&obj)
        .status()
        .is_ok_and(|s| s.success());
    assert!(ok, "windres no pudo incrustar el icono");
    println!("cargo:rustc-link-arg-bins={}", obj.display());
}
