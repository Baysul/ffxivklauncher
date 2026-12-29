//! What a profiler needs to tell plugins apart. .NET compiles them while the game runs, so only .NET knows which code is whose.
use crate::settings;
use anyhow::{Context as _, Result};
use std::{collections::BTreeMap, fs};

/// Has .NET write down the methods that it compiles, from its start on, if that is wanted. The files of earlier starts are
/// deleted in any case, because they can have hundreds of megabytes.
pub fn environment(is_wanted: bool) -> Result<BTreeMap<String, String>> {
    let dir = settings::data_dir().join("plugin-names");
    if is_wanted {
        settings::create_dir(&dir)?;
    } else if !dir.exists() {
        return Ok(BTreeMap::new());
    }
    for entry in fs::read_dir(&dir)?.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|kind| kind == "nettrace") {
            fs::remove_file(&path).with_context(|| format!("{} stays", path.display()))?;
        }
    }
    if !is_wanted {
        return Ok(BTreeMap::new());
    }
    // Proton sees the whole file system in drive Z. Dalamud's injector has .NET too, so there is a file for each process.
    let file = format!("Z:{}/{{pid}}.nettrace", dir.display());
    // Methods, and the assemblies that they are from. Level 5, because the names are only in the longest messages.
    let events = "Microsoft-Windows-DotNETRuntime:0x200000001C:5";
    let variables = [
        ("DOTNET_EnableEventPipe", "1"),
        ("DOTNET_EventPipeOutputPath", &file),
        ("DOTNET_EventPipeOutputStreaming", "1"),
        ("DOTNET_EventPipeConfig", events),
        ("DOTNET_EventPipeEnableStackwalk", "0"),
    ];
    Ok(variables
        .map(|(name, value)| (name.into(), value.into()))
        .into())
}
