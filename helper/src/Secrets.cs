using System.Net;
using System.Text.RegularExpressions;

namespace Ffxivk.Session;

/// <summary>Removes passwords, session ids and the like from text for the log and the events.</summary>
public static partial class Secrets
{
    private const string LeftOut = "<left out>";

    private static readonly Lock Gate = new();
    private static volatile string[] known = [];

    /// <summary>From now on, this text is removed wherever it appears. Very short texts would remove too much.</summary>
    public static void Add(string? secret)
    {
        if (secret is null || secret.Trim().Length < 4)
            return;

        lock (Gate)
        {
            known = known
                .Concat([secret, secret.Trim(), Uri.EscapeDataString(secret), WebUtility.UrlEncode(secret), WebUtility.HtmlEncode(secret), System.Text.Json.JsonEncodedText.Encode(secret).ToString()])
                .Distinct()
                .OrderByDescending(text => text.Length)
                .ToArray();
        }
    }

    public static string Clean(string text)
    {
        foreach (var secret in known)
            text = text.Replace(secret, LeftOut, StringComparison.OrdinalIgnoreCase);

        // Wine and others cut long texts, so a piece of a secret can stand there alone.
        text = LongWord().Replace(text, word => known.Any(secret => secret.Contains(word.Value, StringComparison.OrdinalIgnoreCase)) ? LeftOut : word.Value);
        text = EncryptedArguments().Replace(text, LeftOut);
        text = LoginReply().Replace(text, "login=" + LeftOut);
        text = NamedValue().Replace(text, "$1" + LeftOut);
        text = DalamudArgument().Replace(text, "$1" + LeftOut);
        text = DalamudStartInfo().Replace(text, "$1" + LeftOut);
        text = LongHex().Replace(text, LeftOut);
        return Page().Replace(text, "<page left out>");
    }

    [GeneratedRegex(@"[A-Za-z0-9_-]{16,}")]
    private static partial Regex LongWord();

    /// <summary>The game's arguments as XIVLauncher encrypts them, also without their end. The key can be guessed.</summary>
    [GeneratedRegex(@"//\*\*sqex[A-Za-z0-9_+/=*-]*")]
    private static partial Regex EncryptedArguments();

    [GeneratedRegex(@"login=auth,[^\n]*")]
    private static partial Regex LoginReply();

    [GeneratedRegex(@"((?:DEV\.TestSID|session_ticket|sqexid|password|otppw|_STORED_|rpc-secret|X-Patch-Unique-Id)""?\s*[=:]\s*)(?:""[^""]*""|[^\s&,;]+)", RegexOptions.IgnoreCase)]
    private static partial Regex NamedValue();

    [GeneratedRegex(@"(--dalamud-[a-z0-9-]+=)(?:""[^""]*""|\S+)")]
    private static partial Regex DalamudArgument();

    /// <summary>What Dalamud's injector prints about its start.</summary>
    [GeneratedRegex(@"(Using start info: )[^\n]*")]
    private static partial Regex DalamudStartInfo();

    [GeneratedRegex(@"\b[0-9A-Fa-f]{48,}\b")]
    private static partial Regex LongHex();

    [GeneratedRegex(@"<(?:!doctype|html|head|body|form|input|script)\b.*", RegexOptions.IgnoreCase | RegexOptions.Singleline)]
    private static partial Regex Page();
}
