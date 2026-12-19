use crate::Settings;
use std::{
    fs, io,
    path::{Path, PathBuf},
};
pub fn file() -> io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name("Oblivion.json"))
}
pub fn decode(bytes: &[u8]) -> io::Result<Settings> {
    let mut v: serde_json::Value = serde_json::from_slice(bytes)?;
    if let Some(o) = v.as_object_mut() {
        if let Some(old) = o.remove("device") {
            if let Some(n) = old["toggle"].as_u64() {
                if !(1..=11).contains(&n) {
                    return Err(io::Error::other("Invalid toggle"));
                }
                o.entry("toggle").or_insert((111 + n).into());
            }
        }
        for key in ["toggle", "hotkey"] {
            if let Some(text) = o.get(key).and_then(|x| x.as_str()) {
                let code = crate::keys::parse(text)
                    .ok_or_else(|| io::Error::other("Use A-Z, 0-9 or F1-F11"))?;
                o.insert(key.into(), code.into());
            }
        }
    }
    let mut c: Settings = serde_json::from_value(v)?;
    if !c.valid() {
        return Err(io::Error::other(
            "Invalid profile. Check ranges and version.",
        ));
    }
    c.burst_ms = 0.;
    c.gain = 0.;
    c.radius = Settings::default().radius;
    Ok(c)
}
pub fn read() -> io::Result<Settings> {
    let p = file()?;
    let data = match fs::read(&p) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::read(p.with_file_name("desktop.json"))?
        }
        other => other?,
    };
    decode(&data)
}
pub fn encode(c: Settings) -> String {
    let mut v = serde_json::to_value(c).unwrap();
    v["toggle"] = crate::keys::name(c.toggle).into();
    v["hotkey"] = crate::keys::name(c.hotkey).into();
    for k in ["gain", "radius", "burst_ms"] {
        v.as_object_mut().unwrap().remove(k);
    }
    serde_json::to_string_pretty(&v).unwrap()
}
pub fn save(c: Settings, path: &Path) -> io::Result<()> {
    if !c.valid() {
        return Err(io::Error::other("Invalid settings"));
    }
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let r = (|| {
        use std::io::Write;
        f.write_all(encode(c).as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&temp, path)
    })();
    if r.is_err() {
        let _ = fs::remove_file(temp);
    }
    r
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy() {
        let c=decode(br#"{"version":1,"horizontal":-2,"vertical":-72,"gain":5,"radius":30,"burst_ms":900,"ramp_ms":20}"#).unwrap();
        assert_eq!((c.vertical, c.gain, c.burst_ms), (-72., 0., 0.));
        assert_eq!(decode(encode(c).as_bytes()).unwrap(), c);
    }
    #[test]
    fn bad_input() {
        for v in ["{\"version\":2}", "{}", "null", "{\"armed\":true}"] {
            assert!(decode(v.as_bytes()).is_err());
        }
    }
    #[test]
    fn replace() {
        let p = std::env::temp_dir().join(format!("oblivion-{}.json", std::process::id()));
        let mut c = Settings::default();
        save(c, &p).unwrap();
        c.vertical = -88.;
        save(c, &p).unwrap();
        assert_eq!(decode(&fs::read(&p).unwrap()).unwrap().vertical, -88.);
        fs::remove_file(p).unwrap();
    }
}
#[test]
fn migration_and_tips() {
    let old=br#"{"version":1,"horizontal":0,"vertical":90,"ramp_ms":80,"hotkey":8,"device":{"toggle":7,"dpi":1600}}"#;
    let mut c = decode(old).unwrap();
    assert_eq!(c.toggle, 118);
    assert!(c.tips);
    c.tips = false;
    let text = encode(c);
    assert!(!text.contains("device"));
    assert_eq!(decode(text.as_bytes()).unwrap(), c);
    assert!(decode(text.replace("F7", "F12").as_bytes()).is_err());
}

#[test]
fn edge_light_setting_is_optional_and_persistent() {
    let mut c = decode(br#"{"version":1,"horizontal":0,"vertical":38,"ramp_ms":90}"#).unwrap();
    assert!(c.edge_light);
    c.edge_light = false;
    assert!(!decode(encode(c).as_bytes()).unwrap().edge_light);
}
