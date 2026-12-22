//! The Doctor tab. Its rows are what the checks found, so the app makes the page.

use crate::Tab;

/// Words of this version: (key, English, Portuguese).
pub(crate) const OWN: &[(&str, &str, &str)] = &[
    ("ownDoctor", "Doctor", "Doctor"),
    (
        "ownDoctorDesc",
        "Checks why the pet may not react. The details are in English, to copy into a report.",
        "Verifica por que o pet pode não reagir. Os detalhes ficam em inglês, para copiar num relato.",
    ),
    ("ownDoctorAgain", "Check again", "Verificar de novo"),
    ("ownDoctorResult", "Result", "Resultado"),
    ("ownDoctorChecking", "Checking…", "Verificando…"),
    ("ownDoctorWell", "All is well", "Tudo certo"),
    ("ownDoctorIssues", "Needs attention", "Precisa de atenção"),
    ("ownDoctorReport", "Full report", "Relatório completo"),
    ("ownDoctorShow", "Show", "Mostrar"),
    ("ownDoctorRepair", "Repair", "Reparar"),
    ("ownDoctorTurnOn", "Turn on", "Ligar"),
    (
        "ownDoctorPrefs",
        "Settings file",
        "Arquivo de configurações",
    ),
    ("ownDoctorServer", "Local address", "Endereço local"),
    ("ownDoctorAgents", "AI tools", "Ferramentas de IA"),
    (
        "ownDoctorBubbles",
        "Permission bubbles",
        "Balões de permissão",
    ),
    ("ownDoctorTheme", "Theme", "Tema"),
    ("ownDoctorFeishu", "Feishu / Lark", "Feishu / Lark"),
    ("ownDoctorListen", "Connection test", "Teste de conexão"),
    (
        "ownDoctorListenDesc",
        "Listens for 10 seconds. Ask one of your tools for something meanwhile.",
        "Escuta por 10 segundos. Enquanto isso, peça algo a uma das suas ferramentas.",
    ),
    ("ownDoctorListenStart", "Test", "Testar"),
    ("ownDoctorListening", "Listening…", "Escutando…"),
];

pub(crate) fn tab() -> Tab {
    Tab {
        id: "doctor",
        title: "ownDoctor",
        subtitle: Some("ownDoctorDesc"),
        sections: Vec::new(),
    }
}
