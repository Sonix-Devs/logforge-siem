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
    println!("cargo:warning=icon at {}", icon_path.display());
    let script = out_dir.join("app.rc");
    match std::fs::write(&script, source) {
        Ok(()) => println!("cargo:warning=script at {}", script.display()),
        Err(error) => {
            panic!("the icon resource script could not be written: {error}");
        }
    }
    let compiled = out_dir.join("app.res");
    let Some(compiler) = resource_compiler() else {
        panic!("no resource compiler was found to embed the icon and the version block");
    };
    println!("cargo:warning=using resource compiler {}", compiler.display());
    let result = Command::new(&compiler)
        .arg("/nologo")
        .arg("/fo")
        .arg(&compiled)
        .arg(&script)
        .output();
    match result {
        Ok(done) if done.status.success() && compiled.exists() => {
            println!("cargo:warning=the resource object is {}", compiled.display());
            println!("cargo:rustc-link-arg-bins={}", compiled.display());
        }
        Ok(done) => {
            let detail = String::from_utf8_lossy(&done.stderr);
            let out = String::from_utf8_lossy(&done.stdout);
            panic!("the icon resource was not compiled: {detail} {out}");
        }
        Err(error) => {
            panic!(
                "the icon resource compiler {} could not run: {error}",
                compiler.display()
            );
        }
    }
}

fn resource_compiler() -> Option<PathBuf> {
    for name in ["rc.exe", "rc"] {
        if Command::new(name).arg("/nologo").arg("/?").output().is_ok() {
            return Some(PathBuf::from(name));
        }
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = std::env::var("VCINSTALLDIR") {
        roots.push(PathBuf::from(dir).join("Tools/MSVC"));
    }
    if let Ok(sdk) = std::env::var("WindowsSdkDir") {
        roots.push(PathBuf::from(sdk).join("bin"));
    }
    for base in [
        "C:/Program Files/Microsoft Visual Studio/2022/Enterprise",
        "C:/Program Files/Microsoft Visual Studio/2022/Professional",
        "C:/Program Files/Microsoft Visual Studio/2022/Community",
        "C:/Program Files/Microsoft Visual Studio/2022/BuildTools",
        "C:/Program Files (x86)/Microsoft Visual Studio/2019/BuildTools",
    ] {
        roots.push(PathBuf::from(base).join("VC/Tools/MSVC"));
    }
    for root in roots {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        versions.sort();
        versions.reverse();
        for version in versions {
            for host in ["Hostx64/x64", "Hostx86/x86"] {
                let candidate = version.join(host).join("rc.exe");
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}
