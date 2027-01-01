using System.ComponentModel;
using System.Diagnostics;
using System.Formats.Tar;
using System.Net.Http;
using System.Security.Cryptography;
using System.Text.RegularExpressions;

using Serilog;

using XIVLauncher.Common;
using XIVLauncher.Common.Addon;
using XIVLauncher.Common.Dalamud;
using XIVLauncher.Common.Game;
using XIVLauncher.Common.Game.Exceptions;
using XIVLauncher.Common.PlatformAbstractions;
using XIVLauncher.Common.Unix;
using XIVLauncher.Common.Unix.Compatibility;
using XIVLauncher.Common.Unix.Compatibility.Dxvk;
using XIVLauncher.Common.Unix.Compatibility.Dxvk.Releases;
using XIVLauncher.Common.Unix.Compatibility.Nvapi.Releases;
using XIVLauncher.Common.Unix.Compatibility.Wine;
using XIVLauncher.Common.Unix.Compatibility.Wine.Releases;

namespace Ffxivk.Session;

/// <summary>How to start the game: from the command and from the login.</summary>
public sealed record GameOptions(string Proton, bool Overlay, bool GamePerformance, bool Steam, string UniqueId, int Region, int MaxExpansion);

/// <summary>
/// The launcher's variables for the game, and those that the player added in its settings. If both have a name, the launcher's counts, because
/// its settings would say something wrong otherwise.
/// </summary>
public sealed record GameEnvironment(IReadOnlyDictionary<string, string> Own, IReadOnlyDictionary<string, string> Player);

/// <summary>XIVLauncher's MainPage.StartGameAndAddon and Program.CreateCompatToolsInstance, always with Proton.</summary>
public sealed partial class GameStart(Settings settings, Launcher launcher, HttpClient http, GameOptions options)
{
    /// <summary>Ends with the event "exited".</summary>
    public async Task Run(DalamudSetup? dalamud)
    {
        var dalamudReady = false;
        var troubleshooting = "";

        if (dalamud is not null)
        {
            Output.Step("dalamud", true);
            new UnixDalamudCompatibilityCheck().EnsureCompatibility();

            var check = DalamudSetup.Troubleshooting(settings, http);
            dalamudReady = await dalamud.Wait();
            troubleshooting = await check.WaitAsync(Stop.Token);
        }

        var (environment, player) = await Confirm();

        // From here, programs change the prefix. They are not interrupted.
        Stop.Token.ThrowIfCancellationRequested();
        Output.Step("proton", false);

        SetEnvironment(environment, player);
        var tools = CreateTools(await EnsureUmu(), player);
        SetPlayerEnvironment(tools, environment, player);
        ClearEnvironment(tools, player);
        await PrepareProton(tools);
        StartApps(tools);
        var bridge = StartDiscordBridge();

        var gameArguments = GameArguments(tools);

        // Without Dalamud, the DalamudLauncher is never used.
        var dalamudLauncher = dalamud is null || !dalamudReady ? null : new DalamudLauncher(new UnixDalamudRunner(tools, dalamud.Updater.Runtime), dalamud.Updater,
            settings.DalamudLoadMethod, settings.GamePath, settings.Storage, settings.Folder("logs"), settings.Language,
            settings.DalamudLoadDelay, false, false, false, troubleshooting);

        Stop.Close();
        Output.Step("start", false);
        ConsoleToLog.Watch = WatchRuntime;

        var before = GameFiles.Running(withLauncher: false);

        // Other programs that start with the game can have .NET, too.
        var forProfiler = environment.Where(variable => IsForProfiler(variable.Key)).ToList();
        forProfiler.ForEach(variable => Environment.SetEnvironmentVariable(variable.Key, variable.Value));
        using var process = Launch(new UnixGameRunner(tools, dalamudLauncher, dalamudReady), gameArguments);
        forProfiler.ForEach(variable => Environment.SetEnvironmentVariable(variable.Key, null));
        var (pid, clock) = await FindGame(process, before, dalamudReady);
        ConsoleToLog.Watch = null;

        Output.Started(pid);
        HoldPerformance(pid);

        var addons = StartAddons(pid);
        var (code, seconds) = await WaitForEnd(process, pid, before, clock);

        try
        {
            if (bridge is not null)
                await bridge.StopRpcBridge().WaitAsync(TimeSpan.FromSeconds(5));

            if (addons.IsRunning)
                addons.StopAddons();
        }
        catch (Exception ex)
        {
            Log.Warning(ex, "Could not end what was started with the game");
        }

        Finished?.Invoke();
        Output.Exited(code, seconds);
    }

