using System.Diagnostics;
using System.Net.Http;

using Serilog;

using XIVLauncher.Common;
using XIVLauncher.Common.Game;
using XIVLauncher.Common.Game.Exceptions;
using XIVLauncher.Common.Game.Patch;
using XIVLauncher.Common.Patching.IndexedZiPatch;

namespace Ffxivk.Session;

/// <summary>
/// XIVLauncher's MainPage.RepairGame: compares every file of the game with a list from XIVLauncher's developers, and downloads the parts that are
/// wrong from Square Enix's server. Unlike there, files that do not belong to the game stay where they are, see <see cref="PutBack"/>.
/// </summary>
internal sealed class Repair(Settings settings, HttpClient http)
{
    /// <summary>Returns how many files were damaged. The login has to ask for the patches from the first version on.</summary>
    /// <param name="login">With the patches.</param>
    /// <param name="maxExpansion">The expansions that the account has. Only their files are checked.</param>
    public async Task<int> Run(Launcher.LoginResult login, int maxExpansion)
    {
        Output.Step("repair_check", true);

        // It reads more than 100 GB with all processors. Other programs come first.
        using (var self = Process.GetCurrentProcess())
            self.PriorityClass = ProcessPriorityClass.Idle;

        // Its lists of files go there, as in XIVLauncher.
        Paths.OverrideRoamingPath(settings.Storage.FullName);

        using var folder = Patching.Lock(settings);
        using var verifier = new PatchVerifier(http, settings.GamePath, settings.PatchPath, login, TimeSpan.FromMilliseconds(100), maxExpansion, false);

        try
        {
            await using var stop = Stop.Token.Register(() => _ = verifier.Cancel());
            var step = "repair_check";

            using (new ProgressTimer(() =>
                   {
                       var now = verifier.CurrentMetaInstallState == IndexedZiPatchInstaller.InstallTaskState.NotStarted ? "repair_check" : "repair_fix";

                       if (step != now)
                           Output.Step(step = now, true);

                       var parts = Math.Max(verifier.PatchSetCount, 1);
                       Output.Progress(verifier.Progress, verifier.Total, verifier.Speed, Math.Min(verifier.PatchSetIndex + 1, parts), parts);
                   }))
            {
                verifier.Start();
                await verifier.WaitForCompletion();
            }
        }
        finally
        {
            PutBack(verifier.MovedFileToDir);
        }

        Stop.Token.ThrowIfCancellationRequested();

        if (verifier.State == PatchVerifier.VerifyState.Done)
            return verifier.NumBrokenFiles;

        throw verifier.LastException switch
        {
            NoVersionReferenceException ex => new SessionException("repair_unsupported", "There is no list of files for this version of the game yet", ex),
            { } ex when Errors.Of(ex) is { Code: not "internal" } known => new SessionException(known.Code, known.Message, ex),
            var ex => new SessionException("repair_failed", "The repair did not finish", ex),
        };
    }

    /// <summary>
    /// PatchVerifier moves everything that is not in its lists out of the folder "game". That is ffxivk, ReShade with its effects, and the libraries
    /// of AMD and others: the player put them there and would miss them. So they go back to their places.
    /// </summary>
    private static void PutBack(string? moved)
    {
        // <game>/repair_recycler/<date>
        if (moved is null || !Directory.Exists(moved) || Path.GetDirectoryName(moved) is not { } recycler || Path.GetDirectoryName(recycler) is not { } game)
            return;

        try
        {
            Merge(new DirectoryInfo(moved), game);

            if (!Directory.EnumerateFileSystemEntries(recycler).Any())
                Directory.Delete(recycler);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            // Nothing is lost: they are in the folder that the log names.
            Log.Error(ex, "Files that do not belong to the game are now in {Folder:l}", moved);
        }
    }

    private static void Merge(DirectoryInfo from, string to)
    {
        foreach (var entry in from.EnumerateFileSystemInfos().ToList())
        {
            var place = Path.Combine(to, entry.Name);

            if (entry is DirectoryInfo { LinkTarget: null } folder && Directory.Exists(place))
                Merge(folder, place);
            else if (Path.Exists(place))
                Log.Warning("{Name:l} stays in {Folder:l}, because there is a new one", entry.Name, from.FullName);
            else if (entry is DirectoryInfo)
                Directory.Move(entry.FullName, place);
            else
                File.Move(entry.FullName, place);
        }

        if (!from.EnumerateFileSystemInfos().Any())
            from.Delete();
    }
}
