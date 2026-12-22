//! The words of the guide shown on the first run, as `src/tutorial-renderer.js`.

/// Words of this version: (key, English, Portuguese).
pub(crate) const OWN: &[(&str, &str, &str)] = &[
    ("ownGuideWelcome", "Welcome", "Boas-vindas"),
    ("ownGuideTools", "AI tools", "Ferramentas de IA"),
    ("ownGuideShortcuts", "Shortcuts", "Atalhos"),
    ("ownGuideMore", "More", "Mais"),
    ("ownGuideDone", "Done", "Pronto"),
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
