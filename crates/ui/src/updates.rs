//! The words about new versions of the app.

/// Words of this version: (key, English, Portuguese).
pub(crate) const OWN: &[(&str, &str, &str)] = &[
    ("ownUpdate", "Updates", "Atualizações"),
    (
        "ownUpdateUnknown",
        "Not checked yet.",
        "Ainda não verificado.",
    ),
    (
        "ownUpdateChecking",
        "Checking for updates…",
        "Verificando atualizações…",
    ),
    (
        "ownUpdateNewest",
        "v{version} is the latest version.",
        "A v{version} é a versão mais recente.",
    ),
    (
        "ownUpdateFound",
        "Update available: v{version}",
        "Atualização disponível: v{version}",
    ),
    (
        "ownUpdateNotHere",
        "v{version} is out, but it has no package for this computer. See the releases page:",
        "A v{version} saiu, mas não tem pacote para este computador. Veja a página de versões:",
    ),
    (
        "ownUpdateDownloading",
        "Downloading… {percent}%",
        "Baixando… {percent}%",
    ),
    (
        "ownUpdateInstalling",
        "Installing. The app closes and opens again.",
        "Instalando. O app vai fechar e abrir de novo.",
    ),
    (
        "ownUpdateFailed",
        "It did not work: {problem}",
        "Não funcionou: {problem}",
    ),
    (
        "ownUpdateKept",
        "v{version} was not installed. The version you had was kept.",
        "A v{version} não foi instalada. A versão que você tinha foi mantida.",
    ),
    (
        "ownUpdateNotPackaged",
        "This build runs outside the installed app and does not update itself.",
        "Esta versão roda fora do app instalado e não se atualiza sozinha.",
    ),
    (
        "ownUpdateReadOnly",
        "The app cannot be changed where it is. On a Mac, move it to Applications and open it from \
         there.",
        "O app não pode ser alterado onde está. No Mac, mova-o para Aplicativos e abra-o de lá.",
    ),
    ("ownUpdateNotes", "What is new", "Novidades"),
    (
        "ownUpdateCheck",
        "Check for updates",
        "Verificar atualizações",
    ),
    ("ownUpdateNow", "Update now", "Atualizar agora"),
    ("ownUpdateLater", "Later", "Depois"),
    (
        "ownUpdateSkip",
        "Do not tell me about this version again",
        "Não avisar mais sobre esta versão",
    ),
    (
        "ownUpdateWhy",
        "You have v{version}. The download is {size} MB; the app then closes and opens again.",
        "Você tem a v{version}. O download tem {size} MB; depois o app fecha e abre de novo.",
    ),
    (
        "ownUpdateAuto",
        "Automatically check for updates",
        "Verificar atualizações automaticamente",
    ),
    (
        "ownUpdateAutoDesc",
        "Asks GitHub when the app opens and every 12 hours. Nothing is installed without your OK.",
        "Consulta o GitHub ao abrir o app e a cada 12 horas. Nada é instalado sem o seu OK.",
    ),
];
