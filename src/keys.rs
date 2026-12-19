use crate::State;
pub fn valid(k: u8) -> bool {
    matches!(k,0..=9|65..=90|112..=122)
}
pub fn vk(k: u8) -> u16 {
    if k < 10 {
        48 + k as u16
    } else {
        k as u16
    }
}
pub fn name(k: u8) -> String {
    match k {
        0..=9 => k.to_string(),
        65..=90 => (k as char).to_string(),
        _ => format!("F{}", k - 111),
    }
}
pub fn parse(v: &str) -> Option<u8> {
    let a = v.to_ascii_uppercase();
    let k = match a.as_bytes() {
        [b'0'..=b'9'] => a.as_bytes()[0] - 48,
        [b'A'..=b'Z'] => a.as_bytes()[0],
        _ => {
            let n = a.strip_prefix('F')?.parse::<u8>().ok()?;
            if !(1..=11).contains(&n) {
                return None;
            }
            111 + n
        }
    };
    Some(k)
}
pub fn bind(s: &mut State, k: u8) {
    if !valid(k) || s.armed || s.capture == 0 {
        return;
    }
    if s.capture >= 3 {
        let i = (s.capture - 3) as usize;
        if i > 1 || [s.settings.toggle, s.settings.hotkey, s.stab.cfg.keys[1 - i]].contains(&k) {
            s.stab.note = "Already assigned. Pick another key.".into();
            return;
        }
        s.stab.cfg.keys[i] = k;
        s.capture = 0;
        s.stab.note.clear();
        return;
    }
    if s.stab.cfg.keys.contains(&k) {
        s.status = "Assigned to stabilization.".into();
        return;
    }
    let (target, other) = if s.capture == 1 {
        (&mut s.settings.toggle, s.settings.hotkey)
    } else {
        (&mut s.settings.hotkey, s.settings.toggle)
    };
    if other == k {
        s.status = "Already assigned. Pick another key.".into();
        return;
    }
    *target = k;
    s.capture = 0;
    s.status = "Key changed. Save to keep.".into();
}
#[test]
fn key_roundtrip() {
    for k in (0..=255).filter(|n| valid(*n)) {
        assert_eq!(parse(&name(k)), Some(k));
    }
    assert_eq!(parse("F12"), None);
}
#[test]
fn conflict() {
    let mut s = State::new();
    s.capture = 1;
    bind(&mut s, 8);
    assert_eq!(s.capture, 1);
    bind(&mut s, 65);
    assert_eq!(s.settings.toggle, 65);
    assert_eq!(s.capture, 0);
}
