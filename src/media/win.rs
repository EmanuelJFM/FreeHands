use super::Command;
use windows::{
    Media::Control::GlobalSystemMediaTransportControlsSessionManager as Sessions,
    Win32::{
        Media::Audio::{
            Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia,
            eRender,
        },
        System::{
            Com::{CLSCTX_ALL, CoCreateInstance},
            WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
        },
    },
    core::Result as WinResult,
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // Balanced on the same worker thread, after all COM interfaces are released.
        unsafe { RoUninitialize() }
    }
}
fn dispatch(cmd: Command) -> WinResult<bool> {
    use Command::*;
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    let _apartment = Apartment;
    if cmd.is_volume() {
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let speaker = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let endpoint: IAudioEndpointVolume = speaker.Activate(CLSCTX_ALL, None)?;
            let ctx = std::ptr::null();
            match cmd {
                Mute {} | Unmute {} => endpoint.SetMute(matches!(cmd, Mute {}), ctx)?,
                _ => {
                    let current = (endpoint.GetMasterVolumeLevelScalar()? * 100.0).round() as u8;
                    endpoint
                        .SetMasterVolumeLevelScalar(f32::from(cmd.level(current)) / 100.0, ctx)?;
                }
            }
        }
        return Ok(true);
    }
    let session = Sessions::RequestAsync()?.join()?.GetCurrentSession()?;
    match cmd {
        Play {} => session.TryPlayAsync()?,
        Pause {} => session.TryPauseAsync()?,
        Next {} => session.TrySkipNextAsync()?,
        Previous {} => session.TrySkipPreviousAsync()?,
        _ => unreachable!(),
    }
    .join()
}
pub async fn run(cmd: Command) -> Result<(), &'static str> {
    let task = tokio::task::spawn_blocking(move || dispatch(cmd));
    match task.await {
        Ok(Ok(true)) => Ok(()),
        _ if cmd.is_volume() => Err("Windows no pudo ajustar la salida de audio predeterminada."),
        _ => Err("Abre un reproductor con controles multimedia de Windows e inténtalo de nuevo."),
    }
}
