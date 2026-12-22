//! How a hook's command is written for agents on Windows, as the original's
//! `formatNodeHookCommand` (`hooks/json-utils.js`). The path of Node.js says which system the
//! command is for: with SSH it may not be this one.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// Whether this is a full path of Windows: `C:\x`, `C:/x` or `\\server\x`.
pub(crate) fn is_windows_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    let drive = bytes.len() > 2
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    drive || path.starts_with(r"\\")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// The agent gives it to PowerShell.
    PowerShell,
    /// Only the parts, each in double quotes.
    Plain,
    /// The agent starts it without a shell, and `cmd` takes it apart.
    Cmd,
    /// For an agent whose shell is not known: PowerShell gets it as one word.
    Encoded,
    /// Works in Bash, `cmd` and PowerShell: Node.js without quotes and with `/`.
    Portable,
}

impl Form {
    pub(crate) fn of(agent: &str) -> Self {
        match agent {
            "codebuddy" | "workbuddy" | "kimi-cli" | "codewhale" | "kiro-desktop" => Self::Plain,
            "kirocrew" => Self::Cmd,
            "qwen-code" | "reasonix" | "traecode" => Self::Encoded,
            "grok-build" | "qoder" | "qoderwork" | "qwenwork" => Self::Portable,
            _ => Self::PowerShell,
        }
    }

    /// `parts`: Node.js, the script and its arguments.
    pub(crate) fn write(self, parts: &[String]) -> String {
        let plain = || join(parts.iter().map(|part| in_double(part)));
        match self {
            Self::PowerShell => powershell(parts),
            Self::Plain => plain(),
            Self::Cmd => format!("cmd /d /s /c \"{}\"", plain()),
            Self::Encoded => encoded(&powershell(parts)),
            Self::Portable => {
                let rest = parts.iter().skip(1).enumerate().map(|(index, part)| {
                    in_double(&if index == 0 {
                        part.replace('\\', "/")
                    } else {
                        part.clone()
                    })
                });
                format!("{} {}", portable_node(&parts[0]), join(rest))
            }
        }
    }
}

fn join(parts: impl Iterator<Item = String>) -> String {
    parts.collect::<Vec<_>>().join(" ")
}

fn in_double(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\\\""))
}

/// PowerShell also takes the curly ones for single quotes.
pub(crate) fn in_single(text: &str) -> String {
    let mut out = String::from("'");
    for c in text.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}') {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    out
}

pub(crate) fn powershell(parts: &[String]) -> String {
    format!("& {}", join(parts.iter().map(|part| in_single(part))))
}

/// Node.js as a word every shell reads the same way. One with a space cannot be: then `PATH`
/// has to find it.
pub(crate) fn portable_node(node: &str) -> String {
    let odd = |c: char| c.is_whitespace() || "\"'`&|<>^%!();,$*?#~={}[]".contains(c);
    if is_windows_path(node) && !node.starts_with('\\') && !node.contains(odd) {
        node.replace('\\', "/")
    } else {
        "node".into()
    }
}

/// The full path of PowerShell and the script as one word of base64.
pub(crate) fn encoded(script: &str) -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    format!(
        r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand {}",
        STANDARD.encode(bytes)
    )
}

/// What [`encoded`] hides, to know our own commands again.
pub(crate) fn decoded(command: &str) -> Option<String> {
    let mut words = command.split_whitespace();
    words.find(|word| word.eq_ignore_ascii_case("-EncodedCommand"))?;
    let bytes = STANDARD.decode(words.next()?).ok()?;
    let (pairs, _) = bytes.as_chunks();
    let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    String::from_utf16(&units).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(node: &str) -> Vec<String> {
        [node, r"C:\Users\it's me\hook.js", "qoder", "Stop"]
            .map(String::from)
            .to_vec()
    }

    #[test]
    fn each_form() {
        let node = r"C:\Program Files\nodejs\node.exe";
        assert_eq!(
            Form::PowerShell.write(&parts(node)),
            r"& 'C:\Program Files\nodejs\node.exe' 'C:\Users\it''s me\hook.js' 'qoder' 'Stop'"
        );
        assert_eq!(
            Form::Cmd.write(&parts(node)),
            r#"cmd /d /s /c ""C:\Program Files\nodejs\node.exe" "C:\Users\it's me\hook.js" "qoder" "Stop"""#
        );
        assert_eq!(
            Form::Portable.write(&parts(node)),
            r#"node "C:/Users/it's me/hook.js" "qoder" "Stop""#
        );
        assert_eq!(
            Form::Portable.write(&parts(r"D:\node\node.exe")),
            r#"D:/node/node.exe "C:/Users/it's me/hook.js" "qoder" "Stop""#
        );
        let hidden = Form::Encoded.write(&parts(node));
        assert!(!hidden.contains("hook.js"));
        assert_eq!(
            decoded(&hidden).unwrap(),
            Form::PowerShell.write(&parts(node))
        );
        assert_eq!(decoded("say done"), None);
    }

    #[test]
    fn knows_paths_of_windows() {
        for path in [r"C:\x", "c:/x", r"\\server\x"] {
            assert!(is_windows_path(path), "{path}");
        }
        for path in ["", "/usr/bin/node", "C:x", "node"] {
            assert!(!is_windows_path(path), "{path}");
        }
    }
}