    /// <summary>Tells the launcher that the game is about to start, and returns the variables it wants for the game.</summary>
    public required Func<Task<GameEnvironment>> Confirm { get; init; }

    /// <summary>Called after the game has ended, before the last event.</summary>
    public Action? Finished { get; init; }

    // XIVLauncher's own download of umu checks nothing, so it never gets an address.
    private static readonly Version UmuVersion = new(1, 4, 1);
    private const string UmuAddress = "https://github.com/Open-Wine-Components/umu-launcher/releases/download/1.4.1/umu-launcher-1.4.1-zipapp.tar";
    private const string UmuSha256 = "97b6ff2981912a6b9cd223ec4fb5c4e0a819e5c166811e0f82ae60fad0801c21";

    /// <summary>The installed umu-run, or else the one in XIVLauncher's folder, which is downloaded if it is missing or older than ours. Null if it is not wanted.</summary>
    private async Task<UmuLauncherRelease?> EnsureUmu()
    {
        if (settings.Umu == RBUmuLauncherType.Disabled)
            return null;

        if (settings.Umu == RBUmuLauncherType.System && FindProgram("umu-run") is { } installed)
            return new UmuLauncherRelease(installed, "");

        var tools = settings.Folder("compatibilitytool");
        var folder = Path.Combine(tools.FullName, "umu");
        var program = Path.Combine(folder, "umu-run");
        var version = Path.Combine(folder, "version");

        if (File.Exists(program) && File.Exists(version) && Version.TryParse(File.ReadAllText(version).Trim(), out var there) && there >= UmuVersion)
            return new UmuLauncherRelease(program, "");

        Log.Information("Downloading umu {Version}", UmuVersion);
        var archive = await http.GetByteArrayAsync(UmuAddress);

        if (Convert.ToHexStringLower(SHA256.HashData(archive)) != UmuSha256)
            throw new SessionException("start_failed", "The downloaded umu is not the expected file");

        try
        {
            if (Directory.Exists(folder))
                Directory.Delete(folder, true);

            // The archive has everything in a folder "umu".
            await TarFile.ExtractToDirectoryAsync(new MemoryStream(archive), tools.FullName, true);
            await File.WriteAllTextAsync(version, UmuVersion.ToString());
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            throw new SessionException("start_failed", "umu could not be unpacked", ex);
        }

        return new UmuLauncherRelease(program, "");
    }

    private static bool downloadsRuntime;

    /// <summary>
    /// umu downloads the container that Proton runs in when it is missing or there is a newer one. That is hundreds of megabytes, and the game
    /// only appears afterwards. umu says so in its error output, but not how much is done. With other words than these, nothing changes.
    /// </summary>
    private static void WatchRuntime(string line)
    {
        // It says "Running ..." last, when Proton starts.
        bool? now = RuntimeDownload().IsMatch(line) ? true : line.StartsWith("INFO: Running ", StringComparison.Ordinal) ? false : null;

        if (now is not { } downloads || downloads == downloadsRuntime)
            return;

        downloadsRuntime = downloads;
        Output.Step(downloads ? "runtime" : "start", false);
    }

    /// <summary>"Downloading steamrt4 (4.0.20261204.1), please wait...", or "Found '...' in cache, resuming..." after an interruption.</summary>
    [GeneratedRegex(@"^INFO: (Downloading \S+ \(.*\), please wait|Found '.*' in cache, resuming)")]
    private static partial Regex RuntimeDownload();

