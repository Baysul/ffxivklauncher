using System.Text.RegularExpressions;

using Microsoft.Win32.SafeHandles;

using Serilog;

using XIVLauncher.Common;
using XIVLauncher.Common.Game;
using XIVLauncher.Common.Game.Patch;
using XIVLauncher.Common.Game.Patch.PatchList;
using XIVLauncher.Common.Util;

namespace Ffxivk.Session;

/// <summary>
/// XIVLauncher's MainPage.TryHandlePatchAsync. XIVLauncher downloads up to four patches at once and installs them in order meanwhile.
/// This never ends the program while a patch is being installed: a request to stop, or a failed download, waits for the end of that patch.
/// </summary>
internal sealed partial class Patching(Settings settings, Launcher launcher, string logFolder)
{
    /// <summary>Less free space than this after a failure means that space was the reason.</summary>
    private const long AlmostFull = 64 << 20;

    public async Task Run(Repository repository, PatchListEntry[] patches, string uniqueId)
    {
        var step = repository == Repository.Boot ? "patch_boot" : "patch_game";
        Output.Step(step, true);
        Log.Information("{Count} patches, {Bytes} bytes", patches.Length, patches.Sum(patch => patch.Length));

        using (Lock(settings))
        {
            Prepare(repository, patches);
            await Install(repository, step, patches, uniqueId);
        }

        Stop.Token.ThrowIfCancellationRequested();
    }

    /// <summary>For whoever changes the game's files: nobody else may use them meanwhile.</summary>
    public static IDisposable Lock(Settings settings)
    {
        if (GameFiles.Running(withLauncher: true).Count > 0)
            throw new SessionException("game_open", "The game or another launcher runs, so its files cannot be changed");

        // The lock is on the folder itself, so no file is written for it. It ends with the program.
        var folder = Native.open(settings.GamePath.FullName, Native.O_RDONLY | Native.O_DIRECTORY | Native.O_CLOEXEC);

        if (folder < 0)
            throw new SessionException("game_missing", "The game folder cannot be opened");

        var handle = new SafeFileHandle(folder, true);

        if (Native.flock(folder, Native.LOCK_EX | Native.LOCK_NB) != 0)
        {
            handle.Dispose();
            throw new SessionException("game_open", "The game is being patched already");
        }

        return handle;
    }

    /// <summary>
    /// Finds the reasons for failures before anything is changed. An exception in PatchManager's downloads would let it wait for ever.
    /// </summary>
    private void Prepare(Repository repository, PatchListEntry[] patches)
    {
        // The end of the address is also the place in the folder for patches.
        var kind = repository == Repository.Boot ? "boot" : "game";

        if (!patches.All(patch => Address().Match(patch.Url) is { Success: true } match && match.Groups["kind"].Value == kind))
            throw new SessionException("patch_failed", "The patch list has an address that is not one of a patch");

        try
        {
            foreach (var name in new[] { "game", "boot" })
                TryWrite(Path.Combine(settings.GamePath.FullName, name));

            foreach (var patch in patches)
            {
                var file = new FileInfo(Path.Combine(settings.PatchPath.FullName, patch.GetFilePath()));
                TryWrite(Directory.CreateDirectory(file.DirectoryName!).FullName);

                if (repository == Repository.Boot)
                {
                    // PatchManager would install a file that is there already without a download, and so without the look at it.
                    file.Delete();
                    File.Delete(file.FullName + ".aria2");
                }
                else if (file.Exists)
                {
                    file.Open(FileMode.Open, FileAccess.ReadWrite).Dispose();
                }
            }
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or IOException)
        {
            if (Free(settings.GamePath) < AlmostFull || Free(settings.PatchPath) < AlmostFull)
                throw new SessionException("no_space", "The disk is full", ex);

            throw new SessionException("patch_failed", "The game folder or the folder for patches cannot be written to", ex);
        }

        // PatchManager checks both folders by themselves. On one disk, they need the space together: the downloads, and room to install the largest.
        if (!EnvironmentSettings.IsIgnoreSpaceRequirements && SameDisk())
        {
            var needed = patches.Sum(Missing) + patches.Max(patch => patch.Length);
            var free = Free(settings.GamePath);

            if (free < needed)
                throw new SessionException("no_space", $"Not enough space: {needed} bytes needed, {free} free");
        }
    }

    private static void TryWrite(string folder)
    {
        var path = Path.Combine(folder, Guid.NewGuid().ToString());

        try
        {
            File.WriteAllBytes(path, [0]);
        }
        finally
        {
            // On a full disk, the file is there although it could not be written.
            File.Delete(path);
        }
    }

