//! The sudoers rule that lets the app switch the sleep flag, granted from the app.

use std::process::{Child, Command, Stdio};

use crate::system::{failure, run};

/// Runs as root. It is built into the app and reads no files that the user could replace.
/// There is one rule per Mac: another user's running copy needs its rule to restore sleep.
/// sudo skips names with a dot, so the unchecked draft is never in force.
const GRANT: &str = r#"set -e
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
umask 077
rule=/etc/sudoers.d/maccofe
draft=/etc/sudoers.d/.maccofe.new
pmset=/usr/bin/pmset
if [ -e "$rule" ] && ! awk -v user="$user" '$1 == user { found = 1 } END { exit !found }' "$rule"; then
    echo "разрешение принадлежит другому пользователю этого Mac" >&2
    exit 1
fi
trap 'rm -f "$draft"' EXIT
rm -f "$draft"
echo "$user ALL=(root) NOPASSWD: $pmset -a disablesleep 0, $pmset -a disablesleep 1" >"$draft"
/usr/sbin/visudo -cf "$draft" >/dev/null
/usr/sbin/chown root:wheel "$draft"
/bin/chmod 0440 "$draft"
/bin/mv -f "$draft" "$rule"
"#;

/// Whether the app may switch the flag without a password. Tried for real, because `sudo -l`
/// also lists commands that need one. Call only when the flag is off or has to be cleared.
pub fn granted() -> bool {
    // `-k`: a recently entered password is not a permission.
    let command = ["-k", "-n", "/usr/bin/pmset", "-a", "disablesleep", "0"];
    run("/usr/bin/sudo", &command).is_ok()
}

fn script(user: &str) -> Result<String, String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    if user.is_empty() || !user.chars().all(plain) {
        return Err(format!("неподходящее имя пользователя: {user}"));
    }
    Ok(format!("user='{user}'\n{GRANT}"))
}

/// The system password window. The app never sees the password.
pub struct Request {
    child: Child,
}

impl Request {
    pub fn start() -> Result<Self, String> {
        let id = Command::new("/usr/bin/id").arg("-un").output().map_err(|e| format!("id: {e}"))?;
        let script = script(String::from_utf8_lossy(&id.stdout).trim())?;
        let prompt = "MacCofe просит разрешение включать и выключать сон этого Mac.";
        Command::new("/usr/bin/osascript")
            // The root shell must not inherit anything the user's other programs could set.
            .env_clear()
            .args(["-e", "on run argv"])
            .args(["-e", "do shell script (item 1 of argv) with prompt (item 2 of argv) with administrator privileges"])
            .args(["-e", "end run", &script, prompt])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map(|child| Self { child })
            .map_err(|e| format!("osascript: {e}"))
    }

    /// `None` while the window is open.
    pub fn result(&mut self) -> Option<Result<(), String>> {
        match self.child.try_wait() {
            Ok(None) => None,
            Ok(Some(status)) if status.success() => Some(Ok(())),
            Ok(Some(status)) => Some(Err(explain(&failure(&mut self.child, status)))),
            Err(e) => Some(Err(e.to_string())),
        }
    }
}

impl Drop for Request {
    /// Closes the window if the app quits first.
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

/// Strips the osascript wrapping: `0:99: execution error: text (1)`.
fn explain(error: &str) -> String {
    if error.contains("(-128)") {
        return "ввод пароля отменён".to_owned();
    }
    let text = error.split_once("execution error: ").map_or(error, |(_, text)| text);
    text.rsplit_once(" (").map_or(text, |(text, _)| text).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_and_command_install_the_same_rule() {
        let rule = |script: &str| {
            let line = script.lines().find(|l| l.contains("NOPASSWD")).unwrap();
            line.split_once("ALL=").unwrap().1.split_once('"').unwrap().0.to_owned()
        };
        assert_eq!(rule(GRANT), rule(include_str!("../maccofe")));
    }

    #[test]
    fn user_name_cannot_inject_commands() {
        assert!(script("john.doe-1_a").is_ok());
        for name in ["", "a b", "a'; id; '", "$(id)", "a\nb", "a,ALL"] {
            assert!(script(name).is_err(), "{name:?}");
        }
    }

    #[test]
    fn errors_are_readable() {
        assert_eq!(explain("0:99: execution error: User canceled. (-128)"), "ввод пароля отменён");
        assert_eq!(explain("0:99: execution error: флаг сна не снят (1)"), "флаг сна не снят");
        assert_eq!(explain("exit status: 1"), "exit status: 1");
    }
}
