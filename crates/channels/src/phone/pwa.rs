//! The page itself, written for this app (the original's page is not copied), and its words.

use crate::Lang;
use serde_json::json;

const INDEX: &str = include_str!("pwa/index.html");
const APP: &str = include_str!("pwa/app.js");
const STYLE: &str = include_str!("pwa/style.css");
const MANIFEST: &str = include_str!("pwa/manifest.json");
const ICON: &str = include_str!("pwa/icon.svg");

fn strings(lang: Lang) -> serde_json::Value {
    match lang {
        Lang::English => json!({
            "pairLabel": "Pairing code shown in Clawd's Settings", "pairSubmit": "Pair",
            "sessions": "Sessions", "permissions": "Waiting for permission", "noSessions": "No sessions right now.",
            "readOnly": "This page only shows. Approve or deny on the computer.",
            "connected": "Connected", "reconnecting": "Reconnecting…", "pairing": "Pairing…", "notPaired": "Not paired",
            "pairRejected": "That code is wrong or has expired. Check Settings for the current one.",
            "deviceLimit": "Twenty devices are paired. Remove one in Clawd's Settings first.",
            "pairFailed": "Pairing did not finish. Try again.",
            "accessEnded": "This phone's access ended. Pair it again.",
            "storageError": "This browser cannot save the pairing (private mode or storage off).",
            "untitled": "Untitled", "waiting": "waiting {t}",
            "secondsAgo": "{n}s ago", "minutesAgo": "{n} min ago", "hoursAgo": "{n} h ago",
            "states": {"idle": "idle", "thinking": "thinking", "working": "working", "juggling": "juggling",
                "notification": "needs you", "attention": "done", "error": "error", "sweeping": "compacting",
                "carrying": "carrying", "sleeping": "sleeping"}
        }),
        Lang::Portuguese => json!({
            "pairLabel": "Código de pareamento mostrado nos Ajustes do Clawd", "pairSubmit": "Parear",
            "sessions": "Sessões", "permissions": "Aguardando permissão", "noSessions": "Nenhuma sessão agora.",
            "readOnly": "Esta página só mostra. Aprove ou negue no computador.",
            "connected": "Conectado", "reconnecting": "Reconectando…", "pairing": "Pareando…", "notPaired": "Não pareado",
            "pairRejected": "Código errado ou expirado. Veja o código atual nos Ajustes.",
            "deviceLimit": "Já há vinte aparelhos pareados. Remova um nos Ajustes do Clawd antes.",
            "pairFailed": "O pareamento não terminou. Tente de novo.",
            "accessEnded": "O acesso deste celular acabou. Pareie de novo.",
            "storageError": "Este navegador não consegue salvar o pareamento (modo privado ou armazenamento desligado).",
            "untitled": "Sem título", "waiting": "esperando há {t}",
            "secondsAgo": "{n} s", "minutesAgo": "{n} min", "hoursAgo": "{n} h",
            "states": {"idle": "parado", "thinking": "pensando", "working": "trabalhando", "juggling": "malabarismo",
                "notification": "precisa de você", "attention": "pronto", "error": "erro", "sweeping": "compactando",
                "carrying": "carregando", "sleeping": "dormindo"}
        }),
    }
}

fn index(lang: Lang) -> String {
    // `<` escaped so no word can end the script element.
    let words = strings(lang).to_string().replace('<', "\\u003c");
    INDEX
        .replace(
            "__LANG__",
            if lang == Lang::Portuguese {
                "pt-BR"
            } else {
                "en"
            },
        )
        .replace("__VERSION__", env!("CARGO_PKG_VERSION"))
        .replace("__STRINGS__", &words)
}

/// A file under `/mobile/`: its type and bytes. Anything else, `..` included, is not found.
pub fn file(path: &str, lang: Lang) -> Option<(&'static str, Vec<u8>)> {
    let found = match path {
        "/mobile" | "/mobile/" | "/mobile/index.html" => ("text/html; charset=utf-8", index(lang)),
        "/mobile/app.js" => ("application/javascript; charset=utf-8", APP.into()),
        "/mobile/style.css" => ("text/css; charset=utf-8", STYLE.into()),
        "/mobile/manifest.json" => ("application/manifest+json", MANIFEST.into()),
        "/mobile/icon.svg" => ("image/svg+xml", ICON.into()),
        _ => return None,
    };
    Some((found.0, found.1.into_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_has_no_placeholders_left() {
        for lang in [Lang::English, Lang::Portuguese] {
            let (_, body) = file("/mobile/", lang).unwrap();
            let html = String::from_utf8(body).unwrap();
            assert!(!html.contains("__"), "{html}");
        }
        assert!(file("/mobile/../Cargo.toml", Lang::English).is_none());
        assert!(file("/etc/passwd", Lang::English).is_none());
    }
}