    private CompatibilityTools CreateTools(UmuLauncherRelease? umu, IReadOnlyDictionary<string, string> player)
    {
        var proton = new DirectoryInfo(Path.TrimEndingDirectorySeparator(Path.GetFullPath(options.Proton)));

        // It finds Steam's folder.
        var manager = new WineManager(settings.Storage.FullName, false, true);

        var prefix = new DirectoryInfo(Environment.GetEnvironmentVariable("PROTONPREFIX") is { Length: > 0 } other ? other : Path.Combine(settings.Storage.FullName, "protonprefix"));
        var config = settings.GameConfigPath;
        config.Create();

        var paths = new XLCorePaths(prefix, settings.Storage, settings.GamePath, config, manager.SteamFolder);

        // The game's error output comes to our log through the console, see Output. XIVLauncher's second copy of it is not needed.
        var wine = new WineSettings(new ProtonCustomRelease(proton.Name, proton.Name, proton.Name, proton.Parent?.FullName ?? "/", ""),
            umu, DllOverrides(player), paths, DebugVars(), new FileInfo("/dev/null"), settings.Sync, settings.Wayland, false, false);

        var (hud, hudText) = Hud();

        Log.Information("Proton {Proton:l}, umu {Umu:l}, sync {Sync}, Wayland {Wayland}, NVAPI {Nvapi}, overlay {Hud}",
            proton.FullName, wine.IsUsingUmu ? wine.UmuLauncher.Name : "off", settings.Sync, settings.Wayland, settings.Nvapi, hud);

        // "DXVK on" makes Wine take d3d11.dll from the game's folder, or DXVK if there is none. It is never off here.
        return new CompatibilityTools(wine, new DxvkCustomRelease("Enabled", "Enabled", "", ""), settings.FrameRate, hud, hudText,
            settings.Nvapi ? new NvapiCustomRelease("Enabled", "Enabled", "", "") : new NvapiCustomRelease("Disabled", "Disabled", "DISABLED", ""),
            settings.GameMode, false, false, ExtraCommands(hud));
    }

    /// <summary>XIVLauncher adds its own to them. It does not allow all DLLs, because it needs some itself.</summary>
    private string DllOverrides(IReadOnlyDictionary<string, string> player)
    {
        if (!player.TryGetValue("WINEDLLOVERRIDES", out var own))
            return settings.DllOverrides;

        if (WineSettings.WineDLLOverrideIsValid(own))
            return own.TrimEnd(';');

        Log.Warning("The player's WINEDLLOVERRIDES cannot be used");
        return settings.DllOverrides;
    }

    /// <summary>The overlay is MangoHud, with the player's settings for it in XIVLauncher if there are any. DXVK's own is never on.</summary>
    private (RBHudType Type, string Text) Hud()
    {
        if (!options.Overlay)
            return (RBHudType.None, "0");

        return settings.Hud switch
        {
            RBHudType.MHCustomFile when settings.MangoHudFile is { } file && File.Exists(file) => (RBHudType.MHCustomFile, file),
            RBHudType.MHCustomString => (RBHudType.MHCustomString, settings.MangoHudText),
            RBHudType.MHFull => (RBHudType.MHFull, "full"),
            _ => (RBHudType.MHDefault, ""),
        };
    }

    private List<ExtraCommand>? ExtraCommands(RBHudType hud)
    {
        var commands = new List<ExtraCommand>();
        var mangoApp = false;

        if (settings.Gamescope && FindProgram("gamescope") is not null)
        {
            mangoApp = settings.GamescopeArguments.Contains("--mangoapp", StringComparison.Ordinal);
            commands.Add(new ExtraCommand("gamescope", (settings.GamescopeArguments + " --").Trim()));
        }

        if (hud != RBHudType.None && !mangoApp)
        {
            if (FindProgram("mangohud") is not null)
                commands.Add(new ExtraCommand("mangohud", settings.MangoHudArguments));
            else
                Log.Warning("The overlay is on, but MangoHud is not installed");
        }

        return commands.Count == 0 ? null : commands;
    }

    private static string? FindProgram(string name) =>
        (Environment.GetEnvironmentVariable("PATH") ?? "").Split(':').Where(Path.IsPathFullyQualified).Select(folder => Path.Combine(folder, name)).FirstOrDefault(File.Exists);

    /// <summary>
    /// What Wine reports. Proton's own log is never turned on, because it begins with the game's arguments, and so with the session id.
    /// If the player asked for it, Wine reports the same to our log, where the secrets are left out.
    /// </summary>
    private string DebugVars()
    {
        const string likeProton = "+timestamp,+pid,+tid,+seh,+unwind,+threadname,+debugstr,+loaddll,+mscoree";

        return Environment.GetEnvironmentVariable("PROTON_LOG") switch
        {
            null or "" => settings.ProtonLogging && settings.ProtonLoggingVerbose ? likeProton : settings.DebugVars,
            "0" => settings.DebugVars,
            "1" => likeProton,
            var more => $"{likeProton},{more}",
        };
    }

