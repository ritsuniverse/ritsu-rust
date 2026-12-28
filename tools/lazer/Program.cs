using System.Text;
using System.Text.Json;
using Realms;
using Realms.Schema;

return LazerCatalog.Run(args);

internal static class LazerCatalog
{
    private static readonly string[] HitNames =
        ["normal-hitnormal", "normal-hitwhistle", "normal-hitfinish", "normal-hitclap"];

    public static int Run(string[] args)
    {
        Console.OutputEncoding = new UTF8Encoding(false);
        var mode = args switch
        {
            [_] => "osu",
            [_, "--taiko"] => "taiko",
            [_, "--catch"] => "fruits",
            [_, "--mania"] => "mania",
            [_, "--skins"] => "skins",
            [_, "--settings"] => "settings",
            [_, "--collections"] => "collections",
            _ => null,
        };
        if (mode == null)
        {
            Console.Error.WriteLine("Usage: Ritsu.Lazer.exe <osu!lazer data directory> [--taiko|--catch|--mania|--skins|--settings|--collections]");
            return 2;
        }

        try
        {
            var root = Path.GetFullPath(args[0]);

            var realmPath = Path.Combine(root, "client.realm");
            var storage = Path.Combine(root, "files");
            if (!File.Exists(realmPath) || !Directory.Exists(storage))
                throw new DirectoryNotFoundException("The selected directory must contain client.realm and files.");

            // Read the schema stored by the original installation. Never
            // supply a migration, create a database, or open a write transaction.
            using var realm = Realm.GetInstance(new RealmConfiguration(realmPath)
            {
                IsReadOnly = true,
                IsDynamic = true,
                ShouldDeleteIfMigrationNeeded = false,
            });

            if (mode == "skins")
            {
                WriteSkins(realm);
                return 0;
            }

            if (mode == "settings")
            {
                WriteSettings(realm);
                return 0;
            }
            if (mode == "collections")
            {
                WriteCollections(realm);
                return 0;
            }

            // Read capabilities, not RealmConfiguration.SchemaVersion (the requested
            // version, not the version on disk). Forks may backport individual fields.
            var sets = realm.Schema.Single(s => s.Name == "BeatmapSet");
            var hasOffset = sets.Any(p => p.Name == "OnlineOffset");
            if (hasOffset && sets.Single(p => p.Name == "OnlineOffset").Type != PropertyType.Int)
                throw new InvalidDataException("Unsupported BeatmapSet.OnlineOffset type.");
            var layout = hasOffset ? "53+" : realm.Schema.Any(s => s.Name == "RealmOnlineAsset") ? "52-compatible" : "legacy";
            Console.WriteLine(JsonSerializer.Serialize(new { layout, hasOffset, mode }));

            foreach (IRealmObjectBase set in realm.DynamicApi.All("BeatmapSet"))
            {
                if (set.DynamicApi.Get<bool>("DeletePending"))
                    continue;

                short offset = hasOffset ? checked((short)set.DynamicApi.Get<long>("OnlineOffset")) : (short)0;
                var difficulties = set.DynamicApi.GetList<IRealmObjectBase>("Beatmaps")
                    .Where(map => IsVisible(map, mode)).ToList();
                if (difficulties.Count == 0)
                    continue;

                // Resolve the set's filename-to-content hashes only once.
                var files = Files(set);

                var hitHashes = HitNames.Select(name =>
                {
                    foreach (var extension in new[] { ".wav", ".ogg", ".mp3" })
                    {
                        if (files.TryGetValue(name + extension, out var hash) && Exists(storage, hash))
                            return hash;
                    }
                    return null;
                }).ToArray();

                var samples = files.Where(pair => Path.GetExtension(pair.Key).ToLowerInvariant() is ".wav" or ".mp3" or ".ogg")
                    .ToDictionary(pair => pair.Key.ToLowerInvariant(), pair => pair.Value);
                foreach (var beatmap in difficulties)
                {
                    var entry = ReadEntry(beatmap, files, hitHashes, samples, storage, Status(set), set.DynamicApi.Get<Guid>("ID"), offset);
                    if (entry != null)
                        Console.WriteLine(JsonSerializer.Serialize(entry));
                }
            }

            return 0;
        }
        catch (Exception exception)
        {
            Console.Error.WriteLine($"Cannot read the osu!lazer catalogue: {exception.Message}");
            return 1;
        }
    }

    // One line per skin the player imported and kept. The built-in ones and the
    // edited copies of Argon or Triangles hold no artwork of their own.
    private static void WriteSkins(Realm realm)
    {
        foreach (IRealmObjectBase skin in realm.DynamicApi.All("Skin"))
        {
            var fields = skin.DynamicApi;
            if (fields.Get<bool>("DeletePending") || fields.Get<bool>("Protected"))
                continue;
            // Empty for the skins imported before the field existed.
            var kind = fields.Get<string>("InstantiationInfo") ?? string.Empty;
            if (kind.Length > 0 && kind.Split(',')[0].Split('.')[^1] != "LegacySkin")
                continue;
            var files = Files(skin);
            if (files.Count > 0)
                Console.WriteLine(JsonSerializer.Serialize(new { id = fields.Get<Guid>("ID"), name = fields.Get<string>("Name"), files }));
        }
    }

