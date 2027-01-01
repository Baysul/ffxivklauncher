using System.Text;

using Serilog;
using Serilog.Core;
using Serilog.Events;

using XIVLauncher.Common.Game.Exceptions;

namespace Ffxivk.Session;

/// <summary>
/// The log file. Every line passes <see cref="Secrets.Clean"/>, and whole pages, which XIVLauncher's code logs on some errors, are left out.
/// Its "debug" and "verbose" messages are not written: they contain the arguments of the game, details of the Steam ticket and all calls to aria2c.
/// </summary>
public sealed class LogFile : ILogEventSink
{
    private const long KeepOld = 4 << 20;
    private const long Most = 32 << 20;

    private readonly Lock gate = new();
    private readonly StreamWriter writer;
    private long written;

    private LogFile(string path)
    {
        var file = new FileInfo(path);
        file.Directory?.Create();

        if (file.Exists && file.Length > KeepOld)
            File.Move(path, path + ".old", true);

        writer = new StreamWriter(new FileStream(path, new FileStreamOptions
        {
            Mode = FileMode.Append,
            Access = FileAccess.Write,
            Share = FileShare.ReadWrite | FileShare.Delete,
            UnixCreateMode = UnixFileMode.UserRead | UnixFileMode.UserWrite,
        })) { AutoFlush = true };
    }

    public static void Open(string path)
    {
        Log.Logger = new LoggerConfiguration().MinimumLevel.Information().WriteTo.Sink(new LogFile(path)).CreateLogger();
    }

    public void Emit(LogEvent entry)
    {
        // They tell the key of the game's encrypted arguments.
        if (entry.MessageTemplate.Text.StartsWith("ArgumentBuilder::", StringComparison.Ordinal))
            return;

        var text = new StringBuilder();
        text.Append(entry.Timestamp.ToString("yyyy-MM-dd HH:mm:ss.fff")).Append(' ').Append(entry.Level switch
        {
            LogEventLevel.Error or LogEventLevel.Fatal => "ERROR ",
            LogEventLevel.Warning => "warn  ",
            _ => "      ",
        });

        foreach (var (name, value) in entry.Properties.ToArray())
        {
            if (value is ScalarValue { Value: string content } && (name is "Text" or "Doc" or "Document" or "PatchList" || content.Length > 1000))
                entry.AddOrUpdateProperty(new LogEventProperty(name, new ScalarValue($"<{content.Length} characters left out>")));
        }

        text.Append(entry.RenderMessage());

        if (entry.Exception is not null)
            text.AppendLine().Append(Describe(entry.Exception));

        Write(Secrets.Clean(text.ToString()));
    }

    private void Write(string text)
    {
        lock (gate)
        {
            if (written > Most)
                return;

            written += text.Length;

            try
            {
                writer.WriteLine(written > Most ? "The log is full. The rest is left out." : text);
            }
            catch (Exception ex) when (ex is IOException or ObjectDisposedException)
            {
                // A full disk must not stop the game.
            }
        }
    }

    /// <summary>An exception without the texts that can hold a name or what Square Enix answered.</summary>
    public static string Describe(Exception exception)
    {
        var text = new StringBuilder();

        for (var ex = exception; ex is not null; ex = ex.InnerException)
        {
            if (ex != exception)
                text.AppendLine().Append("Caused by ");

            text.Append(ex.GetType().Name);

            if (ex is not (OauthLoginException or SteamWrongAccountException))
                text.Append(": ").Append(ex.Message);

            // The way through .NET itself says nothing and is long.
            foreach (var step in (ex.StackTrace ?? "").Split('\n').Where(step => step.StartsWith("   at ", StringComparison.Ordinal) && !step.StartsWith("   at System.", StringComparison.Ordinal)))
                text.AppendLine().Append(step.TrimEnd());
        }

        return text.ToString();
    }
}

/// <summary>Takes what libraries print to the console, and the game's error output, to the log.</summary>
internal sealed class ConsoleToLog(string name) : TextWriter
{
    /// <summary>Called with each line, before it is in the log. It can be from any thread.</summary>
    public static Action<string>? Watch { get; set; }

    private readonly StringBuilder line = new();

    public override Encoding Encoding => Encoding.UTF8;

    public override void Write(char value)
    {
        lock (line)
        {
            if (value != '\n')
            {
                line.Append(value);
                return;
            }

            var text = line.ToString().TrimEnd('\r');
            line.Clear();

            // Before it is cut, because a piece of a secret is harder to find.
            text = Secrets.Clean(text);

            Watch?.Invoke(text);

            if (text.Length > 0)
                Log.Information("[{Name:l}] {Line:l}", name, text.Length > 900 ? text[..900] + " ..." : text);
        }
    }
}
