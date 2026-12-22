//! The tab of the extra pets. Its rows are the pets, so the app makes the page.

use crate::Tab;

/// Words of this version: (key, English, Portuguese).
pub(crate) const OWN: &[(&str, &str, &str)] = &[
    ("ownPetsOn", "Use extra pets", "Usar mascotes extras"),
    (
        "ownPetsOnDesc",
        "Each one shows the tools you give it; the main pet shows the rest. Each open pet uses some memory.",
        "Cada um mostra as ferramentas que você der a ele; o principal mostra as demais. Cada mascote aberto usa um pouco de memória.",
    ),
    (
        "ownPetsTools",
        "Which pet shows each tool",
        "Qual mascote mostra cada ferramenta",
    ),
    ("ownPetsTheme", "Theme", "Tema"),
    ("ownPetsSize", "Size", "Tamanho"),
    ("ownPetsNew", "Pet", "Mascote"),
    (
        "ownPetsDeleteAsk",
        "Its tools go back to the main pet.",
        "As ferramentas dele voltam para o mascote principal.",
    ),
    (
        "ownPetsBroken",
        "The file of the extra pets could not be read, so it is left as it is.",
        "O arquivo dos mascotes extras não pôde ser lido, então fica como está.",
    ),
];

/// Original words the app names, which the recorder looks for here.
pub const PET_WORDS: &[&str] = &[
    "companionsTitle",
    "companionsDesc",
    "companionPrimary",
    "companionCreate",
    "companionName",
    "companionDelete",
    "companionVisible",
    "companionManageInSettings",
    "companionHide",
];

pub(crate) fn tab() -> Tab {
    Tab {
        id: "companions",
        title: "companionsTitle",
        subtitle: Some("companionsDesc"),
        sections: Vec::new(),
    }
}
