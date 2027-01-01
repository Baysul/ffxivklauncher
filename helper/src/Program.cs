using System.Net.Http;
using System.Net.Http.Json;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.Json.Serialization;

using Serilog;

using XIVLauncher.Common;
using XIVLauncher.Common.Game;
using XIVLauncher.Common.Game.Exceptions;
using XIVLauncher.Common.Game.Patch.PatchList;
using XIVLauncher.Common.PlatformAbstractions;
using XIVLauncher.Common.Unix;

namespace Ffxivk.Session;

/// <summary>A line from the launcher.</summary>
internal sealed record Command
{
    [JsonPropertyName("cmd")] public string? Name { get; init; }
    [JsonPropertyName("storage")] public string? Storage { get; init; }
    [JsonPropertyName("game_dir")] public string? GameDir { get; init; }
    [JsonPropertyName("log")] public string? Log { get; init; }
    [JsonPropertyName("id")] public string? Id { get; init; }
    [JsonPropertyName("password")] public string? Password { get; init; }
    [JsonPropertyName("otp")] public string? Otp { get; init; }
    [JsonPropertyName("steam")] public bool Steam { get; init; }
    [JsonPropertyName("proton")] public string? Proton { get; init; }
    [JsonPropertyName("overlay")] public bool Overlay { get; init; }
    [JsonPropertyName("game_performance")] public bool GamePerformance { get; init; }
    [JsonPropertyName("dalamud")] public bool Dalamud { get; init; }
    [JsonPropertyName("env")] public Dictionary<string, string>? Environment { get; init; }
    [JsonPropertyName("player_env")] public Dictionary<string, string>? PlayerEnvironment { get; init; }

    /// <summary>Null if it is not a command. The reason is not passed on, because it could quote the password.</summary>
    public static Command? Read(string line)
    {
        try
        {
            return JsonSerializer.Deserialize<Command>(line);
        }
        catch (JsonException)
        {
            return null;
        }
    }

    // A record would print the password.
    public override string ToString() => "Command";
}

internal static class Program
{
    private static readonly List<PosixSignalRegistration> Signals = [];

    /// <summary>The launcher's answer to the event "ready": the environment for the game.</summary>
    private static readonly TaskCompletionSource<GameEnvironment> Confirmed = new(TaskCreationOptions.RunContinuationsAsynchronously);

    private static async Task<int> Main()
    {
        if (Output.Open() is not { } input)
            return 1;

        // .NET looks for programs in the current folder before it looks in PATH. That can be any folder, also one with downloads.
        Environment.CurrentDirectory = "/";

        try
        {
            // A signal is like the end of the launcher: before the start of the game it stops us, afterwards the game goes on.
            foreach (var signal in new[] { PosixSignal.SIGTERM, PosixSignal.SIGINT, PosixSignal.SIGHUP })
            {
                Signals.Add(PosixSignalRegistration.Create(signal, context =>
                {
                    context.Cancel = true;
                    Stop.Request($"signal {context.Signal}");
                }));
            }

            await Obey(input);
        }
        catch (Exception ex)
        {
            var (code, message) = Errors.Of(ex);

            if (code != "cancelled")
                Log.Error(ex, "Ended by an error");

            Output.Error(code, message);
        }

        return 1;
    }

    private static async Task Obey(StreamReader input)
    {
        if (await input.ReadLineAsync().WaitAsync(Stop.Token) is not { } line)
            throw new SessionException("cancelled", "There was no command");

        var command = Command.Read(line) ?? throw new SessionException("internal", "The first line is not a valid command");

        // Before anything can be logged.
        Secrets.Add(command.Password);
        Secrets.Add(command.Otp);
        Secrets.Add(command.Id);

        if (command is not { Name: "status" or "play" or "repair", Storage.Length: > 0, GameDir.Length: > 0, Log.Length: > 0 })
            throw new SessionException("internal", "The first command is not known or lacks a folder");

        foreach (var path in new[] { command.Storage, command.GameDir, command.Log })
        {
            if (!Path.IsPathFullyQualified(path) || path.Contains('\0'))
                throw new SessionException("internal", "A path in the command is not absolute");
        }

        try
        {
            LogFile.Open(command.Log);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            throw new SessionException("internal", "The log file cannot be written", ex);
        }

        Log.Information("---------------- {Command:l}", command.Name);

        var reader = new Thread(() => Listen(input)) { IsBackground = true, Name = "commands" };
        reader.Start();

        var settings = new Settings(command.Storage, command.GameDir);

        await (command.Name switch
        {
            "status" => Status(settings),
            "repair" => RepairGame(settings, command),
            _ => Play(settings, command),
        });
    }

