//! The tab of the computers followed through SSH. Its rows depend on them, so the app makes the
//! page.

use crate::Tab;

/// Words of this version: (key, English, Portuguese).
pub(crate) const OWN: &[(&str, &str, &str)] = &[
    ("ownHosts", "SSH computers", "Computadores por SSH"),
    (
        "ownHostsDesc",
        "Follow Claude Code and other tools running on another computer. Uses this Mac's ssh and its keys; no password is ever asked or kept.",
        "Acompanhe o Claude Code e outras ferramentas que rodam em outro computador. Usa o ssh deste Mac e as chaves dele; nenhuma senha é pedida ou guardada.",
    ),
    ("ownHostAdd", "Add a computer", "Adicionar um computador"),
    (
        "ownHostAddDesc",
        "As you type it after ssh: name, user@name or user@name:port. Names from ~/.ssh/config work too. It needs Linux or macOS, with Node.js 18 or later.",
        "Como você digita depois de ssh: nome, usuario@nome ou usuario@nome:porta. Nomes do ~/.ssh/config também servem. Precisa ter Linux ou macOS, com Node.js 18 ou mais novo.",
    ),
    ("ownHostExample", "user@server", "usuario@servidor"),
    (
        "ownHostWrong",
        "This address cannot be used",
        "Este endereço não pode ser usado",
    ),
    (
        "ownHostWrongDesc",
        "Write name, user@name or user@name:port, with letters, digits, dots, hyphens and underscores.",
        "Escreva nome, usuario@nome ou usuario@nome:porta, com letras, números, pontos, hifens e sublinhados.",
    ),
    ("ownHostState", "State", "Estado"),
    (
        "ownHostFollow",
        "Follow this computer",
        "Acompanhar este computador",
    ),
    (
        "ownHostFollowDesc",
        "Keeps the connection open, now and when the app starts. Install the hooks first.",
        "Mantém a conexão aberta, agora e quando o app iniciar. Instale os hooks primeiro.",
    ),
    (
        "ownHostInstall",
        "Hooks on that computer",
        "Hooks naquele computador",
    ),
    (
        "ownHostInstallDesc",
        "Adds the pet's hooks to Claude Code, Codex, Gemini CLI, Cursor, Copilot and Qwen Code there, those that it finds.",
        "Adiciona os hooks do pet ao Claude Code, Codex, Gemini CLI, Cursor, Copilot e Qwen Code de lá, os que encontrar.",
    ),
    (
        "ownHostInstallGo",
        "Install or repair",
        "Instalar ou reparar",
    ),
    ("ownHostUninstall", "Take the hooks out", "Retirar os hooks"),
    (
        "ownHostUninstallDesc",
        "Gives that computer's files back. Do this before you remove it here.",
        "Devolve os arquivos daquele computador. Faça isto antes de removê-lo daqui.",
    ),
    (
        "ownHostRemove",
        "Remove this computer",
        "Remover este computador",
    ),
    (
        "ownHostRemoveDesc",
        "The pet forgets it. Hooks still installed there stay, and do nothing.",
        "O pet o esquece. Hooks ainda instalados lá continuam, sem fazer nada.",
    ),
    ("ownHostWorking", "Working on it…", "Trabalhando nisso…"),
    ("ownHostConnected", "Connected", "Conectado"),
    (
        "ownHostNoHooks",
        "Hooks not installed yet",
        "Hooks ainda não instalados",
    ),
    (
        "ownHostRetry",
        "trying again soon",
        "nova tentativa em breve",
    ),
    ("ownHostInstalled", "Hooks installed", "Hooks instalados"),
    ("ownHostRemoved", "Hooks taken out", "Hooks retirados"),
    (
        "ownHostNothing",
        "No tool that the pet knows was found on that computer.",
        "Nenhuma ferramenta que o pet conhece foi encontrada naquele computador.",
    ),
    ("ownHostSkipped", "Left alone", "Deixado como estava"),
    (
        "ownHostRefused",
        "The computer refused this Mac's key. Set up key access, then try again.",
        "O computador recusou a chave deste Mac. Configure o acesso por chave e tente de novo.",
    ),
    (
        "ownHostKey",
        "This Mac does not know that computer yet, or its identity changed. Connect to it once with ssh in the Terminal and check it.",
        "Este Mac ainda não conhece aquele computador, ou a identidade dele mudou. Conecte uma vez com ssh no Terminal e confira.",
    ),
    (
        "ownHostPort",
        "The tunnel's port is taken there, by another Mac or an old connection.",
        "A porta do túnel está ocupada lá, por outro Mac ou por uma conexão antiga.",
    ),
    (
        "ownHostConfig",
        "ssh did not accept its configuration. Check ~/.ssh/config.",
        "O ssh não aceitou a configuração. Confira o ~/.ssh/config.",
    ),
    (
        "ownHostKeyFile",
        "The key file could not be read.",
        "O arquivo da chave não pôde ser lido.",
    ),
    (
        "ownHostUnknown",
        "No computer with this name was found.",
        "Nenhum computador com este nome foi encontrado.",
    ),
    (
        "ownHostNetwork",
        "The computer did not answer.",
        "O computador não respondeu.",
    ),
    (
        "ownHostOther",
        "The connection ended.",
        "A conexão terminou.",
    ),
    (
        "ownHostNoNode",
        "Node.js 18 or later was not found on that computer.",
        "O Node.js 18 ou mais novo não foi encontrado naquele computador.",
    ),
    (
        "ownHostChanged",
        "This file changed while the pet worked, so nothing was written. Try again:",
        "Este arquivo mudou enquanto o pet trabalhava, então nada foi gravado. Tente de novo:",
    ),
];

pub(crate) fn tab() -> Tab {
    Tab {
        id: "remoteSsh",
        title: "ownHosts",
        subtitle: Some("ownHostsDesc"),
        sections: Vec::new(),
    }
}
