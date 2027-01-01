using System.Globalization;
using System.Text.Json;

using Newtonsoft.Json;

using Serilog;

using XIVLauncher.Common;
using XIVLauncher.Common.Addon;
using XIVLauncher.Common.Dalamud;
using XIVLauncher.Common.Unix.Compatibility.Dxvk;
using XIVLauncher.Common.Unix.Compatibility.Wine;
using XIVLauncher.Common.Util;

namespace Ffxivk.Session;

/// <summary>
/// XIVLauncher's folder and its settings, with the defaults of XIVLauncher.Core's Program.LoadConfig.
/// launcher.ini is only read, never written, so it is read here instead of with XIVLauncher's own class, which saves the defaults.
/// </summary>
public sealed class Settings
{
    private readonly Dictionary<string, string> values = new(StringComparer.Ordinal);

    public DirectoryInfo Storage { get; }

    public DirectoryInfo GamePath { get; }

    public Settings(string storage, string gamePath)
    {
        // XIVLauncher uses the folder that ~/.xlcore points to. With another spelling, the link in the prefix would be replaced each time.
        var folder = new DirectoryInfo(Path.TrimEndingDirectorySeparator(Path.GetFullPath(storage)));
        // Somebody who never had XIVLauncher has none yet.
        folder.Create();
        Storage = folder.ResolveLinkTarget(true) as DirectoryInfo ?? folder;
        GamePath = new DirectoryInfo(Path.TrimEndingDirectorySeparator(Path.GetFullPath(gamePath)));

        var file = Path.Combine(Storage.FullName, "launcher.ini");

        if (!File.Exists(file))
        {
            Log.Information("There is no launcher.ini, using XIVLauncher's defaults");
            return;
        }

        foreach (var line in File.ReadLines(file))
        {
            var split = line.IndexOf('=');

            if (split > 0 && line[0] is not (';' or '#' or '['))
                values[line[..split].Trim()] = line[(split + 1)..].Trim();
        }
    }

    /// <summary>A folder in the storage. It is created, as XIVLauncher does.</summary>
    public DirectoryInfo Folder(string name) => Directory.CreateDirectory(Path.Combine(Storage.FullName, name));

    public string AcceptLanguage => Text("AcceptLanguage") ?? ApiHelpers.GenerateAcceptLanguage();
    public ClientLanguage Language => Choice("ClientLanguage", ClientLanguage.English);
    public DpiAwareness DpiAwareness => Choice("DpiAwareness", DpiAwareness.Unaware);
    public bool EncryptArguments => Switch("IsEncryptArgs", true);
    public string AdditionalArguments => Text("AdditionalArgs") ?? "";
    public bool IgnoreSteam => Switch("IsIgnoringSteam", false);

    public DirectoryInfo GameConfigPath
    {
        get
        {
            var path = Place("GameConfigPath");

            // As in Program.FixConfigPaths: an old mistake of XIVLauncher.
            if (path is null || (path.Name == GamePath.Name && path.FullName.StartsWith(Storage.FullName, StringComparison.Ordinal)))
                return Folder("ffxivConfig");

            return path;
        }
    }

    /// <summary>
    /// XIVLauncher falls back to a folder in ~/.config if the chosen one is gone. This falls back to its default instead.
    /// </summary>
    public DirectoryInfo PatchPath => Place("PatchPath") is { Exists: true } path ? path : Folder("patch");

    public bool KeepPatches => Switch("KeepPatches", false);
    public long PatchSpeedLimit => Math.Max(0, Number("PatchSpeedLimit"));

    public DalamudLoadMethod DalamudLoadMethod => Choice("DalamudLoadMethod", DalamudLoadMethod.EntryPoint);
    public int DalamudLoadDelay => (int)Math.Clamp(Number("DalamudLoadDelay"), 0, int.MaxValue);
    public string? DalamudBetaKind => Text("DalamudBetaKind");
    public string? DalamudBetaKey => Text("DalamudBetaKey");
    public DirectoryInfo? DalamudManualPath => Switch("DalamudManualInjectionEnabled", false) ? Place("DalamudManualInjectPath") : null;

    public RBWineSyncType Sync => Choice("RB_WineSync", RBWineSyncType.FSync);
    public RBUmuLauncherType Umu => Choice("RB_UmuLauncher", RBUmuLauncherType.System);
    public bool Wayland => Switch("WaylandEnabled", false);
    public bool Nvapi => Switch("RB_NvapiEnabled", true);
    public bool GameMode => Switch("GameModeEnabled", false);
    public bool ProtonLogging => Switch("RB_ProtonLoggingEnabled", false);
    public bool ProtonLoggingVerbose => Switch("RB_ProtonLoggingVerbose", false);
    public int FrameRate => (int)Math.Clamp(Number("RB_DxvkFrameRate"), 0, 10000);
    public bool WineD3DVulkan => Switch("RB_ProtonUseVulkanWineD3D", false);
    public string DebugVars => Text("WineDebugVars") ?? "-all";
    public string DllOverrides => Text("WineDLLOverrides") is { } text && WineSettings.WineDLLOverrideIsValid(text) ? text : "";