    // The keys of the rulesets and their settings. The shortcuts of the client
    // have no ruleset, and are left out.
    private static void WriteSettings(Realm realm)
    {
        if (realm.Schema.Any(s => s.Name == "KeyBinding"))
        {
            foreach (IRealmObjectBase binding in realm.DynamicApi.All("KeyBinding"))
            {
                var fields = binding.DynamicApi;
                var ruleset = fields.Get<string?>("RulesetName");
                if (!string.IsNullOrEmpty(ruleset))
                    Console.WriteLine(JsonSerializer.Serialize(new { ruleset, variant = fields.Get<int?>("Variant") ?? 0, action = fields.Get<int>("Action"), keys = fields.Get<string>("KeyCombination") }));
            }
        }
        if (realm.Schema.Any(s => s.Name == "RulesetSetting"))
        {
            foreach (IRealmObjectBase setting in realm.DynamicApi.All("RulesetSetting"))
            {
                var fields = setting.DynamicApi;
                Console.WriteLine(JsonSerializer.Serialize(new { ruleset = fields.Get<string>("RulesetName"), key = fields.Get<string>("Key"), value = fields.Get<string>("Value") }));
            }
        }
    }

    // Collections name their beatmaps by MD5, and the file store by SHA-256.
    private static void WriteCollections(Realm realm)
    {
        if (realm.Schema.Any(s => s.Name == "BeatmapCollection"))
        {
            foreach (IRealmObjectBase collection in realm.DynamicApi.All("BeatmapCollection"))
            {
                var fields = collection.DynamicApi;
                Console.WriteLine(JsonSerializer.Serialize(new { id = fields.Get<Guid>("ID"), name = fields.Get<string>("Name"), hashes = fields.GetList<string>("BeatmapMD5Hashes").ToArray() }));
            }
        }
        foreach (IRealmObjectBase set in realm.DynamicApi.All("BeatmapSet"))
        {
            if (set.DynamicApi.Get<bool>("DeletePending"))
                continue;
            foreach (var beatmap in set.DynamicApi.GetList<IRealmObjectBase>("Beatmaps"))
            {
                var file = ValidHash(beatmap.DynamicApi.Get<string>("Hash"));
                var md5 = beatmap.DynamicApi.Get<string>("MD5Hash");
                if (file != null && !string.IsNullOrEmpty(md5) && !beatmap.DynamicApi.Get<bool>("Hidden"))
                    Console.WriteLine(JsonSerializer.Serialize(new { md5, file }));
            }
        }
    }

    private static Dictionary<string, string> Files(IRealmObjectBase owner)
    {
        var files = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        foreach (var usage in owner.DynamicApi.GetList<IRealmObjectBase>("Files"))
        {
            var name = usage.DynamicApi.Get<string>("Filename").Replace((char)92, '/');
            var hash = ValidHash(usage.DynamicApi.Get<IRealmObjectBase>("File")?.DynamicApi.Get<string>("Hash"));
            if (hash != null)
                files.TryAdd(name, hash);
        }
        return files;
    }

    private static bool IsVisible(IRealmObjectBase beatmap, string mode)
    {
        var ruleset = beatmap.DynamicApi.Get<IRealmObjectBase>("Ruleset");
        return ruleset != null
            && ruleset.DynamicApi.Get<string>("ShortName") == mode
            && !beatmap.DynamicApi.Get<bool>("Hidden");
    }

    // Persisted name of BeatmapInfo.StatusInt and BeatmapSetInfo.StatusInt.
    private static int? Status(IRealmObjectBase item) =>
        item.ObjectSchema?.Any(p => p.Name == "Status")==true ? item.DynamicApi.Get<int>("Status") : null;

    private static CatalogEntry? ReadEntry(
        IRealmObjectBase beatmap,
        Dictionary<string, string> files,
        string?[] hitHashes,
        Dictionary<string,string> samples,
        string storage, int? setStatus, Guid setId, short online_offset_ms)
    {
        var fields = beatmap.DynamicApi;
        var metadata = fields.Get<IRealmObjectBase>("Metadata");
        var map = ValidHash(fields.Get<string>("Hash"));
        var audio = metadata == null ? null : ResolveFile(files, metadata.DynamicApi.Get<string>("AudioFile"), storage);
        if (metadata == null || map == null || !Exists(storage, map) || audio == null)
        {
            // An incomplete beatmap is individually unplayable. Report it
            // without discarding the other valid maps in the same catalogue.
            Console.Error.WriteLine($"Skipping unplayable difficulty {fields.Get<string>("DifficultyName")}: missing metadata, map, or audio.");
            return null;
        }

        var meta = metadata.DynamicApi;
        var author = meta.Get<IRealmObjectBase>("Author");
        var length = fields.Get<double>("Length");
        var count = fields.Get<int>("TotalObjectCount");

        return new CatalogEntry(
            meta.Get<string>("Title"),
            meta.Get<string>("Artist"),
            author?.DynamicApi.Get<string>("Username") ?? string.Empty,
            fields.Get<string>("DifficultyName"),
            double.IsFinite(length) ? Math.Max(0, length) : 0,
            Math.Max(0, count),
            map,
            audio,
            ResolveFile(files, meta.Get<string>("BackgroundFile"), storage),
            hitHashes, samples, Status(beatmap), setStatus, setId, online_offset_ms);
    }

    private static string? ResolveFile(Dictionary<string, string> files, string? name, string storage)
    {
        return !string.IsNullOrEmpty(name)
            && files.TryGetValue(name.Replace((char)92, '/'), out var hash)
            && Exists(storage, hash) ? hash : null;
    }

    private static string? ValidHash(string? value) =>
        value?.Length == 64 && value.All(Uri.IsHexDigit) ? value.ToLowerInvariant() : null;

    private static bool Exists(string storage, string hash) =>
        File.Exists(Path.Combine(storage, hash[..1], hash[..2], hash));

    private sealed record CatalogEntry(
        string title,
        string artist,
        string creator,
        string version,
        double duration_ms,
        int count,
        string map,
        string audio,
        string? background,
        string?[] hits, Dictionary<string,string> samples, int? status, int? setStatus, Guid setId, short online_offset_ms);
}
