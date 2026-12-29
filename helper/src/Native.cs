using System.Runtime.InteropServices;

namespace Ffxivk.Session;

/// <summary>What .NET does not offer.</summary>
internal static partial class Native
{
    public const int O_RDONLY = 0, O_RDWR = 2, O_DIRECTORY = 0x10000, O_CLOEXEC = 0x80000;
    public const int F_GETFD = 1, FD_CLOEXEC = 1, F_DUPFD_CLOEXEC = 1030;
    public const int LOCK_EX = 2, LOCK_NB = 4;

    [LibraryImport("libc", SetLastError = true, StringMarshalling = StringMarshalling.Utf8)]
    public static partial int open(string path, int flags);

    [LibraryImport("libc", SetLastError = true)]
    public static partial int fcntl(int fd, int command, int argument);

    [LibraryImport("libc", SetLastError = true)]
    public static partial int dup2(int from, int to);

    [LibraryImport("libc", SetLastError = true)]
    public static partial int flock(int fd, int operation);

    [LibraryImport("libc", SetLastError = true)]
    public static partial int close(int fd);
}