    public RBHudType Hud => Choice("RB_HudType", RBHudType.None);
    public string? MangoHudFile => Place("RB_MangoHudCustomFile")?.FullName;
    public string MangoHudText => Text("RB_MangoHudCustomString") ?? Dxvk.MANGOHUD_DEFAULT_STRING;
    public string MangoHudArguments => Text("RB_MangoHudArguments") ?? "";
    public bool Gamescope => Switch("RB_GamescopeEnabled", false);
    public string GamescopeArguments => Text("RB_GamescopeArguments") ?? "";

    public bool FixLdPreload => Switch("FixLDP", false);
    public bool FixInputMethod => Switch("FixIM", false);
    public bool FixLocale => Switch("FixLocale", false);
    public bool FixError127 => Switch("FixError127", false);
    public bool HideWineExports => Switch("FixHideWineExports", true);
    public bool WithoutTimeZone => Switch("DontUseSystemTz", false);

    public bool DiscordBridge => Switch("UseDiscordRpcBridge", false);
    public int? DiscordBridgePort => Switch("DiscordRpcUseCustomPort", false) && Number("DiscordRpcCustomPort") is > 0 and < 65536 and var port ? (int)port : null;

    /// <summary>Up to three Windows programs that are started in the prefix before the game.</summary>
    public IEnumerable<(string Path, string Arguments, bool WineD3D)> Apps
    {
        get
        {
            for (var i = 1; i <= 3; i++)
            {
                if (Switch($"RB_App{i}Enabled", false) && Place($"RB_App{i}") is { } path)
                    yield return (path.FullName, Text($"RB_App{i}Args") ?? "", Switch($"RB_App{i}WineD3D", false));
            }
        }
    }

    public List<IAddon> Addons
    {
        get
        {
            try
            {
                var entries = JsonConvert.DeserializeObject<List<AddonEntry>>(Text("Addons") ?? "[]") ?? [];
                return entries.Where(entry => entry.IsEnabled && entry.Addon is not null).Select(entry => (IAddon)entry.Addon).ToList();
            }
            catch (Newtonsoft.Json.JsonException)
            {
                Log.Warning("XIVLauncher's list of programs to start with the game cannot be read");
                return [];
            }
        }
    }

    /// <summary>Whether XIVLauncher knows this account as a free trial. Only accounts.json says so.</summary>
    public bool IsFreeTrial(string id)
    {
        try
        {
            using var accounts = JsonDocument.Parse(File.ReadAllText(Path.Combine(Storage.FullName, "accounts.json")));

            return accounts.RootElement.ValueKind == JsonValueKind.Array && accounts.RootElement.EnumerateArray().Any(account =>
                account.ValueKind == JsonValueKind.Object
                && account.TryGetProperty("UserName", out var name) && string.Equals(name.GetString(), id, StringComparison.OrdinalIgnoreCase)
                && account.TryGetProperty("IsFreeTrial", out var trial) && trial.ValueKind == JsonValueKind.True);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or System.Text.Json.JsonException or InvalidOperationException)
        {
            return false;
        }
    }

    private string? Text(string name) => values.TryGetValue(name, out var value) && value.Length > 0 ? value : null;

    private bool Switch(string name, bool other) => bool.TryParse(Text(name), out var value) ? value : other;

    private long Number(string name) => long.TryParse(Text(name), NumberStyles.Integer, CultureInfo.InvariantCulture, out var value) ? value : 0;

    private T Choice<T>(string name, T other) where T : struct, Enum => Enum.TryParse<T>(Text(name), true, out var value) && Enum.IsDefined(value) ? value : other;

    /// <summary>A path. Paths in the folders that XIVLauncher used before are read as paths in the present one, as in StorageHelper.FixConfigPath.</summary>
    private DirectoryInfo? Place(string name)
    {
        if (Text(name) is not { } path)
            return null;

        var home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        var data = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);

        foreach (var old in new[] { Path.Combine(home, ".xlcore"), Path.Combine(data, "xlcore") })
        {
            if (Storage.FullName != old && (path == old || path.StartsWith(old + "/", StringComparison.Ordinal)))
                path = Storage.FullName + path[old.Length..];
        }

        return new DirectoryInfo(path);
    }
}
