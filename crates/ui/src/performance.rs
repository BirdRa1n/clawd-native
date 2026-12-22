//! The tab about the computer and how much moves on it. The app makes its page, as it says what
//! was found on this computer.

use crate::Tab;

/// Words of this version: (key, English, Portuguese).
pub(crate) const OWN: &[(&str, &str, &str)] = &[
    ("ownPerformance", "Performance", "Desempenho"),
    (
        "ownPerformanceDesc",
        "What moves, how often, and the computer that has to put up with it.",
        "O que se mexe, com que frequência, e o computador que aguenta tudo isso.",
    ),
    ("ownComputer", "This computer", "Este computador"),
    ("ownCores", "cores", "núcleos"),
    ("ownCoresFast", "fast", "rápidos"),
    ("ownCoresFrugal", "efficient", "econômicos"),
    ("ownMemory", "of memory", "de memória"),
    ("ownDisplay", "Display", "Tela"),
    ("ownProfile", "Profile", "Perfil"),
    ("ownProfiles", "How it runs", "Como o app roda"),
    ("ownProfilePotato", "Potato", "Batata"),
    (
        "ownProfilePotatoDesc",
        "Runs on a potato with two wires in it. The pet becomes a statue, but still tells you everything.",
        "Roda até numa batata com dois fios. O pet vira estátua, mas continua avisando de tudo.",
    ),
    ("ownProfileLow", "Low", "Baixo"),
    (
        "ownProfileLowDesc",
        "For the brave laptop that takes off when you open a spreadsheet.",
        "Para o notebook guerreiro que levanta voo quando você abre uma planilha.",
    ),
    ("ownProfileBalanced", "Balanced", "Equilibrado"),
    (
        "ownProfileBalancedDesc",
        "Neither potato nor rocket. This is how the app comes.",
        "Nem batata, nem foguete. É como o app vem de fábrica.",
    ),
    ("ownProfileHigh", "High", "Alto"),
    (
        "ownProfileHighDesc",
        "The fan is already stretching.",
        "A ventoinha já começou a se alongar.",
    ),
    ("ownProfileRocket", "NASA", "NASA"),
    (
        "ownProfileRocketDesc",
        "Houston, we have frames to spare. Uses more battery.",
        "Houston, temos quadros de sobra. Gasta mais bateria.",
    ),
    ("ownProfileCustom", "Custom", "Personalizado"),
    (
        "ownProfileCustomDesc",
        "House recipe: you picked the ingredients.",
        "Receita da casa: você escolheu os ingredientes.",
    ),
    (
        "ownReduceMotion",
        "Reduce Motion is on in the system, so nothing moves, whatever is picked here.",
        "O sistema está com \u{201c}Reduzir movimento\u{201d} ligado, então nada se mexe, seja qual for a escolha aqui.",
    ),
    ("ownFrames", "Frames per second", "Quadros por segundo"),
    (
        "ownPetFrames",
        "Pet on the desktop",
        "Pet na área de trabalho",
    ),
    (
        "ownPetFramesDesc",
        "It is there all day, so this is what weighs most.",
        "Ele fica ali o dia todo, então é o que mais pesa.",
    ),
    (
        "ownScreenFrames",
        "Screens and bubbles",
        "Telas e janelinhas",
    ),
    (
        "ownScreenFramesDesc",
        "The guide, the Settings, the bubbles and the pet on them.",
        "O tutorial, as configurações, as janelinhas e o pet que aparece nelas.",
    ),
    ("ownFramesStill", "Still", "Parado"),
    ("ownFramesMost", "Most", "Máximo"),
    ("ownAnimations", "Animations", "Animações"),
    ("ownMoveEntrances", "Screens coming in", "Entrada das telas"),
    (
        "ownMoveEntrancesDesc",
        "The guide's opening, pages, bubbles and the tab picked.",
        "A abertura do tutorial, as páginas, as janelinhas e a aba escolhida.",
    ),
    ("ownMoveLandscape", "Landscape", "Paisagem"),
    (
        "ownMoveLandscapeDesc",
        "Clouds, stars and the glow of the sun and the moon.",
        "Nuvens, estrelas e o brilho do sol e da lua.",
    ),
    ("ownMoveScreenPet", "Pet on the screens", "Pet nas telas"),
    (
        "ownMoveScreenPetDesc",
        "In the guide, the Settings and on the bubbles. Off, it is a picture.",
        "No tutorial, nas configurações e sobre as janelinhas. Desligado, vira uma figura parada.",
    ),
    ("ownMoveFades", "Change of pose", "Troca de pose"),
    (
        "ownMoveFadesDesc",
        "One pose of the pet turns softly into the next.",
        "Uma pose do pet se transforma suavemente na outra.",
    ),
    (
        "ownMoveReactions",
        "Confetti and wobble",
        "Confete e tremida",
    ),
    (
        "ownMoveReactionsDesc",
        "When the agent's tests pass or fail.",
        "Quando os testes do agente passam ou falham.",
    ),
    ("ownMoveLanding", "Squash of a landing", "Amassar ao cair"),
    (
        "ownMoveLandingDesc",
        "When the pet reaches the ground, with gravity on.",
        "Quando o pet chega ao chão, com a gravidade ligada.",
    ),
    ("ownMoveRings", "Quota rings", "Anéis de cota"),
    (
        "ownMoveRingsDesc",
        "They breathe when a limit is close.",
        "Eles pulsam quando um limite está perto.",
    ),
    ("ownTantrums", "Tantrums", "Birra"),
    (
        "ownTantrumsDesc",
        "Clawd Alive only: teased too much, with clicks or thrown against the sides of the \
         screen, it swears and runs off with the mouse for 4 seconds.",
        "Só no Clawd Alive: irritado demais, com cliques ou jogado contra as laterais da tela, \
         ele xinga e foge com o mouse por 4 segundos.",
    ),
    ("ownRests", "Rest when idle", "Descansar quando ocioso"),
    (
        "ownRestsDesc",
        "After a few seconds with nothing to do, the pet stands still until there is work.",
        "Depois de alguns segundos sem nada para fazer, o pet fica parado até ter trabalho.",
    ),
];

pub(crate) fn tab() -> Tab {
    Tab {
        id: "performance",
        title: "ownPerformance",
        subtitle: Some("ownPerformanceDesc"),
        sections: Vec::new(),
    }
}
