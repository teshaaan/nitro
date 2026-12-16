// How the app and the command line talk to nitrod, the service that runs
// as root and is the only program allowed to change the mode and fans.
//
// They talk over D-Bus, the standard Linux message bus. nitrod owns the name
// below on the *system* bus; anyone logged in may call it (see
// packaging/io.github.teshaaan.Nitro.conf).

use crate::control::FanSetting;
use crate::sensors::Mode;

pub const BUS_NAME: &str = "io.github.teshaaan.Nitro";
pub const PATH: &str = "/io/github/teshaaan/Nitro";

// The `proxy` macro writes a `NitroProxy` type with these methods. Each
// call sends a message to nitrod and waits for its answer.
#[zbus::proxy(
    interface = "io.github.teshaaan.Nitro1",
    default_service = "io.github.teshaaan.Nitro",
    default_path = "/io/github/teshaaan/Nitro"
)]
pub trait Nitro {
    /// A platform_profile name, like "quiet".
    fn set_mode(&self, mode: &str) -> zbus::fdo::Result<()>;
    fn set_fans_auto(&self) -> zbus::fdo::Result<()>;
    fn set_fans_max(&self) -> zbus::fdo::Result<()>;
    /// Percent for the CPU and GPU fan. nitrod raises anything below 30%.
    fn set_fans_custom(&self, cpu: u8, gpu: u8) -> zbus::fdo::Result<()>;
}

/// Something to ask nitrod to do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Request {
    Mode(Mode),
    Fans(FanSetting),
}

/// Sends a request to nitrod and waits for the answer. On failure, the error
/// is a sentence for the user.
pub fn send(request: Request) -> Result<(), String> {
    // zbus is async; `block_on` runs it here and waits until it's done.
    zbus::block_on(async {
        let connection = zbus::Connection::system().await?;
        let nitro = NitroProxy::new(&connection).await?;
        match request {
            Request::Mode(mode) => nitro.set_mode(mode.kernel_name()).await,
            Request::Fans(FanSetting::Auto) => nitro.set_fans_auto().await,
            Request::Fans(FanSetting::Max) => nitro.set_fans_max().await,
            Request::Fans(FanSetting::Custom { cpu, gpu }) => nitro.set_fans_custom(cpu, gpu).await,
        }
    })
    .map_err(describe)
}

/// Whether nitrod is running.
pub fn is_running() -> bool {
    zbus::block_on(async {
        let connection = zbus::Connection::system().await?;
        let bus = zbus::fdo::DBusProxy::new(&connection).await?;
        bus.name_has_owner(BUS_NAME.try_into()?).await
    })
    .unwrap_or(false)
}

fn describe(error: zbus::fdo::Error) -> String {
    match error {
        zbus::fdo::Error::ServiceUnknown(_) | zbus::fdo::Error::NameHasNoOwner(_) => {
            "The NitroSense service isn't running. Install it with ./install.sh.".to_string()
        }
        zbus::fdo::Error::Failed(message) | zbus::fdo::Error::InvalidArgs(message) => message,
        other => format!("Couldn't reach the NitroSense service: {other}"),
    }
}
