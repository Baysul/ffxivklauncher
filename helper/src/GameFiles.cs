using System.Text.RegularExpressions;

using XIVLauncher.Common;

namespace Ffxivk.Session;

/// <summary>What can be said about the installed game without a login.</summary>
public static partial class GameFiles
{
    public const string Program = "ffxiv_dx11.exe";

    /// <summary>The programs whose hashes the patch server wants, as in XIVLauncher's Launcher.FilesToHash.</summary>
    private static readonly string[] BootPrograms = ["ffxivboot.exe", "ffxivboot64.exe", "ffxivlauncher64.exe", "ffxivupdater64.exe"];

    /// <summary>
    /// XIVLauncher reads a missing or empty version file as the version of 2012 and would download the whole game again.
    /// Here that is an error, because the launcher only works with an installed game.
    /// A repair writes these files again, so it only needs the programs whose hashes the login wants.
    /// </summary>
    public static void Check(DirectoryInfo gamePath, bool forRepair = false)
    {
        if (!File.Exists(Path.Combine(gamePath.FullName, "game", Program)))
            throw new SessionException("game_missing", "There is no game/ffxiv_dx11.exe in the game folder");

        foreach (var name in BootPrograms)
        {
            if (!File.Exists(Path.Combine(gamePath.FullName, "boot", name)))
                throw new SessionException("files_damaged", $"boot/{name} is missing");
        }

        if (forRepair)
            return;

        foreach (var repository in Enum.GetValues<Repository>())
        {
            var file = repository.GetVerFile(gamePath);

            // An expansion gets this file with its first patch, and the copy when that update is finished. Without both, it is not installed
            // yet, or its first patch was interrupted. Then the server sends its patches again.
            if (repository >= Repository.Ex1 && !file.Exists && !repository.GetVerFile(gamePath, true).Exists)
                continue;

            if (!IsVersion(file))
                throw new SessionException("files_damaged", $"The version file {file.Name} is missing or damaged");
        }
    }

    private static bool IsVersion(FileInfo file)
    {
        try
        {
            return file is { Exists: true, Length: < 100 } && Version().IsMatch(File.ReadAllText(file.FullName));
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return false;
        }
    }

    /// <summary>
    /// Processes of the game, or also of its own launcher and updater, and of XIVLauncher, which patches the same files. XIVLauncher's check compares names without ".exe", which never match under Wine.
    /// </summary>
    public static HashSet<int> Running(bool withLauncher)
    {
        var found = new HashSet<int>();

        foreach (var folder in Directory.EnumerateDirectories("/proc"))
        {
            if (!int.TryParse(Path.GetFileName(folder), out var pid))
                continue;

            try
            {
                var arguments = File.ReadAllText(folder + "/cmdline");

                // A process that has ended but is not collected yet has no arguments.
                // The name in "comm" is cut off and can be changed by a program, the first argument is written in many ways.
                if (arguments.Length > 0 && (IsGame(File.ReadAllText(folder + "/comm").Trim(), withLauncher) || IsGame(ProgramOf(arguments), withLauncher)
                    || (withLauncher && IsXivLauncher(arguments))))
                    found.Add(pid);
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                // It has ended, or it is not ours.
            }
        }

        return found;
    }

    private static bool IsXivLauncher(string commandLine) => Path.GetFileName(commandLine.Split('\0', 2)[0]) == "XIVLauncher.Core";

    private static string ProgramOf(string commandLine)
    {
        var first = commandLine.Split('\0', 2)[0];
        var end = first.IndexOf(".exe", StringComparison.OrdinalIgnoreCase);
        return end < 0 ? "" : first[(first.LastIndexOfAny(['/', '\\', '"'], end) + 1)..(end + 4)];
    }

    private static bool IsGame(string name, bool withLauncher) =>
        name.Equals(Program, StringComparison.OrdinalIgnoreCase) || (withLauncher && Launcher().IsMatch(name));

    [GeneratedRegex(@"^\d{4}\.\d{2}\.\d{2}\.\d{4}\.\d{4}\z")]
    private static partial Regex Version();

    [GeneratedRegex(@"^ffxiv(\.exe|(boot|launcher|updater)(64)?(\.[ex]*)?)$", RegexOptions.IgnoreCase)]
    private static partial Regex Launcher();
}
