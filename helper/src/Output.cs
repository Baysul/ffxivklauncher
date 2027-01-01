using System.Diagnostics;
using System.Text.Json;

using Microsoft.Win32.SafeHandles;

using Serilog;

namespace Ffxivk.Session;

/// <summary>
/// The pipe to the launcher. It is taken away from standard input and output at the start, so that neither a library
/// nor a program started from here can write into the events or read a command.
/// </summary>
public static class Output
{
    private static readonly Lock Gate = new();
    private static FileStream? events;
    private static bool ended;

    /// <summary>Returns the commands, or null if there is nowhere to write events to.</summary>
    public static StreamReader? Open()
    {
        var nothing = Native.open("/dev/null", Native.O_RDWR | Native.O_CLOEXEC);
        var output = Take(1, nothing);

        if (output < 0)
            return null;

        var input = Take(0, nothing);

        Console.SetOut(new ConsoleToLog("out"));
        Console.SetError(new ConsoleToLog("err"));

        events = new FileStream(new SafeFileHandle(output, true), FileAccess.Write, 0);
        return input < 0 ? StreamReader.Null : new StreamReader(new FileStream(new SafeFileHandle(input, true), FileAccess.Read, 0));
    }

    /// <summary>
    /// Moves an inherited file descriptor to another number. If the program was started without it, .NET has taken the number for itself,
    /// which shows in the flag that keeps it from other programs.
    /// </summary>
    private static int Take(int fd, int nothing)
    {
        var flags = Native.fcntl(fd, Native.F_GETFD, 0);

        if (nothing < 0 || flags < 0 || (flags & Native.FD_CLOEXEC) != 0)
            return -1;

        var moved = Native.fcntl(fd, Native.F_DUPFD_CLOEXEC, 3);
        return moved >= 0 && Native.dup2(nothing, fd) >= 0 ? moved : -1;
    }

    public static void Status(string gameVersion, string bootVersion, bool? loginOpen) =>
        End(new { @event = "status", game_version = gameVersion, boot_version = bootVersion, login_open = loginOpen });

    public static void Step(string step, bool canCancel)
    {
        Log.Information("Step {Step:l}, can be cancelled: {CanCancel}", step, canCancel);
        Send(new { @event = "step", step, can_cancel = canCancel });
    }

    public static void Progress(long done, long total, long speed, int item, int items) =>
        Send(new { @event = "progress", done, total, speed, item, items });

    /// <summary>The game is up to date. The launcher answers with the command "start".</summary>
    public static void Ready()
    {
        Log.Information("Ready to start the game");
        Send(new { @event = "ready" });
    }

    public static void Started(int pid)
    {
        Log.Information("The game runs as process {Pid}", pid);
        Send(new { @event = "started", pid });
    }

    public static void Exited(int code, long seconds)
    {
        Log.Information("The game ended with code {Code} after {Seconds} seconds", code, seconds);
        End(new { @event = "exited", code, seconds });
    }

    public static void Repaired(int files)
    {
        Log.Information("All files are right. {Count} were damaged", files);
        End(new { @event = "repaired", files });
    }

    public static void Error(string code, string message)
    {
        message = Secrets.Clean(message);
        Log.Error("{Code:l}: {Message:l}", code, message);
        End(new { @event = "error", code, message });
    }

    private static void Send(object data)
    {
        lock (Gate)
        {
            if (!ended)
                Write(data);
        }
    }

    /// <summary>The last event. It ends the program, also when other threads still work.</summary>
    private static void End(object data)
    {
        bool written;

        lock (Gate)
        {
            if (ended)
                Thread.Sleep(Timeout.Infinite);

            ended = true;
            written = Write(data);
        }

        Environment.Exit(written ? 0 : 1);
    }

    private static bool Write(object data)
    {
        try
        {
            events?.Write([.. JsonSerializer.SerializeToUtf8Bytes(data), (byte)'\n']);
            return events is not null;
        }
        catch (IOException)
        {
            // The launcher is gone.
            Stop.Request("nobody reads the events");
            return false;
        }
    }
}

/// <summary>Whether the player, or the end of the launcher, wants this to stop. After the game has started, nothing stops it.</summary>
public static class Stop
{
    private static readonly CancellationTokenSource Source = new();
    private static volatile bool tooLate;

    public static CancellationToken Token => Source.Token;

    public static void Request(string reason)
    {
        if (tooLate || Source.IsCancellationRequested)
            return;

        Log.Information("Stopping: {Reason:l}", reason);
        Source.Cancel();
    }

    /// <summary>The last moment to stop: from here on, the game is being started.</summary>
    public static void Close()
    {
        Token.ThrowIfCancellationRequested();
        tooLate = true;
    }
}

/// <summary>Sends the amounts of a download about four times a second, with a speed if the source has none.</summary>
internal sealed class ProgressTimer : IDisposable
{
    private readonly Timer timer;
    private readonly Lock gate = new();
    private bool stopped;

    public ProgressTimer(Action tick)
    {
        timer = new Timer(_ =>
        {
            // A slow reader must not pile up threads here.
            if (!gate.TryEnter())
                return;

            try
            {
                if (!stopped)
                    tick();
            }
            catch (Exception ex)
            {
                Log.Warning(ex, "Could not read the progress");
            }
            finally
            {
                gate.Exit();
            }
        }, null, 250, 250);
    }

    public void Dispose()
    {
        timer.Dispose();

        lock (gate)
            stopped = true;
    }
}

/// <summary>Bytes per second over the last seconds.</summary>
internal sealed class Speed
{
    private readonly Queue<(long Time, long Bytes)> samples = new();

    public long Add(long bytes)
    {
        var now = Stopwatch.GetTimestamp();

        if (samples.Count > 0 && bytes < samples.Last().Bytes)
            samples.Clear();

        samples.Enqueue((now, bytes));

        while (samples.Count > 13)
            samples.Dequeue();

        var (time, first) = samples.Peek();
        return now == time ? 0 : (long)((bytes - first) / Stopwatch.GetElapsedTime(time, now).TotalSeconds);
    }
}
