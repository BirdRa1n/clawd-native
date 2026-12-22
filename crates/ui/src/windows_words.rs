//! The words that are others on Windows, by the same keys. The first ones are the original's.

use crate::Lang;

const WORDS: [(&str, &str, &str); 12] = [
    (
        "notificationTestDescMac",
        "If nothing shows up, allow Clawd in Windows Settings → System → Notifications.",
        "Se nada aparecer, permita o Clawd em Configurações do Windows → Sistema → Notificações.",
    ),
    (
        "rowPetAlwaysOnTopDescMac",
        "The pet floats above normal windows. Turn this off to let other windows, including fullscreen video, cover it. Permission bubbles and the session HUD are not affected.",
        "O pet flutua acima das janelas normais. Desative para que outras janelas, incluindo vídeo em tela cheia, possam cobri-lo. Os balões de permissão e o HUD de sessões não são afetados.",
    ),
    (
        "ownSecretSaved",
        "Saved in the Credential Manager",
        "Salvo no Gerenciador de Credenciais",
    ),
    (
        "ownBringNone",
        "No settings of Clawd on Desk could be read on this computer.",
        "Nenhuma configuração do Clawd on Desk pôde ser lida neste computador.",
    ),
    (
        "ownHostsDesc",
        "Follow Claude Code and other tools running on another computer. Uses this computer's ssh and its keys; no password is ever asked or kept.",
        "Acompanhe o Claude Code e outras ferramentas que rodam em outro computador. Usa o ssh deste computador e as chaves dele; nenhuma senha é pedida ou guardada.",
    ),
    (
        "ownHostNoTerminal",
        "The terminal could not be opened.",
        "Não foi possível abrir o terminal.",
    ),
    (
        "ownHostRefused",
        "The computer refused this computer's key. Set up key access, then try again.",
        "O computador recusou a chave deste. Configure o acesso por chave e tente de novo.",
    ),
    (
        "ownHostKey",
        "This computer does not know that one yet, or its identity changed. Connect to it once with ssh in a terminal and check it.",
        "Este computador ainda não conhece aquele, ou a identidade dele mudou. Conecte uma vez com ssh em um terminal e confira.",
    ),
    (
        "ownHostPortThereDesc",
        "Another one when two computers follow the same one. Take the hooks out before you change it.",
        "Use outra quando dois computadores acompanham o mesmo. Retire os hooks antes de mudar.",
    ),
    (
        "ownHostPort",
        "The tunnel's port is taken there, by another computer or an old connection.",
        "A porta do túnel está ocupada lá, por outro computador ou por uma conexão antiga.",
    ),
    (
        "ownFoundTools",
        "Found on this computer",
        "Encontradas neste computador",
    ),
    (
        "ownUpdateReadOnly",
        "This account may not change the app's folder. Move the app to a folder of yours, or run Install.cmd again.",
        "Esta conta não pode alterar a pasta do app. Mova o app para uma pasta sua ou rode o Install.cmd de novo.",
    ),
];

pub fn text(lang: Lang, key: &str) -> Option<&'static str> {
    let (_, en, pt) = WORDS.iter().find(|(own, ..)| *own == key)?;
    Some(if lang == Lang::Portuguese { pt } else { en })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_stands_for_words_that_exist() {
        for (key, ..) in WORDS {
            assert!(crate::word(key).is_some(), "{key}");
        }
    }

    #[test]
    fn nothing_shown_on_windows_speaks_of_the_mac() {
        // About other computers, or of rows and pictures that only the Mac has.
        let fine = ["ownHostAddDesc"];
        let dock = |key: &str| key.starts_with("rowShowIn") || key.starts_with("macHide");
        let mac = [
            "Mac",
            "Keychain",
            "Chaves",
            "Dock",
            "menu bar",
            "barra de menus",
        ];
        let own = crate::own_words().map(|(key, ..)| *key);
        let recorded = crate::RECORDED["en"].keys().map(String::as_str);
        for key in own.chain(recorded) {
            if fine.contains(&key) || dock(key) {
                continue;
            }
            for lang in [Lang::English, Lang::Portuguese] {
                let shown = text(lang, key).or_else(|| crate::text(lang, key)).unwrap();
                assert!(
                    !mac.iter().any(|word| shown.contains(word)),
                    "{key}: {shown}"
                );
            }
        }
    }
}
