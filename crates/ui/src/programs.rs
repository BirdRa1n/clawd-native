//! Words of the *AI Coding Tools* tab for what the app lists there: tools found and not
//! connected, and the programs the owner registered.

/// Words of this version: (key, English, Portuguese).
pub(crate) const OWN: &[(&str, &str, &str)] = &[
    (
        "ownFoundTools",
        "Found on this Mac",
        "Encontradas neste Mac",
    ),
    (
        "ownFoundToolsDesc",
        "These tools are here and not connected to the pet.",
        "Estas ferramentas estão aqui e não estão ligadas ao pet.",
    ),
    ("ownFoundLater", "Not now", "Agora não"),
    (
        "ownFoundLaterDesc",
        "Hides this notice for these tools. Each one stays in the list below.",
        "Oculta este aviso para estas ferramentas. Cada uma continua na lista abaixo.",
    ),
    (
        "ownProgramDesc",
        "It must send its state to the pet's local address with this id.",
        "Ela precisa enviar seu estado ao endereço local do pet com este id.",
    ),
    (
        "ownProgramsFull",
        "No more programs fit in the list.",
        "Não cabem mais programas na lista.",
    ),
    ("ownAdd", "Add…", "Adicionar…"),
];

/// Original words the app names, which the recorder looks for here.
pub const PROGRAM_WORDS: &[&str] = &[
    "customToolDiscoveryTitle",
    "customToolManualAdd",
    "customToolNotRecognized",
    "customToolRemove",
    "agentInstallAllDetected",
];
