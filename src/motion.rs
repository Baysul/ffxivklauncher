//! Whether the desktop asks for less motion. GPUI does not read this on Linux.
use anyhow::Result;
use std::collections::HashMap;
use zbus::OwnedVariant;

/// False if the desktop does not say.
pub async fn reduced() -> bool {
    settings().await.is_ok_and(|all| {
        let get = |space: &str, key: &str| all.get(space).and_then(|keys| keys.get(key));
        let number = |space, key| get(space, key).and_then(|v| u32::try_from(v).ok());
        let flag = |space, key| get(space, key).and_then(|v| bool::try_from(v).ok());
        let text = |space, key| get(space, key).and_then(|v| <&str>::try_from(v).ok());
        number(APPEARANCE, "reduced-motion") == Some(1)
            || flag(GNOME, "enable-animations") == Some(false)
            || text(KDE, "AnimationDurationFactor")
                .and_then(|factor| factor.parse::<f32>().ok())
                .is_some_and(|factor| factor <= 0.)
    })
}

const APPEARANCE: &str = "org.freedesktop.appearance";
const GNOME: &str = "org.gnome.desktop.interface";
const KDE: &str = "org.kde.kdeglobals.KDE";

async fn settings() -> Result<HashMap<String, HashMap<String, OwnedVariant>>> {
    let bus = zbus::Connection::session().await?;
    let reply = bus
        .call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Settings"),
            "ReadAll",
            &(vec![APPEARANCE, GNOME, KDE],),
        )
        .await?;
    Ok(reply.body().deserialize()?)
}
