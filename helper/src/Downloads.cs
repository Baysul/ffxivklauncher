using System.ComponentModel;
using System.Diagnostics;
using System.Security.Cryptography;
using System.Text;

using Serilog;

using XIVLauncher.Aria;
using XIVLauncher.Common.Game.Patch.Acquisition;
using XIVLauncher.Common.Game.Patch.Acquisition.Aria;
using XIVLauncher.Common.Patching.ZiPatch;
using XIVLauncher.Common.Patching.ZiPatch.Chunk;
using XIVLauncher.Common.Patching.ZiPatch.Util;
using XIVLauncher.Common.Util;

namespace Ffxivk.Session;

/// <summary>
/// XIVLauncher's AriaPatchAcquisition, with three differences: aria2c does not get the secret that controls it as an argument, which every
/// user of the computer could read. It ends when this program ends. And <paramref name="accept"/> can refuse a file before it is installed.
/// </summary>
internal sealed class Downloads(string folder, Func<FileInfo, bool> accept) : IPatchAcquisition, IDisposable
{
    private Process? program;
    private AriaManager? manager;

    public async Task StartIfNeededAsync(long speedLimitBps)
    {
        var secret = RandomNumberGenerator.GetHexString(32);
        var port = PlatformHelpers.GetAvailablePort();

        // aria2c only reads a real file, not a pipe. Only the player can open this one, and it is deleted as soon as aria2c answers.
        await using var options = new FileStream(Path.Combine(folder, "aria2.conf"), new FileStreamOptions
        {
            Mode = FileMode.Create,
            Access = FileAccess.Write,
            Share = FileShare.ReadWrite | FileShare.Delete,
            Options = FileOptions.DeleteOnClose,
            UnixCreateMode = UnixFileMode.UserRead | UnixFileMode.UserWrite,
        });
        options.Write(Encoding.ASCII.GetBytes($"rpc-secret={secret}\n"));
        options.Flush();

        var start = new ProcessStartInfo("aria2c",
        [
            $"--conf-path={options.Name}", "--enable-rpc", $"--rpc-listen-port={port}", $"--stop-with-process={Environment.ProcessId}",
            $"--log={Path.Combine(folder, "aria2.log")}", "--log-level=notice", $"--max-overall-download-limit={speedLimitBps}",
            "--max-connection-per-server=8", "--auto-file-renaming=false", "--allow-overwrite=true", "--follow-torrent=false", "--follow-metalink=false",
        ]);

        try
        {
            program = Process.Start(start);
        }
        catch (Win32Exception ex)
        {
            throw new SessionException("patch_failed", "aria2c could not be started. It is needed for downloads", ex);
        }

        manager = new AriaManager(secret, $"http://localhost:{port}/jsonrpc");

        for (var tries = 0; tries < 25 && program?.HasExited == false; tries++)
        {
            await Task.Delay(200);

            try
            {
                await manager.GetVersion();
                return;
            }
            catch (Exception ex)
            {
                Log.Debug(ex, "aria2c does not answer yet");
            }
        }

        throw new SessionException("patch_failed", "aria2c did not start. It is needed for downloads");
    }

    public PatchAcquisitionTask MakeTask(string url, FileInfo outFile) =>
        new Download(new AriaPatchAcquisitionTask(Manager, url, outFile), () => accept(outFile));

    public async Task SetGlobalSpeedLimitAsync(long speedLimitBps) =>
        await Manager.ChangeGlobalOption(new XIVLauncher.Aria.Attributes.AriaOption { MaxOverallDownloadLimit = speedLimitBps.ToString() });

    private AriaManager Manager => manager ?? throw new InvalidOperationException("aria2c was not started");

    public void Dispose()
    {
        if (program is null or { HasExited: true })
            return;

        try
        {
            if (manager is not null)
                Task.Run(() => manager.Shutdown()).Wait(TimeSpan.FromSeconds(1));
        }
        catch (AggregateException ex)
        {
            Log.Warning(ex.InnerException, "aria2c could not be asked to stop");
        }

        if (!program.WaitForExit(1000))
            program.Kill();
    }

    /// <summary>A download that also fails if the file is not accepted.</summary>
    private sealed class Download : PatchAcquisitionTask
    {
        private readonly PatchAcquisitionTask task;

        public Download(PatchAcquisitionTask task, Func<bool> accept)
        {
            this.task = task;
            task.ProgressChanged += (_, progress) => OnProgressChanged(progress);
            task.Complete += (_, result) => OnComplete(result == AcquisitionResult.Success && !accept() ? AcquisitionResult.Error : result);
        }

        public override Task StartAsync() => task.StartAsync();

        public override Task CancelAsync() => task.CancelAsync();
    }
}

/// <summary>
/// Boot patches and their list come over plain HTTP, without a hash, and the server has no HTTPS for them. So anybody between the player and the
/// server can change them. This makes sure that they can only change files in the folder "boot", whose programs are never run from here.
/// </summary>
internal static class BootPatch
{
    public static bool IsHarmless(FileInfo file, string bootFolder)
    {
        try
        {
            using var patch = new ZiPatchFile(file.OpenRead());

            foreach (var chunk in patch.GetChunks())
            {
                var target = Path.GetFullPath(Target(chunk, bootFolder));

                if (target != bootFolder && !target.StartsWith(bootFolder + "/", StringComparison.Ordinal))
                {
                    Log.Error("The patch {Name:l} wants to change a file outside the folder boot", file.Name);
                    return false;
                }
            }

            return true;
        }
        catch (Exception ex)
        {
            Log.Error(ex, "The patch {Name:l} cannot be read", file.Name);
            return false;
        }
    }

    /// <summary>What a part of a patch writes to, put together exactly as in its ApplyChunk. Some of these classes are not public.</summary>
    private static string Target(ZiPatchChunk chunk, string folder) => chunk switch
    {
        AddDirectoryChunk add => folder + add.DirName,
        DeleteDirectoryChunk delete => folder + delete.DirName,
        _ => chunk.GetType().GetProperty("TargetFile")?.GetValue(chunk) is SqexFile file ? $"{folder}/{file.RelativePath}" : folder,
    };
}
