using System.Diagnostics;

using Serilog;

using XIVLauncher.Common;
using XIVLauncher.Common.PlatformAbstractions;

namespace Ffxivk.Session;

/// <summary>The connection to the running Steam client, for the ticket of Steam accounts and for the game's own use of Steam.</summary>
internal static class Steam
{
    /// <summary>
    /// As in XIVLauncher.Core's Program.Main: also other accounts get a connection if Steam runs, unless the player has turned it off.
    /// </summary>
    public static async Task Connect(ISteam steam, Settings settings, bool needed, bool freeTrial)
    {
        if (!needed && settings.IgnoreSteam)
            return;

        Exception? last = null;

        foreach (var app in freeTrial ? new[] { Constants.STEAM_FT_APP_ID, Constants.STEAM_APP_ID } : [Constants.STEAM_APP_ID, Constants.STEAM_FT_APP_ID])
        {
            try
            {
                steam.Initialize(app);

                if (!steam.IsValid)
                    continue;

                Log.Information("Connected to Steam for app {App}", app);
                Name(app.ToString());

                if (needed)
                    await WaitUntilOnline(steam);

                return;
            }
            catch (Exception ex) when (ex is not (SessionException or OperationCanceledException))
            {
                // Steam's library throws plain exceptions.
                last = ex;
                Log.Information("No connection to Steam for app {App}: {Reason:l}", app, ex.Message);
            }
        }

        Name(null);

        if (!needed)
            return;

        throw IsRunning()
            ? new SessionException("steam_wrong_account", "Steam runs, but does not let its account use the game", last)
            : new SessionException("steam_not_running", "Steam is not running", last);
    }

    private static async Task WaitUntilOnline(ISteam steam)
    {
        for (var i = 0; i < 15; i++)
        {
            if (steam.BLoggedOn)
                return;

            await Task.Delay(200, Stop.Token);
        }

        throw new SessionException("steam_not_running", "Steam is offline or not logged in");
    }

    /// <summary>
    /// The game's Steam library reads these. UnixSteam sets them past .NET, so whether the game gets them would depend on the order.
    /// </summary>
    private static void Name(string? app)
    {
        Environment.SetEnvironmentVariable("SteamAppId", app);
        Environment.SetEnvironmentVariable("SteamGameId", app);
    }

    private static bool IsRunning()
    {
        try
        {
            var file = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), ".steam", "steam.pid");
            using var process = Process.GetProcessById(int.Parse(File.ReadAllText(file)));
            return process.ProcessName.StartsWith("steam", StringComparison.Ordinal);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or FormatException or OverflowException or ArgumentException or InvalidOperationException)
        {
            return false;
        }
    }

    public static void Disconnect(ISteam steam)
    {
        try
        {
            if (steam.IsValid)
                steam.Shutdown();
        }
        catch (Exception ex)
        {
            Log.Warning(ex, "Could not end the connection to Steam");
        }
    }
}
