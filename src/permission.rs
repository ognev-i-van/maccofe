//! The sudoers rule that lets the app switch the sleep flag, granted from the app.

use std::io::Write;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use crate::system::{failure, run};

const RULE: &str = "/private/etc/sudoers.d/maccofe";

/// Replaces a rule that exists but does not work. Runs as root. It is built into the app and
/// reads no files that the user could replace.
/// An empty file is a rule that was not written to the end. There is one rule per Mac: another user's running copy needs its rule to restore sleep.
/// sudo skips names with a dot, so the unchecked draft is never in force.
const GRANT: &str = r#"set -e
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
umask 077
rule=/etc/sudoers.d/maccofe
draft=/etc/sudoers.d/.maccofe.new
if [ -s "$rule" ] && ! awk -v user="$user" '$1 == user { found = 1 } END { exit !found }' "$rule"; then
    echo "разрешение принадлежит другому пользователю этого Mac" >&2
    exit 1
fi
trap 'rm -f "$draft"' EXIT
rm -f "$draft"
echo "$line" >"$draft"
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

fn rule_for(user: &str) -> Result<String, String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    if user.is_empty() || !user.chars().all(plain) {
        return Err(format!("неподходящее имя пользователя: {user}"));
    }
    let pmset = "/usr/bin/pmset -a disablesleep";
    Ok(format!("{user} ALL=(root) NOPASSWD: {pmset} 0, {pmset} 1"))
}

fn piped(command: &mut Command, input: &str) -> Result<Child, String> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{}: {e}", command.get_program().display()))?;
    // The input is far smaller than the pipe buffer, so this does not wait. Dropping the pipe
    // ends the input.
    child.stdin.take().unwrap().write_all(input.as_bytes()).map_err(|e| e.to_string())?;
    Ok(child)
}

/// macOS offers Touch ID only to programs signed by Apple, and only in some of its windows.
/// `authopen` gets it, with the password as a fallback. It can only create the file: an
/// existing rule makes it fail.
fn create(line: &str) -> Result<Child, String> {
    let line = format!("{line}\n");
    let check = piped(Command::new("/usr/sbin/visudo").args(["-cf", "-"]), &line)?;
    if !check.wait_with_output().is_ok_and(|o| o.status.success()) {
        return Err("правило не прошло проверку visudo".to_owned());
    }
    // Without the umask a stricter one of the user would change the mode.
    let create = r#"umask 022; exec /usr/libexec/authopen -c -x -m 0440 -w "$0""#;
    piped(Command::new("/bin/sh").env_clear().args(["-c", create, RULE]), &line)
}

fn replace(user: &str, line: &str) -> Result<Child, String> {
    let script = format!("user='{user}'\nline='{line}'\n{GRANT}");
    let prompt = "MacCofe просит разрешение включать и выключать сон этого Mac.";
    // The root shell must not inherit anything the user's other programs could set.
    let mut osascript = Command::new("/usr/bin/osascript");
    osascript
        .env_clear()
        .args(["-e", "on run argv"])
        .args(["-e", "do shell script (item 1 of argv) with prompt (item 2 of argv) with administrator privileges"])
        .args(["-e", "end run", &script, prompt]);
    piped(&mut osascript, "")
}

/// The system window that asks for a fingerprint or a password. The app sees neither.
pub struct Request {
    child: Child,
}

impl Request {
    pub fn start() -> Result<Self, String> {
        let id = Command::new("/usr/bin/id").arg("-un").output().map_err(|e| format!("id: {e}"))?;
        let user = String::from_utf8_lossy(&id.stdout).trim().to_owned();
        let line = rule_for(&user)?;
        let child = if Path::new(RULE).exists() { replace(&user, &line) } else { create(&line) };
        child.map(|child| Self { child })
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

/// Strips the osascript wrapping: `0:99: execution error: text (1)`. `authopen` has none.
fn explain(error: &str) -> String {
    if error.contains("(-128)") || error.contains("canceled by the user") {
        return "запрос отменён".to_owned();
    }
    let text = error.split_once("execution error: ").map_or(error, |(_, text)| text);
    text.rsplit_once(" (").map_or(text, |(text, _)| text).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_and_command_install_the_same_rule() {
        let command = include_str!("../maccofe").replace("$(id -un)", "me").replace("$pmset", "/usr/bin/pmset");
        assert!(command.contains(&format!("echo \"{}\"", rule_for("me").unwrap())));
    }

    #[test]
    fn user_name_cannot_inject_commands() {
        assert!(rule_for("john.doe-1_a").is_ok());
        for name in ["", "a b", "a'; id; '", "$(id)", "a\nb", "a,ALL"] {
            assert!(rule_for(name).is_err(), "{name:?}");
        }
    }

    #[test]
    fn errors_are_readable() {
        assert_eq!(explain("0:99: execution error: User canceled. (-128)"), "запрос отменён");
        let authopen = "AuthorizationCreate failed: The authorization was canceled by the user.";
        assert_eq!(explain(authopen), "запрос отменён");
        assert_eq!(explain("0:99: execution error: флаг сна не снят (1)"), "флаг сна не снят");
        assert_eq!(explain("exit status: 1"), "exit status: 1");
    }
}
