//! The words of the guide shown on the first run, as `src/tutorial-renderer.js`.

/// Words of this version: (key, English, Portuguese).
pub(crate) const OWN: &[(&str, &str, &str)] = &[
    ("ownGuideWelcome", "Welcome", "Boas-vindas"),
    ("ownGuideTools", "Tools", "Ferramentas"),
    ("ownGuideShortcuts", "Shortcuts", "Atalhos"),
    ("ownGuideMore", "More", "Mais"),
    ("ownGuideDone", "Done", "Pronto"),
    (
        "ownGuidePet",
        "Your pet: Clawd Alive",
        "Seu pet: Clawd Alive",
    ),
    (
        "ownGuidePetFrom",
        "By {author}, {license}, over art of Clawd on Desk. An unofficial fan theme: the character \
         belongs to Anthropic, which does not endorse it.",
        "Por {author}, {license}, sobre a arte do Clawd on Desk. Tema de fã, não oficial: o \
         personagem é da Anthropic, que não o endossa.",
    ),
    ("ownConnect", "Connect", "Conectar"),
    ("ownDisconnect", "Disconnect", "Desconectar"),
    (
        "ownBring",
        "Import from Clawd on Desk…",
        "Importar do Clawd on Desk…",
    ),
    (
        "ownBringTitle",
        "Bring your settings from Clawd on Desk?",
        "Trazer suas configurações do Clawd on Desk?",
    ),
    (
        "ownBringWhy",
        "Language, sounds, size, walking, bubbles, HUD, shortcuts and session names replace the \
         ones here. Automatic approval, channels, connections and themes are not brought. The \
         file of Clawd on Desk is only read.",
        "Idioma, sons, tamanho, passeios, balões, HUD, atalhos e nomes de sessões substituem os \
         daqui. Aprovação automática, canais, conexões e temas não são trazidos. O arquivo do \
         Clawd on Desk é apenas lido.",
    ),
    (
        "ownDisconnectAll",
        "Disconnect from every tool…",
        "Desconectar de todas as ferramentas…",
    ),
    (
        "ownDisconnectAllWhy",
        "Takes this app's hooks and plugins out of Claude Code and the other tools, and out of \
         the login items. Do this before you delete the app. Your settings stay in \
         ~/.clawd-native.",
        "Retira os hooks e plugins deste app do Claude Code e das outras ferramentas, e dos \
         itens de início. Faça isto antes de apagar o app. Suas configurações ficam em \
         ~/.clawd-native.",
    ),
    (
        "ownDisconnectAllDone",
        "No tool talks to the pet any more. The app can be deleted.",
        "Nenhuma ferramenta fala mais com o pet. O app pode ser apagado.",
    ),
    ("ownKeepBoth", "Keep and collect", "Manter e coletar"),
    ("ownBringGo", "Import", "Importar"),
    (
        "ownBringDone",
        "Settings imported",
        "Configurações importadas",
    ),
    (
        "ownBringNone",
        "No settings of Clawd on Desk could be read on this Mac.",
        "Nenhuma configuração do Clawd on Desk pôde ser lida neste Mac.",
    ),
];

/// Original words the app names for the guide, which the recorder looks for here.
pub const GUIDE_WORDS: &[&str] = &[
    "tutorialWindowTitle",
    "tutorialWelcomeTitle",
    "tutorialWelcomeBody",
    "tutorialGetStarted",
    "tutorialBack",
    "tutorialContinue",
    "tutorialSkip",
    "tutorialFinish",
    "tutorialAgentsTitle",
    "tutorialAgentsSub",
    "tutorialAgentsEmpty",
    "tutorialAgentsOpenSettings",
    "tutorialAgentsInstallRowDesc",
    "tutorialAgentsActiveRowDesc",
    "tutorialShortcutsTitle",
    "tutorialShortcutsSub",
    "tutorialShortcutsEditableTitle",
    "tutorialShortcutsFixedTitle",
    "shortcutLabelPetReveal",
    "shortcutLabelOpenDashboard",
    "tutorialFeaturesTitle",
    "tutorialFeaturesSub",
    "tutorialFeatureDashboard",
    "tutorialFeatureDashboardDesc",
    "tutorialFeatureThemes",
    "tutorialFeatureThemesDesc",
    "tutorialFeatureMobile",
    "tutorialFeatureMobileDesc",
    "tutorialFeatureAuto",
    "tutorialFeatureAutoDesc",
    "tutorialDoneTitle",
    "tutorialDoneBody",
    "tutorialDoneOpenSettings",
];
