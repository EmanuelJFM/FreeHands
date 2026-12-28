use super::{Command, utility};
use std::path::Path;

const AUDIO: &str =
    "No se pudo controlar el audio. Revisa wpctl o pactl y la salida predeterminada.";
const PLAYER: &str =
    "No se pudo controlar el reproductor. Instala playerctl y abre un reproductor MPRIS.";
const PULSE: &str = "@DEFAULT_SINK@";
const WIRE: &str = "@DEFAULT_AUDIO_SINK@";

fn pulse_percent(s: &str) -> Option<u8> {
    s.split_whitespace()
        .filter_map(|v| v.strip_suffix('%')?.parse::<u8>().ok())
        .max()
}

pub async fn run(cmd: Command) -> Result<(), &'static str> {
    use Command::*;
    let control = match cmd {
        Play {} => "play",
        Pause {} => "pause",
        Next {} => "next",
        Previous {} => "previous",
        _ => "",
    };
    if !control.is_empty() {
        return utility("/usr/bin/playerctl", &[control])
            .await
            .map(|_| ())
            .ok_or(PLAYER);
    }
    let wp = Path::new("/usr/bin/wpctl").is_file();
    let tool = if wp {
        "/usr/bin/wpctl"
    } else {
        "/usr/bin/pactl"
    };
    let result = match cmd {
        Mute {} | Unmute {} => {
            let v = if matches!(cmd, Mute {}) { "1" } else { "0" };
            if wp {
                utility(tool, &["set-mute", WIRE, v]).await
            } else {
                utility(tool, &["set-sink-mute", PULSE, v]).await
            }
        }
        _ if wp => {
            let value = match cmd {
                VolumeUp {} => "5%+".to_string(),
                VolumeDown {} => "5%-".to_string(),
                SetVolume { percent } => format!("{percent}%"),
                _ => unreachable!(),
            };
            utility(tool, &["set-volume", "-l", "1.0", WIRE, &value]).await
        }
        _ => {
            let current = if matches!(cmd, SetVolume { .. }) {
                0
            } else {
                let output = utility(tool, &["get-sink-volume", PULSE])
                    .await
                    .ok_or(AUDIO)?;
                pulse_percent(&output).ok_or(AUDIO)?
            };
            let value = format!("{}%", cmd.level(current));
            utility(tool, &["set-sink-volume", PULSE, &value]).await
        }
    };
    result.map(|_| ()).ok_or(AUDIO)
}
#[cfg(test)]
mod tests {
    #[test]
    fn pulse() {
        assert_eq!(
            super::pulse_percent("Volume: left: 100 / 35% / ... right: 200 / 45% / ..."),
            Some(45)
        );
        assert_eq!(super::pulse_percent("no sink"), None)
    }
}

#[cfg(test)]
mod integration {
    use super::*;
    #[tokio::test]
    #[ignore = "Requires an isolated PulseAudio server with only FreeHandsTest and no wpctl"]
    async fn pulse_virtual_output() {
        let pactl = "/usr/bin/pactl";
        assert!(!Path::new("/usr/bin/wpctl").exists());
        assert_eq!(
            utility(pactl, &["get-default-sink"]).await.as_deref(),
            Some("FreeHandsTest")
        );
        for (cmd, expected) in [
            (Command::SetVolume { percent: 98 }, 98),
            (Command::VolumeUp {}, 100),
            (Command::VolumeDown {}, 95),
            (Command::SetVolume { percent: 2 }, 2),
            (Command::VolumeDown {}, 0),
        ] {
            run(cmd).await.unwrap();
            let value = utility(pactl, &["get-sink-volume", PULSE]).await.unwrap();
            assert_eq!(pulse_percent(&value), Some(expected));
        }
        for (cmd, expected) in [(Command::Mute {}, "yes"), (Command::Unmute {}, "no")] {
            run(cmd).await.unwrap();
            assert!(
                utility(pactl, &["get-sink-mute", PULSE])
                    .await
                    .unwrap()
                    .ends_with(expected)
            );
        }
    }
}
