use super::{Command, utility};

const ERROR: &str =
    "macOS no confirmó la acción. Revisa la salida de audio y el permiso de Automatización.";

async fn player() -> Result<&'static str, &'static str> {
    for name in ["Spotify", "Music"] {
        if utility("/usr/bin/pgrep", &["-x", name]).await.is_some() {
            return Ok(name);
        }
    }
    Err("Abre Spotify o Música para usar los controles.")
}

pub async fn run(cmd: Command) -> Result<(), &'static str> {
    use Command::*;
    let script = match cmd {
        Mute {} => "set volume with output muted".into(),
        Unmute {} => "set volume without output muted".into(),
        SetVolume { percent } => format!("set volume output volume {percent}"),
        VolumeUp {} | VolumeDown {} => {
            let delta = if matches!(cmd, VolumeUp {}) {
                "+ 5"
            } else {
                "- 5"
            };
            format!(
                "set v to (output volume of (get volume settings)) {delta}\n\
                 if v > 100 then set v to 100\n\
                 if v < 0 then set v to 0\n\
                 set volume output volume v"
            )
        }
        _ => {
            let verb = match cmd {
                Play {} => "play",
                Pause {} => "pause",
                Next {} => "next track",
                Previous {} => "previous track",
                _ => unreachable!(),
            };
            let app = player().await?;
            // Both substitutions are constants. Never evaluate phone text.
            format!(
                "if application \"{app}\" is not running then error \"Sin reproductor\"\n\
                 tell application \"{app}\" to {verb}"
            )
        }
    };
    utility("/usr/bin/osascript", &["-e", &script])
        .await
        .map(|_| ())
        .ok_or(ERROR)
}