    /// <summary>http://patch-dl.ffxiv.com/game/ex1/6b936f08/D2026.08.18.0000.0000.patch</summary>
    [GeneratedRegex(@"^https?://[^/\\\s]+/((?<kind>boot|game)/(ex\d+/)?[0-9a-zA-Z]+/[0-9a-zA-Z._-]+\.patch)\z")]
    private static partial Regex Address();

    private long Missing(PatchListEntry patch)
    {
        var file = new FileInfo(Path.Combine(settings.PatchPath.FullName, patch.GetFilePath()));
        return file.Exists ? Math.Max(0, patch.Length - file.Length) : patch.Length;
    }

    private bool SameDisk()
    {
        try
        {
            // The mount with the longest path that holds the folder.
            var mounts = DriveInfo.GetDrives().Select(drive => drive.Name.TrimEnd('/') + "/").ToArray();
            string? Of(DirectoryInfo folder) => mounts.Where(mount => (folder.FullName + "/").StartsWith(mount, StringComparison.Ordinal)).MaxBy(mount => mount.Length);
            return Of(settings.GamePath) == Of(settings.PatchPath);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return false;
        }
    }

    private static long Free(DirectoryInfo folder)
    {
        try
        {
            return PlatformHelpers.GetDiskFreeSpace(folder);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return long.MaxValue;
        }
    }

    private async Task Install(Repository repository, string step, PatchListEntry[] patches, string uniqueId)
    {
        SessionException? failure = null, refused = null;

        bool Accept(FileInfo file)
        {
            if (!BootPatch.IsHarmless(file, Path.Combine(settings.GamePath.FullName, "boot")))
                refused = new SessionException("patch_failed", $"The patch {file.Name} is damaged or was tampered with");

            return refused is null;
        }

        using var installer = new PatchInstaller(settings.GamePath, settings.KeepPatches);
        using var acquisition = new Downloads(logFolder, file => repository != Repository.Boot || Accept(file));
        var manager = new PatchManager(acquisition, settings.PatchSpeedLimit, repository, patches, settings.GamePath, settings.PatchPath, installer, launcher, uniqueId);

        manager.OnFail += (patch, context) =>
        {
            Log.Error("Patch {Patch:l} failed: {Context:l}", patch.VersionId, context);

            failure = refused ?? (Free(settings.PatchPath) < AlmostFull ? new SessionException("no_space", "The disk filled up during the download")
                : context == "Download" ? new SessionException("network", $"The patch {patch.VersionId} could not be downloaded")
                : new SessionException("patch_failed", $"The downloaded patch {patch.VersionId} is damaged"));

            // Not from here: it waits for the downloads, and this is called by one.
            _ = Task.Run(manager.StartCancellation);
        };

        // XIVLauncher's installer ends the program right after this call, and nothing is being installed any more.
        installer.OnFail += () =>
        {
            acquisition.Dispose();

            if (Free(settings.GamePath) < AlmostFull)
                Output.Error("no_space", "The disk filled up while a patch was being installed");
            else
                Output.Error("patch_failed", "A patch could not be installed");
        };

        await using var stop = Stop.Token.Register(() => _ = Task.Run(manager.StartCancellation));

        var canCancel = true;

        using var timer = new ProgressTimer(() =>
        {
            // While a patch is being installed, a stop would wait for its end. When all are downloaded, one follows the other.
            var now = !manager.IsInstallerBusy && !manager.DownloadsDone;

            if (canCancel != now)
                Output.Step(step, canCancel = now);

            Report(manager);
        });

        var finished = await manager.PatchAsync(false);

        if (failure is not null)
            throw failure;

        if (!finished)
            Stop.Token.ThrowIfCancellationRequested();

        Report(manager);
    }

    private static void Report(PatchManager manager)
    {
        long done = 0, total = 0;
        double speed = 0;

        foreach (var download in manager.Downloads)
        {
            total += download.Patch.Length;

            if (download.State is PatchState.Downloaded or PatchState.IsInstalling or PatchState.Finished)
                done += download.Patch.Length;
        }

        for (var i = 0; i < PatchManager.MAX_DOWNLOADS_AT_ONCE; i++)
        {
            if (manager.Actives[i] is not { State: PatchState.IsDownloading } active)
                continue;

            done += Math.Min(manager.Progresses[i], active.Patch.Length);

            if (manager.Slots[i] == PatchManager.SlotState.InProgress)
                speed += manager.Speeds[i];
        }

        Output.Progress(done, total, (long)speed, Math.Min(manager.CurrentInstallIndex + 1, manager.Downloads.Count), manager.Downloads.Count);
    }
}
