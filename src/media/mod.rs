//! Only these typed actions can reach the platform layer.
use serde::{Deserialize, Serialize};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod win;

#[derive(Clone, Copy, Default, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Permissions {
    pub volume: bool,
    pub playback: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Volume,
    Playback,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    SetVolume { percent: u8 },
    VolumeUp {},
    VolumeDown {},
    Mute {},
    Unmute {},
    Play {},
    Pause {},
    Next {},
    Previous {},
}

impl Permissions {
    pub fn allowed(self, cmd: Command) -> bool {
        if cmd.is_volume() {
            self.volume
        } else {
            self.playback
        }
    }
    pub fn actions(self) -> Vec<&'static str> {
        let mut names = Vec::new();
        if self.volume {
            names.extend(["set_volume", "volume_up", "volume_down", "mute", "unmute"]);
        }
        if self.playback {
            names.extend(["play", "pause", "next", "previous"]);
        }
        names
    }
}
impl Command {
    pub fn is_volume(self) -> bool {
        matches!(
            self,
            Self::SetVolume { .. }
                | Self::VolumeUp {}
                | Self::VolumeDown {}
                | Self::Mute {}
                | Self::Unmute {}
        )
    }
    pub fn valid(self) -> bool {
        !matches!(self, Self::SetVolume { percent: 101.. })
    }
    pub fn label(self) -> String {
        match self {
            Self::SetVolume { percent } => format!("Ajustar el volumen al {percent} %"),
            Self::VolumeUp {} => "Subir el volumen 5 puntos".into(),
            Self::VolumeDown {} => "Bajar el volumen 5 puntos".into(),
            Self::Mute {} => "Silenciar el audio".into(),
            Self::Unmute {} => "Activar el sonido".into(),
            Self::Play {} => "Reproducir".into(),
            Self::Pause {} => "Pausar la reproducción".into(),
            Self::Next {} => "Siguiente pista".into(),
            Self::Previous {} => "Pista anterior".into(),
        }
    }
    #[cfg(any(target_os = "linux", target_os = "windows", test))]
    pub fn level(self, current: u8) -> u8 {
        match self {
            Self::VolumeUp {} => current.saturating_add(5).min(100),
            Self::VolumeDown {} => current.saturating_sub(5).min(100),
            Self::SetVolume { percent } => percent.min(100),
            _ => unreachable!("only volume adjustments have a target level"),
        }
    }
}

// Common phrases have deterministic behavior even when the model is offline.
pub fn phrase(text: &str) -> Option<Command> {
    use Command::*;
    let words = text.trim().trim_end_matches(['.', '!', '?']).to_lowercase();
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(match words.as_str() {
        "pausa"
        | "pausar"
        | "pausa la música"
        | "pausa la musica"
        | "pausa la reproducción"
        | "pause" => Pause {},
        "reproduce" | "reproducir" | "reproduce música" | "reanuda" | "reanuda la música"
        | "play" => Play {},
        "siguiente" | "siguiente canción" | "siguiente pista" | "next" => Next {},
        "anterior" | "canción anterior" | "pista anterior" | "previous" => Previous {},
        "sube el volumen" | "subir volumen" | "sube volumen" => VolumeUp {},
        "baja el volumen" | "bajar volumen" | "baja volumen" => VolumeDown {},
        "silencia" | "silenciar" | "silencia el audio" | "silencia la pc" | "mute" => Mute {},
        "activa el sonido" | "activar sonido" | "quita el silencio" | "unmute" => Unmute {},
        _ => {
            let value = [
                "volumen ",
                "pon el volumen al ",
                "ajusta el volumen al ",
                "sube el volumen al ",
                "baja el volumen al ",
                "pon el volumen a ",
            ]
            .iter()
            .find_map(|p| words.strip_prefix(p))?;
            let percent = value.trim_end_matches('%').trim().parse::<u8>().ok()?;
            SetVolume { percent }
        }
    })
}

pub async fn apply(command: Command) -> Result<(), &'static str> {
    if !command.valid() {
        return Err("Elige un volumen entre 0 y 100 %.");
    }
    #[cfg(target_os = "linux")]
    return linux::run(command).await;
    #[cfg(target_os = "macos")]
    return macos::run(command).await;
    #[cfg(target_os = "windows")]
    return win::run(command).await;
}

#[cfg(unix)]
async fn utility(path: &str, args: &[&str]) -> Option<String> {
    use std::process::Stdio;
    use std::time::Duration;
    let mut child = tokio::process::Command::new(path);
    child
        .args(args)
        .env("LC_ALL", "C")
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    let result = tokio::time::timeout(Duration::from_secs(4), child.output())
        .await
        .ok()?
        .ok()?;
    result
        .status
        .success()
        .then(|| String::from_utf8_lossy(&result.stdout).trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounds() {
        assert_eq!(Command::VolumeUp {}.level(98), 100);
        assert_eq!(Command::VolumeDown {}.level(2), 0);
        assert!(Command::SetVolume { percent: 0 }.valid());
        assert!(!Command::SetVolume { percent: 101 }.valid());
    }
    #[test]
    fn strict() {
        for value in [
            r#"{"action":"pause","args":"x"}"#,
            r#"{"action":"unknown"}"#,
            r#"{"action":"set_volume","percent":-1}"#,
            r#"{"action":"play","percent":50}"#,
            r#"{"action":"set_volume","percent":10.5}"#,
        ] {
            assert!(serde_json::from_str::<Command>(value).is_err());
        }
    }
    #[test]
    fn phrases() {
        assert_eq!(
            phrase("Pon el volumen al 40 %"),
            Some(Command::SetVolume { percent: 40 })
        );
        assert_eq!(phrase("PAUSA la música."), Some(Command::Pause {}));
        assert!(phrase("abre mi carpeta siguiente").is_none());
        assert!(phrase("pausa y reinicia").is_none());
    }
}