    /// <summary>The fixes and additional arguments of XIVLauncher, then the player's and the launcher's own variables.</summary>
    private void SetEnvironment(IReadOnlyDictionary<string, string> environment, IReadOnlyDictionary<string, string> player)
    {
        if (settings.FixLocale && FindCLocale() is { } locale)
        {
            Environment.SetEnvironmentVariable("LC_ALL", locale);
            Environment.SetEnvironmentVariable("LC_CTYPE", locale);
        }

        if (settings.FixLdPreload && Environment.GetEnvironmentVariable("LD_PRELOAD") is { } preload)
        {
            Environment.SetEnvironmentVariable("LD_PRELOAD",
                string.Join(':', preload.Split(':', StringSplitOptions.RemoveEmptyEntries).Where(library => !library.Contains("gameoverlayrenderer.so", StringComparison.Ordinal))));
        }

        if (settings.FixInputMethod)
            Environment.SetEnvironmentVariable("XMODIFIERS", "@im=null");

        if (settings.FixError127)
            Environment.SetEnvironmentVariable("DOTNET_SYSTEM_GLOBALIZATION_USENLS", "true");

        if (settings.WithoutTimeZone)
            Environment.SetEnvironmentVariable("TZ", "");

        foreach (var variable in AdditionalArguments().Environment.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries))
        {
            var parts = variable.Split('=', 2);

            if (parts.Length < 2 || parts[0].TrimEnd('+').Length == 0)
                continue;

            // "NAME+=text" adds to what is there.
            var name = parts[0].TrimEnd('+');
            Environment.SetEnvironmentVariable(name, parts[0].EndsWith('+') ? Environment.GetEnvironmentVariable(name) + parts[1] : parts[1]);
        }

        // Some are read before the prefix is used, as PROTONPREFIX and PROTON_LOG. SetPlayerEnvironment does the rest.
        foreach (var (name, value) in player.Where(variable => !Reserved.Contains(variable.Key)))
            Environment.SetEnvironmentVariable(name, value);

