using System.Net.Http;
using System.Net.Sockets;

using XIVLauncher.Common.Dalamud;
using XIVLauncher.Common.Game;
using XIVLauncher.Common.Game.Exceptions;
using XIVLauncher.Common.Game.Patch;
using XIVLauncher.Common.Game.Patch.PatchList;

namespace Ffxivk.Session;

/// <summary>An error with a code of the protocol. The message is for the log.</summary>
public sealed class SessionException(string code, string message, Exception? inner = null) : Exception(message, inner)
{
    public string Code { get; } = code;
}

internal static class Errors
{
    /// <summary>The code and a text without secrets for whatever ended the session.</summary>
    public static (string Code, string Message) Of(Exception exception) => exception switch
    {
        SessionException ex => (ex.Code, ex.Message),
        AggregateException { InnerException: { } inner } => Of(inner),
        OperationCanceledException when Stop.Token.IsCancellationRequested => ("cancelled", "Stopped on request"),

        OauthLoginException ex => OfSquareEnix(ex.OauthErrorMessage),
        SteamWrongAccountException => ("steam_wrong_account", "Steam is linked to another Square Enix account"),
        SteamLinkNeededException => ("steam_not_linked", "The Steam account is not linked to a Square Enix account"),
        SteamTicketNullException => ("steam_not_running", "Steam gave no ticket"),
        SteamException => ("steam_not_running", "Steam could not be used"),
        InvalidVersionFilesException => ("files_damaged", "The game's version files are damaged"),
        InvalidResponseException ex => OfResponse(ex),
        PatchListParseException ex when SaysMaintenance(ex.List) => ("maintenance", "The patch server says that there is maintenance"),
        PatchListParseException => ("network", "The patch server gave an answer that is not a patch list"),

        NotEnoughSpaceException ex => ("no_space", $"Not enough space ({ex.Kind}): {ex.BytesRequired} bytes needed, {ex.BytesFree} free"),
        PatchInstallerException => ("patch_failed", "The patch installer did not start"),
        DalamudRunnerException or DalamudIntegrityException => ("dalamud_failed", "Dalamud could not be prepared or started"),
        BinaryNotPresentException => ("game_missing", "ffxiv_dx11.exe is missing"),

        HttpRequestException or HttpIOException or SocketException or TimeoutException or TaskCanceledException =>
            ("network", $"A server could not be reached ({exception.GetType().Name})"),
        IOException when OutOfSpace(exception) => ("no_space", "The disk is full"),
        _ => ("internal", $"Unexpected error ({exception.GetType().Name})"),
    };

    /// <summary>
    /// The login page answers in words only, always in English (lng=en). The words are looked at here and never passed on.
    /// </summary>
    public static (string Code, string Message) OfSquareEnix(string? text)
    {
        if (string.IsNullOrWhiteSpace(text))
            return ("network", "The login server gave an unknown answer");

        bool Has(params string[] words) => words.Any(word => text.Contains(word, StringComparison.OrdinalIgnoreCase));

        if (Has("maintenance"))
            return ("maintenance", "The login server says that there is maintenance");

        if (Has("locked", "suspicious", "at risk", "restricted", "suspended", "banned", "too many"))
            return ("account_locked", "The login server refuses this account for now");

        if (Has("one-time", "one time", "otp", "authenticator", "security token", "password entered is invalid"))
            return ("wrong_otp", "The one-time password was not accepted");

        if (Has("terms of", "user agreement", "license agreement"))
            return ("terms", "The terms of use have to be accepted");

        if (Has("subscription", "service account", "play time", "playtime", "expired"))
            return ("no_subscription", "There is no active subscription");

        if (Has("password", "incorrect", "square enix id", "invalid"))
            return ("wrong_credentials", "The ID or the password was not accepted");

        if (Has("congest", "busy", "try again later", "currently unavailable"))
            return ("network", "The login server is busy");

        return ("internal", $"The login server refused with a text that is not known ({text.Length} characters)");
    }

    private static (string Code, string Message) OfResponse(InvalidResponseException ex)
    {
        if (SaysMaintenance(ex.Document))
            return ("maintenance", "The login server says that there is maintenance");

        // XIVLauncher knows this from HTTP 410: the server does not patch from the installed version any more.
        if (ex.Message.Contains("no longer being serviced", StringComparison.Ordinal))
            return ("files_damaged", "The patch server does not know the installed version");

        return ("network", "A server gave an unexpected answer. This is known to happen during outages");
    }

    private static bool SaysMaintenance(string? page) => page is not null && page.Contains("maintenance", StringComparison.OrdinalIgnoreCase);

    /// <summary>ENOSPC and EDQUOT, as .NET passes them on.</summary>
    private static bool OutOfSpace(Exception ex) => (ex.HResult & 0xffff) is 28 or 122;
}
