use std::{collections::VecDeque, env, fs, path::Path, sync::Mutex, thread};

use windows::{
    Win32::Graphics::Direct3D::{Fxc::D3DCompile, ID3DBlob},
    core::{PCSTR, s},
};

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <assemblyIdentity
    type="win32"
    name="NobodyNot543.NorbannerFrames"
    version="1.0.0.0"
    processorArchitecture="*"
  />
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <!-- Windows 10 and Windows 11 -->
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <asmv3:application>
    <asmv3:windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </asmv3:windowsSettings>
  </asmv3:application>
</assembly>
"#;

/// Puts Visual C++'s runtime inside the program: Windows does not come with
/// `VCRUNTIME140.dll`, and without it the program does not open. The
/// universal C runtime stays outside; every Windows 10 and 11 has it.
fn static_vcruntime() {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    for library in [
        "libvcruntimed.lib",
        "vcruntime.lib",
        "vcruntimed.lib",
        "libcmtd.lib",
        "msvcrt.lib",
        "msvcrtd.lib",
        "libucrt.lib",
        "libucrtd.lib",
    ] {
        println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB:{library}");
    }
    for library in ["libcmt.lib", "libvcruntime.lib", "ucrt.lib"] {
        println!("cargo:rustc-link-arg-bins=/DEFAULTLIB:{library}");
    }
}

fn compile(source: &str, entry: PCSTR, target: PCSTR) -> Result<Vec<u8>, String> {
    let (mut code, mut errors): (Option<ID3DBlob>, Option<ID3DBlob>) = (None, None);
    let bytes = |blob: ID3DBlob| {
        // SAFETY: A blob holds as many bytes as it says.
        unsafe {
            std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize())
                .to_vec()
        }
    };
    // SAFETY: The source outlives the call; blobs are owned locals.
    let made = unsafe {
        D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            None,
            None,
            None,
            entry,
            target,
            0,
            0,
            &mut code,
            Some(&mut errors),
        )
    };
    match (made, code) {
        (Ok(()), Some(code)) => Ok(bytes(code)),
        _ => Err(errors.map_or_else(String::new, |e| {
            String::from_utf8_lossy(&bytes(e)).into_owned()
        })),
    }
}

/// Each frame's drawing (`shaders/<name>.hlsl`), ready for the graphics card,
/// so that opening one takes no time.
fn shaders() -> Result<(), String> {
    println!("cargo:rerun-if-changed=shaders");
    let read = |name: &str| fs::read_to_string(name).map_err(|e| format!("{name}: {e}"));
    let out = env::var("OUT_DIR").map_err(|e| e.to_string())?;
    let (common, end) = (read("shaders/common.hlsl")?, read("shaders/end.hlsl")?);
    let living = (
        read("shaders/living/common.hlsl")?,
        read("shaders/living/end.hlsl")?,
    );
    let mut names = VecDeque::new();
    // The living ones take the longest: they go first.
    for (folder, lives) in [("shaders/living", true), ("shaders", false)] {
        for file in fs::read_dir(folder).map_err(|e| e.to_string())? {
            let path = file.map_err(|e| e.to_string())?.path();
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            if path.is_file() && name != "common" && name != "end" {
                names.push_back((folder, name.into_owned(), lives));
            }
        }
    }
    let empty = format!("{common}\nvoid frame(float2 p) {{}}\n{end}");
    let corners = compile(&empty, s!("vs"), s!("vs_4_0"))?;
    fs::write(Path::new(&out).join("vs.cso"), corners).map_err(|e| e.to_string())?;
    let (names, wrong) = (Mutex::new(names), Mutex::new(Vec::new()));
    thread::scope(|scope| {
        for _ in 0..thread::available_parallelism()
            .map_or(2, usize::from)
            .min(6)
        {
            scope.spawn(|| {
                while let Some((folder, name, lives)) =
                    names.lock().ok().and_then(|mut all| all.pop_front())
                {
                    let made = read(&format!("{folder}/{name}.hlsl"))
                        .and_then(|own| {
                            // That one is a picture: see `steam.hlsl`.
                            let (common, end) = match name.as_str() {
                                _ if lives => (&living.0, living.1.as_str()),
                                "steam" => (&common, ""),
                                _ => (&common, end.as_str()),
                            };
                            let whole = format!("{common}\n#line 1\n{own}\n{end}");
                            compile(&whole, s!("ps"), s!("ps_4_0"))
                        })
                        .and_then(|code| {
                            fs::write(Path::new(&out).join(format!("{name}.cso")), code)
                                .map_err(|e| e.to_string())
                        });
                    if let (Err(error), Ok(mut wrong)) = (made, wrong.lock()) {
                        wrong.push(format!("{name}: {error}"));
                    }
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap_or_default();
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("\n"))
    }
}

fn main() {
    if let Err(error) = shaders() {
        panic!("a frame's drawing is wrong: {error}");
    }
    static_vcruntime();
    println!("cargo:rerun-if-changed=art/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    let mut resources = winresource::WindowsResource::new();
    if std::path::Path::new("art/icon.ico").exists() {
        resources.set_icon("art/icon.ico");
    }
    resources.set("ProductName", "Norbanner Frames");
    resources.set("FileDescription", "Norbanner frames");
    resources.set_manifest(MANIFEST);
    if let Err(error) = resources.compile() {
        // Without a resource compiler it still runs, only without an icon.
        println!("cargo:warning=no icon or manifest: {error}");
    }
}