    private static void Listen(StreamReader input)
    {
        try
        {
            while (input.ReadLine() is { } line)
            {
                var command = Command.Read(line);

                if (command?.Name == "cancel")
                    Stop.Request("the launcher asked for it");
                else if (command?.Name == "start")
                    Confirmed.TrySetResult(new GameEnvironment(command.Environment ?? [], command.PlayerEnvironment ?? []));
                else if (line.Length > 0)
                    Log.Warning("A line that is not a command was ignored");
            }
        }
        catch (IOException)
        {
            // The same as its end.
        }

        Stop.Request("the launcher is gone");
    }

    private static async Task Status(Settings settings)
    {
        GameFiles.Check(settings.GamePath);

        bool? open = null;

        try
        {
            using var http = DalamudSetup.CreateHttpClient();
            var (launcher, _) = await CreateLauncher(settings, http, null).WaitAsync(TimeSpan.FromSeconds(10), Stop.Token);
            open = (await launcher.GetGateStatus(settings.Language).WaitAsync(TimeSpan.FromSeconds(10), Stop.Token))?.Status;
        }
        catch (Exception ex) when (!Stop.Token.IsCancellationRequested)
        {
            Log.Warning(ex, "Whether logins are open is not known");
        }

        Output.Status(Repository.Ffxiv.GetVer(settings.GamePath), Repository.Boot.GetVer(settings.GamePath), open);
    }

    /// <summary>What comes from a login, and what is still needed after it.</summary>
    private sealed record Account(Launcher Launcher, HttpClient Http, UnixSteam Steam, Patching Patching, DalamudSetup? Dalamud, Launcher.LoginResult Login);

    /// <summary>XIVLauncher's MainPage.Login and what it calls.</summary>
    private static async Task Play(Settings settings, Command command)
    {
        if (command is not { Proton.Length: > 0 })
            throw new SessionException("internal", "The command lacks Proton");

        GameFiles.Check(settings.GamePath);

        if (!File.Exists(Path.Combine(command.Proton, "proton")))
            throw new SessionException("proton_missing", "The folder for Proton does not contain Proton");

        var (launcher, http, steam, patching, dalamud, login) = await LogIn(settings, command, false);

        switch (login.State)
        {
            case Launcher.LoginState.NeedsPatchGame:
                await patching.Run(Repository.Ffxiv, login.PendingPatches, login.UniqueId ?? "");
                break;

            case Launcher.LoginState.Ok:
                break;

            default:
                throw new SessionException("internal", "The login ended in an unknown state");
        }

        await CheckGate(launcher, settings, needOpen: true);

        if (login.UniqueId is not { Length: > 0 } uniqueId || login.OauthLogin is not { } account)
            throw new SessionException("internal", "The login gave no session");

        var options = new GameOptions(command.Proton, command.Overlay, command.GamePerformance, command.Steam, uniqueId, account.Region, account.MaxExpansion);
        await new GameStart(settings, launcher, http, options) { Confirm = Confirm, Finished = () => Steam.Disconnect(steam) }.Run(dalamud);
    }

    private static async Task RepairGame(Settings settings, Command command)
    {
        GameFiles.Check(settings.GamePath, forRepair: true);
        var (_, http, steam, _, _, login) = await LogIn(settings, command, true);

        // All patches since the first version, because the parts of the files are taken out of them.
        if (login is not { State: Launcher.LoginState.NeedsPatchGame, PendingPatches.Length: > 0, OauthLogin: { } account })
            throw new SessionException("repair_failed", "The server gave no patches for the repair");

        var files = await new Repair(settings, http).Run(login, account.MaxExpansion);
        Steam.Disconnect(steam);
        Output.Repaired(files);
    }

