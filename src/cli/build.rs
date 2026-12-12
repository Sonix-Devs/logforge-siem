use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/icon/logforge-siem.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:warning=building the icon resource for a windows target");
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let icon = manifest.join("../../assets/icon/logforge-siem.ico");
    if !icon.exists() {
        println!("cargo:warning=the icon file was not found at {}", icon.display());
        return;
    }
    let icon_path = icon.canonicalize().unwrap_or(icon);
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("out dir"));
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0-dev".to_string());
    let numeric: Vec<u32> = version
        .split('.')
        .map(|piece| {
            piece
                .chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse::<u32>()
                .unwrap_or(0)
        })
        .collect();
    let major = numeric.first().copied().unwrap_or(0);
    let minor = numeric.get(1).copied().unwrap_or(1);
    let patch = numeric.get(2).copied().unwrap_or(0);
    let source = format!(
        concat!(
            "1 ICON \"{}\"\n",
            "1 VERSIONINFO\n",
            "FILEVERSION {},{},{},0\n",
            "PRODUCTVERSION {},{},{},0\n",
            "FILEOS 0x40004\n",
            "FILETYPE 0x1\n",
            "{{\n",
            "BLOCK \"StringFileInfo\"\n",
            "{{\n",
            "BLOCK \"040904E4\"\n",
            "{{\n",
            "VALUE \"CompanyName\", \"Sonix-Devs\\0\"\n",
            "VALUE \"FileDescription\", \"LogForge-SIEM command line and service runner\\0\"\n",
            "VALUE \"FileVersion\", \"{}\\0\"\n",
            "VALUE \"InternalName\", \"logforge\\0\"\n",
            "VALUE \"OriginalFilename\", \"logforge.exe\\0\"\n",
            "VALUE \"ProductName\", \"LogForge-SIEM\\0\"\n",
            "VALUE \"ProductVersion\", \"{}\\0\"\n",
            "}}\n",
            "}}\n",
            "BLOCK \"VarFileInfo\"\n",
            "{{\n",
            "VALUE \"Translation\", 0x0409, 0x04E4\n",
            "}}\n",
            "}}\n"
        ),
        icon_path.display(),
        major,
        minor,
        patch,
        major,
        minor,
        patch,
        version,
        version,
    );
    let script = out_dir.join("app.rc");
    if std::fs::write(&script, source).is_err() {
        println!("cargo:warning=the icon resource script could not be written");
        return;
    }
    let compiled = out_dir.join("app.res");
    let compiler = resource_compiler();
    println!("cargo:warning=using resource compiler {compiler}");
    let result = Command::new(&compiler)
        .arg("/nologo")
        .arg("/fo")
        .arg(&compiled)
        .arg(&script)
        .output();
    match result {
        Ok(done) if done.status.success() => {
            println!("cargo:rustc-link-arg-bins={}", compiled.display());
        }
        Ok(done) => {
            let detail = String::from_utf8_lossy(&done.stderr);
            println!("cargo:warning=the icon resource was not compiled: {detail}");
        }
        Err(error) => {
            println!("cargo:warning=the icon resource compiler {compiler} is unavailable: {error}");
        }
    }
}

fn resource_compiler() -> String {
    if Command::new("rc.exe")
        .arg("/?")
        .output()
        .map(|done| done.status.success() || !done.stdout.is_empty() || !done.stderr.is_empty())
        .unwrap_or(false)
    {
        return "rc.exe".to_string();
    }
    let listed = Command::new("vswhere")
        .args([
            "-latest",
            "-products",
            "*",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
            "-property",
            "installationPath",
        ])
        .output();
    if let Ok(done) = listed {
        if done.status.success() {
            let root = String::from_utf8_lossy(&done.stdout).trim().to_string();
            if !root.is_empty() {
                let bin = PathBuf::from(root).join("VC/Tools/MSVC");
                if let Ok(entries) = std::fs::read_dir(&bin) {
                    for entry in entries.flatten() {
                        let candidate = entry.path().join("bin/Hostx64/x64/rc.exe");
                        if candidate.exists() {
                            return candidate.display().to_string();
                        }
                    }
                }
            }
        }
    }
    "rc.exe".to_string()
}
