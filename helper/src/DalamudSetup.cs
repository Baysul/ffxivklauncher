using System.Net;
using System.Net.Http;
using System.Reflection;
using System.Text.Json;

using Serilog;

using XIVLauncher.Common;
using XIVLauncher.Common.Dalamud;
using XIVLauncher.Common.Game;
using XIVLauncher.Common.Http.HappyEyeballs;
using XIVLauncher.Common.PlatformAbstractions;
using XIVLauncher.Common.Util;

namespace Ffxivk.Session;

/// <summary>Brings Dalamud up to date in XIVLauncher's folder. It starts early and works beside the login, as in XIVLauncher.</summary>
public sealed class DalamudSetup : IDalamudLoadingOverlay
{
    private const string InjectorName = "Dalamud.Injector.exe";

    private readonly Settings settings;
    private readonly Speed speed = new();
    private long downloaded, size;
    private volatile bool downloading;

    public DalamudUpdater Updater { get; }

    public DalamudSetup(Settings settings, HttpClient http)
    {
        this.settings = settings;

        FileInfo? own = null;

        if (settings.DalamudManualPath is { } folder && File.Exists(Path.Combine(folder.FullName, InjectorName)))
            own = new FileInfo(Path.Combine(folder.FullName, InjectorName));

        Updater = new DalamudUpdater(http, settings.Folder("dalamud"), settings.Folder("runtime"), settings.Folder("dalamudAssets"), null, null)
        {
            Overlay = this,
            RunnerOverride = own,
        };
        Updater.Run(settings.DalamudBetaKind, settings.DalamudBetaKey);
    }

    /// <summary>
    /// Waits for the end of the update. False if this Dalamud is not for the installed version of the game: then the game starts without it.
    /// </summary>
    public async Task<bool> Wait()
    {
        using (new ProgressTimer(() =>
               {
                   if (downloading)
                       Output.Progress(Interlocked.Read(ref downloaded), Interlocked.Read(ref size), speed.Add(Interlocked.Read(ref downloaded)), 1, 1);
               }))
        {
            while (Updater.State is DalamudUpdater.DownloadState.Unknown or DalamudUpdater.DownloadState.Running)
                await Task.Delay(50, Stop.Token);
        }

        if (Updater.State != DalamudUpdater.DownloadState.Done)
            throw new SessionException("dalamud_failed", "Dalamud could not be brought up to date", Updater.EnsurementException);

        if (!Updater.Runner.Exists)
            throw new SessionException("dalamud_failed", "Dalamud's injector is missing");

        var ready = Updater.ReCheckVersion(settings.GamePath) == true;

        if (!ready)
            Log.Warning("Dalamud is not ready for this version of the game. The game starts without it");

        return ready;
    }

    void IDalamudLoadingOverlay.SetStep(IDalamudLoadingOverlay.DalamudUpdateStep step)
    {
        Log.Information("Dalamud: {Step}", step);
        downloading = false;
    }

    void IDalamudLoadingOverlay.SetVisible()
    {
    }

    void IDalamudLoadingOverlay.SetInvisible()
    {
    }

    void IDalamudLoadingOverlay.ReportProgress(long? size, long downloaded, double? progress)
    {
        Interlocked.Exchange(ref this.size, size ?? 0);
        Interlocked.Exchange(ref this.downloaded, downloaded);
        downloading = downloaded > 0;
    }

    /// <summary>A client like XIVLauncher.Core's Program.HttpClient. It sends no User-Agent.</summary>
    public static HttpClient CreateHttpClient() => new(new SocketsHttpHandler
    {
        UseCookies = false,
        ConnectCallback = new HappyEyeballsCallback().ConnectCallback,
        AutomaticDecompression = DecompressionMethods.All,
        AllowAutoRedirect = true,
        MaxAutomaticRedirections = 4,
    });

    /// <summary>
    /// XIVLauncher.Core's Troubleshooting.GetTroubleshootingJson. Dalamud writes it to its log, and reads from it whether the game's files are changed.
    /// </summary>
    public static async Task<string> Troubleshooting(Settings settings, HttpClient http)
    {
        var game = settings.GamePath;
        var versions = Enum.GetValues<Repository>().Where(repository => repository != Repository.Boot).ToDictionary(repository => repository, repository => repository.GetVer(game));

        return Newtonsoft.Json.JsonConvert.SerializeObject(new
        {
            When = DateTime.Now,
            IsAutoLogin = false,
            IsUidCache = false,
            settings.DalamudEnabled,
            settings.DalamudLoadMethod,
            DalamudInjectionDelay = (decimal)settings.DalamudLoadDelay,
            SteamIntegration = false,
            settings.EncryptArguments,
            LauncherVersion = typeof(DalamudSetup).Assembly.GetCustomAttributes<AssemblyMetadataAttribute>().FirstOrDefault(data => data.Key == "XivLauncherVersion")?.Value ?? "",
            LauncherHash = "<unavailable>",
            Official = false,
            settings.DpiAwareness,
            Platform = PlatformHelpers.GetPlatform(),
            ObservedGameVersion = versions[Repository.Ffxiv],
            ObservedEx1Version = versions[Repository.Ex1],
            ObservedEx2Version = versions[Repository.Ex2],
            ObservedEx3Version = versions[Repository.Ex3],
            ObservedEx4Version = versions[Repository.Ex4],
            ObservedEx5Version = versions[Repository.Ex5],
            BckMatch = versions.All(version => version.Key.GetVer(game, true) == version.Value),
            IndexIntegrity = await CheckIndexes(game, http),
        });
    }

    private enum IndexIntegrity
    {
        Failed,
        Exception,
        NoGame,
        ReferenceNotFound,
        ReferenceFetchFailure,
        Success,
    }

    private static async Task<IndexIntegrity> CheckIndexes(DirectoryInfo game, HttpClient http)
    {
        using var limit = CancellationTokenSource.CreateLinkedTokenSource(Stop.Token);
        limit.CancelAfter(TimeSpan.FromSeconds(15));

        try
        {
            var (result, _, _) = await IntegrityCheck.CompareIntegrityAsync(http, null, game, true, limit.Token);
            limit.Token.ThrowIfCancellationRequested();
            Log.Information("The game's index files: {Result}", result);

            return result switch
            {
                IntegrityCheck.CompareResult.Valid => IndexIntegrity.Success,
                IntegrityCheck.CompareResult.Invalid => IndexIntegrity.Failed,
                IntegrityCheck.CompareResult.ReferenceNotFound => IndexIntegrity.ReferenceNotFound,
                _ => IndexIntegrity.ReferenceFetchFailure,
            };
        }
        catch (JsonException)
        {
            // The answer is not JSON for a version that is not known there yet.
            return IndexIntegrity.ReferenceNotFound;
        }
        catch (Exception ex) when (ex is HttpRequestException or HttpIOException or OperationCanceledException)
        {
            Stop.Token.ThrowIfCancellationRequested();
            return IndexIntegrity.ReferenceFetchFailure;
        }
        catch (Exception ex)
        {
            Log.Warning(ex, "Could not check the game's index files");
            return IndexIntegrity.Exception;
        }
    }
}