    /// <summary>Everything from the updates of the folder "boot" to the answer of the patch server.</summary>
    /// <param name="forRepair">Ask for all patches, as if nothing was installed yet.</param>
    private static async Task<Account> LogIn(Settings settings, Command command, bool forRepair)
    {
        if (command is not { Id.Length: > 0, Password.Length: > 0 })
            throw new SessionException("internal", "The command lacks the ID or the password");

        Output.Step("boot_check", true);

        // Not disposed: Dalamud's update can still use it when this ends early, and the program ends then.
        var http = DalamudSetup.CreateHttpClient();
        var steam = new UnixSteam();
        var (launcher, cutOff) = await CreateLauncher(settings, http, steam).WaitAsync(Stop.Token);

        // The developers of XIVLauncher can stop logins until they have looked at a change of Square Enix's launcher.
        if (!string.IsNullOrEmpty(cutOff) && !EnvironmentSettings.IsNoKillswitch && SeVersion.Parse(Repository.Boot.GetVer(settings.GamePath)) > SeVersion.Parse(cutOff))
            throw new SessionException("login_changed", "XIVLauncher's developers have stopped logins, because Square Enix changed the login. A newer version is needed");

        var logFolder = Path.GetDirectoryName(command.Log) ?? "/";
        var patching = new Patching(settings, launcher, logFolder);
        var bootPatches = await CheckBoot(launcher, settings).WaitAsync(Stop.Token);

        if (bootPatches.Length > 0)
            await patching.Run(Repository.Boot, bootPatches, "");

        Output.Step("login", true);

        // It needs a while to check its files, so it starts here.
        var dalamud = command.Dalamud ? new DalamudSetup(settings, http) : null;

        await CheckGate(launcher, settings, needOpen: false);

        var freeTrial = settings.IsFreeTrial(command.Id);
        await Steam.Connect(steam, settings, command.Steam, freeTrial);

        // The only attempt. Waiting for it can be stopped, but it is never repeated.
        var login = await launcher.Login(command.Id, command.Password, command.Otp ?? "", command.Steam, false, settings.GamePath, forRepair, freeTrial, settings.Language).WaitAsync(Stop.Token);

        Secrets.Add(login.UniqueId);
        Secrets.Add(login.OauthLogin?.SessionId);

        return login.State switch
        {
            Launcher.LoginState.NoService => throw new SessionException("no_subscription", "There is no active subscription"),
            Launcher.LoginState.NoTerms => throw new SessionException("terms", "The terms of use have to be accepted"),
            // The boot patches are already done, so something else has changed the programs in boot/.
            Launcher.LoginState.NeedsPatchBoot => throw new SessionException("files_damaged", "The patch server does not accept the programs in the folder boot"),
            _ => new Account(launcher, http, steam, patching, dalamud, login),
        };
    }

    /// <summary>
    /// Waits until the launcher has put the renderer's files into the game's folder. Only now is it known which version of the game they have to fit.
    /// </summary>
    private static async Task<GameEnvironment> Confirm()
    {
        Output.Ready();
        var environment = await Confirmed.Task.WaitAsync(Stop.Token);

        if (environment.Own.Concat(environment.Player).Any(variable => variable.Key.Length == 0 || variable.Key.Contains('=') || variable.Key.Contains('\0') || variable.Value?.Contains('\0') != false))
            throw new SessionException("internal", "The command has an invalid environment variable");

        return environment;
    }

    private static async Task<PatchListEntry[]> CheckBoot(Launcher launcher, Settings settings)
    {
        try
        {
            return await launcher.CheckBootVersion(settings.GamePath);
        }
        catch (PatchListParseException)
        {
            // Something else than a list comes during maintenance.
            await CheckGate(launcher, settings, needOpen: true);
            throw;
        }
    }

    /// <summary>
    /// Before the login, the servers only have to answer, because patches can be loaded while the game is closed. Before the start, it has to be open.
    /// </summary>
    private static async Task CheckGate(Launcher launcher, Settings settings, bool needOpen)
    {
        GateStatus? gate;

        try
        {
            gate = await launcher.GetGateStatus(settings.Language).WaitAsync(Stop.Token);
        }
        catch (Exception ex) when (!Stop.Token.IsCancellationRequested)
        {
            throw new SessionException("network", "The login servers could not be reached", ex);
        }

        if (gate is null)
            throw new SessionException("network", "The login servers gave no status");

        if (needOpen && !gate.Status)
            throw new SessionException("maintenance", "There is maintenance");
    }

    private const string ClientConfigUrl = "https://kamori.goats.dev/Launcher/GetLauncherClientConfig";
    private const string FrontierFallback = "https://launcher.finalfantasyxiv.com/v740/index.html?rc_lang={0}&time={1}";

    private sealed record ClientConfig(string? FrontierUrl, string? CutOffBootver);

    /// <summary>XIVLauncher.Core's LauncherClientConfig and LauncherApp.</summary>
    private static async Task<(Launcher Launcher, string? CutOff)> CreateLauncher(Settings settings, HttpClient http, ISteam? steam)
    {
        ClientConfig? config = null;

        try
        {
            config = await http.GetFromJsonAsync<ClientConfig>(ClientConfigUrl);
        }
        catch (Exception ex) when (ex is HttpRequestException or HttpIOException or JsonException or TaskCanceledException or NotSupportedException)
        {
            Log.Warning(ex, "Could not load XIVLauncher's configuration");
        }

        return (new Launcher(steam, new NoCache(), config?.FrontierUrl ?? FrontierFallback, settings.AcceptLanguage), config?.CutOffBootver);
    }

    /// <summary>XIVLauncher can save session ids for a day. Here, they are never written to a file.</summary>
    private sealed class NoCache : IUniqueIdCache
    {
        public bool HasValidCache(string name) => false;

        public void Add(string name, string uid, int region, int maxExpansion)
        {
        }

        public bool TryGet(string userName, out IUniqueIdCache.CachedUid cached)
        {
            cached = default;
            return false;
        }

        public void Reset()
        {
        }
    }
}
