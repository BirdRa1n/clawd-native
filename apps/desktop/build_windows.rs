//! What Windows reads in the program's file, written as the resource compiler would, so that
//! none is needed.

use resvg::{tiny_skia, usvg};
use std::path::Path;

const ICON: &str = "../../packaging/icon.svg";
/// For up to 24 pixels, where the face of the other one is lost.
const SMALL: &str = "../../packaging/icon-small.svg";
/// Small in lists and titles, on displays of any scale, and large on the desktop.
const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;
const RT_MANIFEST: u16 = 24;
const ENGLISH: u16 = 0x0409;
const UNICODE: u16 = 1200;

/// `name` of the file without its ending, and what Windows calls it.
pub fn add_resources(out: &Path, name: &str, title: &str) {
    println!("cargo::rerun-if-changed={ICON}");
    println!("cargo::rerun-if-changed={SMALL}");
    println!("cargo::rerun-if-changed=../desktop/build_windows.rs");
    let icons = SIZES.map(drawn);
    // An empty one says that the file is of this kind.
    let mut file = Vec::new();
    add(&mut file, 0, 0, &[]);
    for (at, icon) in icons.iter().enumerate() {
        add(&mut file, RT_ICON, at as u16 + 1, icon);
    }
    // The program loads it by this number, and the Explorer shows the first one.
    add(&mut file, RT_GROUP_ICON, 1, &group(&icons));
    add(&mut file, RT_VERSION, 1, &version(name, title));
    add(&mut file, RT_MANIFEST, 1, MANIFEST.as_bytes());
    let path = out.join("program.res");
    std::fs::write(&path, file).unwrap();
    println!("cargo::rustc-link-arg-bins={}", path.display());
}

fn words(to: &mut Vec<u8>, words: &[u16]) {
    for word in words {
        to.extend(word.to_le_bytes());
    }
}

fn pad(to: &mut Vec<u8>) {
    to.resize(to.len().next_multiple_of(4), 0);
}

fn add(file: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    file.extend((data.len() as u32).to_le_bytes());
    file.extend(32_u32.to_le_bytes());
    // Both by number.
    words(file, &[0xFFFF, kind, 0xFFFF, name]);
    file.extend(0_u32.to_le_bytes());
    let (flags, language) = if kind == 0 { (0, 0) } else { (0x1030, ENGLISH) };
    words(file, &[flags, language]);
    file.extend([0; 8]);
    file.extend(data);
    pad(file);
}

/// The icon as a PNG of this side.
fn drawn(side: u32) -> Vec<u8> {
    let svg = std::fs::read(if side <= 24 { SMALL } else { ICON }).unwrap();
    let tree = usvg::Tree::from_data(&svg, &usvg::Options::default(), &usvg::Resolvers::default())
        .unwrap();
    let mut pixmap = tiny_skia::Pixmap::new(side, side).unwrap();
    let (x, y) = (
        side as f32 / tree.size().width(),
        side as f32 / tree.size().height(),
    );
    // Without the margin of the drawing where every pixel counts.
    let margin = if (25..=48).contains(&side) { 88.0 } else { 0.0 };
    let whole = tree.size().width();
    let grown = whole / (whole - 2.0 * margin);
    let scale =
        tiny_skia::Transform::from_translate(-margin, -margin).post_scale(x * grown, y * grown);
    resvg::render(&tree, scale, &mut pixmap.as_mut());
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, side, side);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    // PNG's colours are not multiplied by their alpha.
    let pixels = pixmap.pixels().iter().map(|pixel| pixel.demultiply());
    let bytes: Vec<u8> = pixels
        .flat_map(|it| [it.red(), it.green(), it.blue(), it.alpha()])
        .collect();
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&bytes).unwrap();
    writer.finish().unwrap();
    png
}

fn group(icons: &[Vec<u8>]) -> Vec<u8> {
    let mut data = Vec::new();
    words(&mut data, &[0, 1, icons.len() as u16]);
    for (at, (side, icon)) in SIZES.iter().zip(icons).enumerate() {
        // 256 is written as 0.
        data.extend([*side as u8, *side as u8, 0, 0]);
        words(&mut data, &[1, 32]);
        data.extend((icon.len() as u32).to_le_bytes());
        words(&mut data, &[at as u16 + 1]);
    }
    data
}

/// A part of the version: its name, its value and the parts in it.
fn part(name: &str, text: bool, value: &[u8], inner: &[Vec<u8>]) -> Vec<u8> {
    let mut data = Vec::new();
    // A text is counted in letters.
    let length = value.len() / if text { 2 } else { 1 };
    words(&mut data, &[0, length as u16, u16::from(text)]);
    words(
        &mut data,
        &name.encode_utf16().chain([0]).collect::<Vec<_>>(),
    );
    pad(&mut data);
    data.extend(value);
    for one in inner {
        pad(&mut data);
        data.extend(one);
    }
    let length = data.len() as u16;
    data[..2].copy_from_slice(&length.to_le_bytes());
    data
}

fn version(name: &str, title: &str) -> Vec<u8> {
    let version = env!("CARGO_PKG_VERSION");
    let mut numbers = version.split(['.', '-']).map(|n| n.parse().unwrap_or(0));
    let mut next = || numbers.next().unwrap_or(0_u32);
    let (high, low) = (next() << 16 | next(), next() << 16);
    // An application for Windows, with the same numbers for the file and the product.
    let fixed = [
        0xFEEF_04BD,
        0x0001_0000,
        high,
        low,
        high,
        low,
        0x3F,
        0,
        0x0004_0004,
        1,
        0,
        0,
        0,
    ];
    let fixed: Vec<u8> = fixed.iter().flat_map(|it: &u32| it.to_le_bytes()).collect();
    let text = |name: &str, value: &str| {
        let mut bytes = Vec::new();
        words(
            &mut bytes,
            &value.encode_utf16().chain([0]).collect::<Vec<_>>(),
        );
        part(name, true, &bytes, &[])
    };
    let texts = [
        // What the Task Manager and the Startup page call it.
        text("FileDescription", title),
        text("FileVersion", version),
        text("InternalName", name),
        text("OriginalFilename", &format!("{name}.exe")),
        text("ProductName", "Clawd Native"),
        text("ProductVersion", version),
    ];
    let table = part(&format!("{ENGLISH:04x}{UNICODE:04x}"), true, &[], &texts);
    let mut spoken = Vec::new();
    words(&mut spoken, &[ENGLISH, UNICODE]);
    let inner = [
        part("StringFileInfo", true, &[], &[table]),
        part(
            "VarFileInfo",
            true,
            &[],
            &[part("Translation", false, &spoken, &[])],
        ),
    ];
    part("VS_VERSION_INFO", false, &fixed, &inner)
}

/// Real pixels on every display, the controls of today, and long paths where they are on.
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="dev.birdra1n.clawd-native" version="1.0.0.0"/>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
      processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
  </windowsSettings></application>
</assembly>
"#;