        foreach (var (name, value) in environment)
        {
            if (!IsForProfiler(name))
                Environment.SetEnvironmentVariable(name, value);
        }
    }

    /// <summary>
    /// What the player cannot set, as in the launcher's variables.rs: where the prefix, Proton and the game are, and what would have Proton write
    /// the game's arguments to a file, and so the session id.
    /// </summary>
    private static readonly HashSet<string> Reserved =
    [
        "WINEPREFIX", "PROTONPATH", "PROTON_VERB", "PROTON_DUMP_DEBUG_COMMANDS", "STORE", "STEAM_COMPAT_DATA_PATH", "STEAM_COMPAT_CLIENT_INSTALL_PATH",
        "STEAM_COMPAT_INSTALL_PATH", "STEAM_COMPAT_MOUNTS", "PROTON_LOG_DIR",
    ];

    /// <summary>
    /// XIVLauncher gives its own variables to each program, for example DXVK_FRAME_RATE and PROTON_USE_NTSYNC, which would win. Those among them
    /// that are the player's do so here. PROTON_LOG is not: see <see cref="DebugVars"/>.
    /// </summary>
    private static void SetPlayerEnvironment(CompatibilityTools tools, IReadOnlyDictionary<string, string> environment, IReadOnlyDictionary<string, string> player)
    {
        foreach (var (name, value) in player)
        {
            if (!Reserved.Contains(name) && !environment.ContainsKey(name) && name is not ("WINEDLLOVERRIDES" or "PROTON_LOG" or "LD_PRELOAD"))
                tools.Settings.EnvVars[name] = value;
        }

        if (player.Count > 0)
            Log.Information("The player's variables: {Names:l}", string.Join(", ", player.Keys));
    }

    /// <summary>Has .NET write down what it compiles.</summary>
    private static bool IsForProfiler(string name) => name == "DOTNET_EnableEventPipe" || name.StartsWith("DOTNET_EventPipe", StringComparison.Ordinal);

    private static void ClearEnvironment(CompatibilityTools tools, IReadOnlyDictionary<string, string> player)
    {
        // See DebugVars. With a value, Proton also does not look for one in its own settings.
        Environment.SetEnvironmentVariable("PROTON_LOG", "0");

        // XIVLauncher sets these itself for each program, and fails if they are there already.
        foreach (var name in tools.Settings.EnvVars.Keys.Concat(["WINEDLLOVERRIDES", "STEAM_COMPAT_DATA_PATH", "STEAM_COMPAT_CLIENT_INSTALL_PATH"]))
        {
            if (Environment.GetEnvironmentVariable(name) is null)
                continue;

            if (!player.ContainsKey(name))
                Log.Information("The variable {Name:l} is set by XIVLauncher's settings", name);

            Environment.SetEnvironmentVariable(name, null);
        }
    }

    /// <summary>XIVLauncher's "Additional Arguments": VAR=value %command% key=value. Without %command%, a leading dash decides which it is.</summary>
    private (string Environment, string Game) AdditionalArguments()
    {
        var parts = settings.AdditionalArguments.Split("%command%", 2);

        if (parts.Length == 2)
            return (parts[0], parts[1]);

        return parts[0].StartsWith('-') ? ("", parts[0]) : (parts[0], "");
    }

    /// <summary>The name of the locale C with UTF-8, which differs between distributions.</summary>
    private static string? FindCLocale()
    {
        try
        {
            using var process = Process.Start(new ProcessStartInfo("locale", "-a") { RedirectStandardOutput = true, RedirectStandardError = true });
            return process?.StandardOutput.ReadToEnd().Split('\n').FirstOrDefault(name =>
                name.StartsWith("C.", StringComparison.OrdinalIgnoreCase) && name.Contains("utf", StringComparison.OrdinalIgnoreCase));
        }
        catch (Win32Exception)
        {
            return null;
        }
    }

    private async Task PrepareProton(CompatibilityTools tools)
    {
        try
        {
            await tools.EnsureTool(http, settings.Folder("temp"));
            tools.SetWineD3DVulkan(settings.WineD3DVulkan);
            tools.SetHideWineExports(settings.HideWineExports);
        }
        catch (Exception ex) when (ex is not HttpRequestException)
        {
            throw new SessionException("start_failed", "Proton could not be prepared", ex);
        }
    }

    private void StartApps(CompatibilityTools tools)
    {
        foreach (var (path, arguments, wineD3D) in settings.Apps)
        {
            Log.Information("Starting {Name:l} in the prefix", Path.GetFileName(path));
            tools.RunInPrefix($"\"{path}\"{arguments}", wineD3D: wineD3D);
        }
    }

    private UnixDiscordRpcRunner? StartDiscordBridge()
    {
        if (!settings.DiscordBridge)
            return null;

        try
        {
            var bridge = new UnixDiscordRpcRunner(settings.DiscordBridgePort);
            bridge.StartRpcBridge();
            return bridge;
        }
        catch (Exception ex)
        {
            // XIVLauncher does not start the game then. It is only the status in Discord.
            Log.Warning(ex, "The bridge to Discord did not start");
            return null;
        }
    }

    private string GameArguments(CompatibilityTools tools)
    {
        var path = tools.UnixToWinePath(settings.GameConfigPath.FullName);

        if (string.IsNullOrWhiteSpace(path))
            throw new SessionException("start_failed", "Proton does not start programs");

        // Square Enix has its own way of writing spaces in encrypted arguments. Quotes are only for the others.
        return (AdditionalArguments().Game + (settings.EncryptArguments ? $" UserPath={path}" : $" UserPath=\"{path}\"")).Trim();
    }

    private Process? Launch(IGameRunner runner, string gameArguments)
    {
        try
        {
            return launcher.LaunchGame(new QuietRunner(runner), options.UniqueId, options.Region, options.MaxExpansion, options.Steam, gameArguments,
                settings.GamePath, settings.Language, settings.EncryptArguments, settings.DpiAwareness);
        }
        catch (Exception ex) when (ex is not (DalamudRunnerException or BinaryNotPresentException))
        {
            throw new SessionException("start_failed", "The game could not be started", ex);
        }
    }

    /// <summary>
    /// The process id of the game itself, and the time since it appeared. Without Dalamud, <paramref name="process"/> is Proton or umu-run, which can download for a long time before the game appears.
    /// </summary>
    private static async Task<(int Pid, Stopwatch Clock)> FindGame(Process? process, HashSet<int> before, bool throughDalamud)
    {
        for (var tries = 0; ; tries++)
        {
            if (NewGame(before) is { } first)
            {
                var clock = Stopwatch.StartNew();
                // Without Dalamud, the first process of the game starts a second one and ends at once.
                await Task.Delay(1500);
                return (NewGame(before) ?? first, clock);
            }

            if (throughDalamud ? tries > 150 : process is null || process.HasExited)
            {
                var code = !throughDalamud && process is not null ? $" (code {process.ExitCode})" : "";
                throw new SessionException("start_failed", "The game did not appear" + code);
            }

            await Task.Delay(200);
        }
    }

    private static int? NewGame(HashSet<int> before)
    {
        var found = GameFiles.Running(withLauncher: false);
        found.ExceptWith(before);
        return found.Count > 0 ? found.Max() : null;
    }

    /// <summary>
    /// CachyOS' game-performance, for as long as this process of the game lives, even if we end before it.
    /// It must not start the game itself: systemd-inhibit shows the whole command to every program, and so the session id.
    /// With Dalamud, it would also only see the injector.
    /// </summary>
    private void HoldPerformance(int pid)
    {
        if (!options.GamePerformance)
            return;

        try
        {
            var process = Process.Start(new ProcessStartInfo("game-performance", ["tail", $"--pid={pid}", "-f", "/dev/null"]) { RedirectStandardError = true })!;
            process.ErrorDataReceived += (_, line) =>
            {
                if (!string.IsNullOrWhiteSpace(line.Data))
                    Log.Warning("game-performance: {Line:l}", line.Data);
            };
            process.BeginErrorReadLine();
            Log.Information("game-performance is on for process {Pid}", pid);
        }
        catch (Win32Exception ex)
        {
            Log.Warning(ex, "game-performance could not be started");
        }
    }

    private AddonManager StartAddons(int pid)
    {
        var manager = new AddonManager();

        try
        {
            manager.RunAddons(pid, settings.Addons);
        }
        catch (Exception ex)
        {
            Log.Warning(ex, "Could not start a program that belongs to the game");
        }

        return manager;
    }

    /// <summary>
    /// Waits for the game, and then a moment for Proton, which knows how the game ended.
    /// Its code is only known if Proton stays until the end. Otherwise, and with Dalamud, whose injector starts the game apart from us, it is 0.
    /// </summary>
    private async Task<(int Code, long Seconds)> WaitForEnd(Process? process, int pid, HashSet<int> before, Stopwatch clock)
    {
        var parent = process is not null && process.Id != pid ? process : null;
        var seen = clock.Elapsed;

        while (true)
        {
            if (IsAlive(pid))
            {
                seen = clock.Elapsed;

                if (parent?.HasExited == true)
                    parent = null;
            }
            else if (NewGame(before) is { } other)
            {
                Log.Information("The game goes on as process {Pid}", other);
                pid = other;
                HoldPerformance(pid);
            }
            else if (clock.Elapsed - seen > TimeSpan.FromSeconds(3))
            {
                break;
            }

            await Task.Delay(500);
        }

        for (var i = 0; i < 40 && parent?.HasExited == false; i++)
            await Task.Delay(250);

        if (parent?.HasExited == true)
            return (parent.ExitCode, (long)seen.TotalSeconds);

        Log.Information("How the game ended is not known");
        return (0, (long)seen.TotalSeconds);
    }

    /// <summary>A process that has ended but is not collected yet has no command line.</summary>
    private static bool IsAlive(int pid)
    {
        try
        {
            return File.ReadAllText($"/proc/{pid}/cmdline").Length > 0;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return false;
        }
    }

    /// <summary>Keeps the game's arguments, which hold the session id, out of the log.</summary>
    private sealed class QuietRunner(IGameRunner runner) : IGameRunner
    {
        public Process? Start(string path, string workingDirectory, string arguments, IDictionary<string, string> environment, DpiAwareness dpiAwareness)
        {
            Secrets.Add(arguments);
            return runner.Start(path, workingDirectory, arguments, environment, dpiAwareness);
        }
    }
}
