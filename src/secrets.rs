//! Passwords in the Secret Service (KWallet, GNOME Keyring). Calls can block while the wallet asks to be unlocked.
use crate::session::Secret;
use anyhow::{Context as _, Result, anyhow, bail};
use oo7::dbus::{Collection, Error, Service, ServiceError};
use std::time::Duration;

/// Time for the player to unlock the wallet, or to create one.
const PATIENCE: Duration = Duration::from_secs(120);

pub fn load(id: &str) -> Result<Option<Secret>> {
    run(async {
        let service = Service::encrypted().await?;
        let Some(wallet) = open(&service).await? else {
            return Ok(None);
        };
        let items = wallet.search_items(&attributes(id)).await?;
        let Some(item) = items.first() else {
            return Ok(None);
        };
        let secret = item.secret().await?;
        Ok(secret.as_str().map(|password| Secret(password.to_owned())))
    })
}

pub fn store(id: &str, password: &Secret) -> Result<()> {
    run(async {
        let service = Service::encrypted().await?;
        let wallet = match open(&service).await? {
            Some(wallet) => wallet,
            None => service.default_collection().await?,
        };
        let secret = oo7::Secret::text(&password.0);
        let label = "Final Fantasy XIV password";
        wallet
            .create_item(label, &attributes(id), secret, true, None)
            .await?;
        Ok(())
    })
}

pub fn forget(id: &str) -> Result<()> {
    run(async {
        let service = Service::encrypted().await?;
        if let Some(wallet) = open(&service).await? {
            for item in wallet.search_items(&attributes(id)).await? {
                item.delete(None).await?;
            }
        }
        Ok(())
    })
}

/// Whether two IDs are the same account.
pub fn same(one: &str, other: &str) -> bool {
    attributes(one) == attributes(other)
}

/// Only ours: what XIVLauncher stores has other attributes.
fn attributes(id: &str) -> [(&'static str, String); 2] {
    // Square Enix does not tell small letters from capitals in an ID.
    [
        ("application", "ffxivk-launcher".into()),
        ("account", id.to_lowercase()),
    ]
}

/// The player's normal wallet, unlocked.
async fn open(service: &Service) -> Result<Option<Collection>, Error> {
    let wallet = service.with_alias(Service::DEFAULT_COLLECTION).await?;
    if let Some(wallet) = &wallet
        && wallet.is_locked().await?
    {
        wallet.unlock(None).await?;
    }
    Ok(wallet)
}

/// Waits for the answer, but not for ever.
fn run<T>(work: impl Future<Output = Result<T, Error>>) -> Result<T> {
    let result = smol::block_on(smol::future::or(async { Some(work.await) }, async {
        smol::Timer::after(PATIENCE).await;
        None
    }));
    match result {
        Some(Ok(value)) => Ok(value),
        Some(Err(Error::Dismissed | Error::Service(ServiceError::IsLocked(_)))) => {
            bail!("The password wallet is locked")
        }
        Some(Err(error)) => Err(anyhow!(error))
            .context("No password wallet answers. KWallet or GNOME Keyring has to be running"),
        None => bail!("The password wallet was not unlocked in time"),
    }
}
