//! The launcher window normally closes before the game chooses a renderer.
use crate::words::Notice;
use std::{collections::HashMap, time::Duration};

/// A missing or unresponsive notification service leaves the notice to the launcher.
pub async fn show(notice: &Notice) -> bool {
    smol::future::or(async { send(notice).await.is_ok() }, async {
        smol::Timer::after(Duration::from_secs(3)).await;
        false
    })
    .await
}

async fn send(notice: &Notice) -> zbus::Result<()> {
    let bus = zbus::Connection::session().await?;
    bus.call_method(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        Some("org.freedesktop.Notifications"),
        "Notify",
        &(
            "ffxivk launcher",
            0u32,
            "ffxivk-launcher",
            notice.title.as_str(),
            notice.text.as_str(),
            Vec::<&str>::new(),
            HashMap::<&str, zbus::OwnedVariant>::new(),
            -1i32,
        ),
    )
    .await?;
    Ok(())
}
