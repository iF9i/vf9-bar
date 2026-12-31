//! Asking another program something: start it without a window, talk to it line by line, and be sure that it and everything it started
//! is gone afterwards.
use crate::tool::Talk;
use std::path::Path;
use std::time::Duration;
/// What to do about a line the program printed.
pub enum Next {
    Listen,
    Say(String),
    /// That was all.
    End,
}

/// Run a program with exactly these arguments, no shell in between, for no longer than `time`. `first` is said to it at once; without it there
/// is nothing for it to read. `true` if it said all it had to.
pub fn talk(exe: &Path, args: &[&str], dir: &Path, time: Duration, first: Option<&str>, mut hear: impl FnMut(&str) -> Next) -> std::io::Result<bool> {
    let mut tool = Talk::in_dir(exe, args, time, Some(dir), first.is_some()).ok_or_else(|| std::io::Error::other("could not start tool"))?;
    if first.is_some_and(|s| !tool.say(s)) {
        return Ok(false);
    }
    while let Some(line) = tool.hear() {
        match hear(&line) {
            Next::Listen => {}
            Next::Say(s) if tool.say(&s) => {}
            Next::Say(_) => return Ok(false),
            Next::End => return Ok(true),
        }
    }
    Ok(tool.finished())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn system(name: &str) -> std::path::PathBuf {
        Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32").join(name)
    }
    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("smooth-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    #[test]
    fn reads_an_answer() {
        let mut heard = vec![];
        let done = talk(&system("cmd.exe"), &["/d", "/c", "echo yes& echo no"], &std::env::temp_dir(), Duration::from_secs(20), None, |l| {
            heard.push(l.to_string());
            Next::Listen
        });
        assert!(done.unwrap());
        assert_eq!(heard, ["yes", "no"]);
        assert!(talk(Path::new(r"C:\there is\no such.exe"), &[], &std::env::temp_dir(), Duration::from_secs(1), None, |_| Next::Listen).is_err());
    }
    #[test]
    fn a_talk_goes_back_and_forth() {
        let dir = folder("talks");
        let script = dir.join("talks.cmd");
        std::fs::write(&script, "@set /p a=\r\n@echo %a% two\r\n@set /p b=\r\n@echo %b% four\r\n@ping -n 300 127.0.0.1 >nul\r\n").unwrap();
        let mut heard = vec![];
        let done = talk(&script, &[], &dir, Duration::from_secs(20), Some("one"), |l| {
            heard.push(l.to_string());
            if heard.len() == 1 {
                Next::Say("three".into())
            } else {
                Next::End
            }
        });
        assert!(done.unwrap());
        assert_eq!(heard, ["one two", "three four"]);
        let _ = std::fs::remove_dir_all(dir);
    }
    /// The program starts another one and waits for it. Both have to go, and what was said until then is kept.
    #[test]
    fn whoever_hangs_is_ended_with_everything_it_started() {
        let dir = folder("hangs");
        // Windows does not let go of the file of a program that still runs.
        let other = dir.join("other.exe");
        std::fs::copy(system("ping.exe"), &other).unwrap();
        let script = dir.join("hangs.cmd");
        std::fs::write(&script, "@echo started\r\n@\"%~dp0other.exe\" -n 300 127.0.0.1 >nul\r\n").unwrap();
        let since = Instant::now();
        let mut heard = String::new();
        let done = talk(&script, &[], &dir, Duration::from_secs(3), None, |l| {
            heard += l;
            Next::Listen
        });
        assert!(!done.unwrap() && heard == "started", "{heard}");
        assert!((3..10).contains(&since.elapsed().as_secs()), "{:?}", since.elapsed());
        // It needs a moment to clear away the one we do not wait for.
        let gone = (0..50).any(|_| {
            std::fs::remove_file(&other).is_ok() || {
                std::thread::sleep(Duration::from_millis(100));
                false
            }
        });
        assert!(gone, "the other one still runs");
        let _ = std::fs::remove_dir_all(dir);
    }
}
