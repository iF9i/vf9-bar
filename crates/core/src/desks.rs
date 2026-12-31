//! Explorer shares the desktop list, but Windows 10 keeps the selection in the logon session.
pub const PLACE: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Desk {
    /// As Windows writes it: `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`.
    pub id: String,
    /// The one it was given, or nothing.
    pub name: String,
}
/// All of them in order; there is always one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Desks {
    pub all: Vec<Desk>,
    pub shown: usize,
}
impl Default for Desks {
    fn default() -> Self {
        Self { all: vec![Desk::default()], shown: 0 }
    }
}

fn guid(b: &[u8; 16]) -> String {
    let (a, b, c, d) = (u32::from_le_bytes([b[0], b[1], b[2], b[3]]), u16::from_le_bytes([b[4], b[5]]), u16::from_le_bytes([b[6], b[7]]), &b[8..]);
    let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02X}")).collect::<String>();
    format!("{{{a:08X}-{b:04X}-{c:04X}-{}-{}}}", hex(&d[..2]), hex(&d[2..]))
}
/// `ids` holds one after the other, `shown` one of them.
pub fn sort_out(ids: &[u8], shown: &[u8], name: impl Fn(&str) -> String) -> Desks {
    let ids = ids.as_chunks::<16>().0;
    let all: Vec<Desk> = ids.iter().map(guid).map(|id| Desk { name: name(&id), id }).collect();
    if all.is_empty() {
        return Desks::default();
    }
    Desks { all, shown: ids.iter().position(|i| i == shown).unwrap_or(0) }
}

pub fn session_key(session: u32) -> String {
    format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo\{session}\VirtualDesktops")
}

/// A key left over from another version, or an incomplete write, need not identify a desktop in the list.
pub fn current<'a>(ids: &[u8], global: &'a [u8], session: &'a [u8], win11: bool) -> &'a [u8] {
    let choices = if win11 { [global, session] } else { [session, global] };
    choices.into_iter().find(|id| ids.as_chunks::<16>().0.iter().any(|d| d == *id)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: [u8; 16] = [0xE9, 0x7D, 0xC4, 0x1E, 0xD0, 0x7F, 0x08, 0x49, 0xBB, 0x01, 0x0D, 0x64, 0xAB, 0x0A, 0xFC, 0x7A];
    const TWO: [u8; 16] = [0x40, 0x21, 0x34, 0xC8, 0xF0, 0x4C, 0xD0, 0x47, 0xA2, 0xB2, 0x6C, 0xA1, 0x17, 0x0E, 0xB8, 0x86];

    #[test]
    fn explorer_session_selection() {
        assert_eq!(session_key(1), r"Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo\1\VirtualDesktops");
        assert!(session_key(12).ends_with(r"\12\VirtualDesktops"));
        let (one, two) = (ONE, TWO);
        let ids = [one, two].concat();
        assert_eq!(current(&ids, &one, &two, false), two);
        assert_eq!(current(&ids, &one, &two, true), one);
        assert_eq!(current(&ids, &two, &[3; 16], false), two);
        assert_eq!(current(&ids, &two, &[3; 8], false), two);
        assert!(current(&ids, &[], &[], false).is_empty());
    }
    #[test]
    fn desktops_as_windows_writes_them_down() {
        let (one, two) = (ONE, TWO);
        let name = |id: &str| if id.starts_with("{C8") { "Work".to_string() } else { String::new() };
        // Something half written at the end does no harm.
        let d = sort_out(&[&one[..], &two, &[0xAA, 0xBB]].concat(), &two, name);
        assert_eq!(d.all[0], Desk { id: "{1EC47DE9-7FD0-4908-BB01-0D64AB0AFC7A}".into(), name: String::new() });
        assert_eq!(d.all[1], Desk { id: "{C8342140-4CF0-47D0-A2B2-6CA1170EB886}".into(), name: "Work".into() });
        assert_eq!((d.all.len(), d.shown), (2, 1));
        assert_eq!(sort_out(&one, &[], name).shown, 0);
        assert_eq!(sort_out(&[], &two, name), Desks::default(), "nobody has made a second one yet");
    }
}
