// Integration test of the published reader against synthetic Realm files only.
using Realms;
using Realms.Schema;
using System.Diagnostics;
using System.Security.Cryptography;
using System.Text.Json;
using static Realms.RealmValueType;
using static Realms.Schema.Property;

var reader = Path.GetFullPath(args.Single());
foreach (var version in new ulong[] { 52, 53, 54, 55 })
{
    var dir = Directory.CreateTempSubdirectory("ritsu-realm-check-");
    try
    {
        var path = Path.Combine(dir.FullName, "client.realm");
        Create(path, version);
        foreach (var c in new[] { "a", "b" })
        {
            var folder = Directory.CreateDirectory(Path.Combine(dir.FullName, "files", c, c + c));
            File.WriteAllText(Path.Combine(folder.FullName, new string(c[0], 64)), "fixture");
        }
        var before = SHA256.HashData(File.ReadAllBytes(path));
        using var proc = Process.Start(new ProcessStartInfo(reader)
        {
            ArgumentList = { dir.FullName }, UseShellExecute = false, RedirectStandardOutput = true
        });
        var lines = proc.StandardOutput.ReadToEnd().Split('\n', StringSplitOptions.RemoveEmptyEntries);
        proc.WaitForExit();
        if (!before.SequenceEqual(SHA256.HashData(File.ReadAllBytes(path))))
            throw new Exception("Reader modified the fixture");
        if (version == 55)
        {
            if (proc.ExitCode == 0 || lines.Length != 0) throw new Exception("Changed type accepted");
        }
        else
        {
            if (proc.ExitCode != 0 || lines.Length != 2) throw new Exception("Invalid catalogue");
            using var header = JsonDocument.Parse(lines[0]);
            using var row = JsonDocument.Parse(lines[1]);
            if (header.RootElement.GetProperty("hasOffset").GetBoolean() != (version >= 53)
                || row.RootElement.GetProperty("online_offset_ms").GetInt16() != (version == 52 ? 0 : version == 53 ? 20 : -40))
                throw new Exception("Unexpected schema or offset");
        }
        Console.WriteLine($"Schema {version} passed");
    }
    finally { dir.Delete(true); }
}

static void Create(string path, ulong version)
{
    var set = new ObjectSchema.Builder("BeatmapSet")
    {
        Primitive("ID", RealmValueType.Guid), Primitive("DeletePending", Bool),
        ObjectList("Beatmaps","Map"), ObjectList("Files","Usage")
    };
    if (version >= 53) set.Add(Primitive("OnlineOffset", version == 55 ? RealmValueType.String : Int));
    if (version >= 54) set.Add(Primitive("Future", Bool));
    var schema = new RealmSchema.Builder
    {
        set,
        new ObjectSchema.Builder("RealmOnlineAsset") { Primitive("Url", RealmValueType.String) },
        new ObjectSchema.Builder("Map") {
            Object("Ruleset","Rules"), Object("Metadata","Meta"), Primitive("Hidden",Bool),
            Primitive("Hash",RealmValueType.String), Primitive("DifficultyName",RealmValueType.String),
            Primitive("Length",RealmValueType.Double), Primitive("TotalObjectCount",Int)
        },
        new ObjectSchema.Builder("Rules") { Primitive("ShortName", RealmValueType.String) },
        new ObjectSchema.Builder("Meta") {
            Primitive("Title",RealmValueType.String), Primitive("Artist",RealmValueType.String),
            Primitive("AudioFile",RealmValueType.String), Primitive("BackgroundFile",RealmValueType.String),
            Object("Author","Author")
        },
        new ObjectSchema.Builder("Author") { Primitive("Username",RealmValueType.String) },
        new ObjectSchema.Builder("Usage") { Primitive("Filename",RealmValueType.String), Object("File","Hash") },
        new ObjectSchema.Builder("Hash") { Primitive("Hash",RealmValueType.String) }
    };
    using var realm = Realm.GetInstance(new RealmConfiguration(path) { Schema = schema, SchemaVersion = version });
    realm.Write(() => {
        var s = realm.DynamicApi.CreateObject("BeatmapSet");
        if (version is 53 or 54) s.DynamicApi.Set("OnlineOffset", version == 53 ? 20 : -40);
        var map = realm.DynamicApi.CreateObject("Map");
        var rules = realm.DynamicApi.CreateObject("Rules");
        rules.DynamicApi.Set("ShortName","osu");
        map.DynamicApi.Set("Ruleset", Realms.RealmValue.Object(rules));
        var meta = realm.DynamicApi.CreateObject("Meta");
        meta.DynamicApi.Set("AudioFile","music.mp3");
        map.DynamicApi.Set("Metadata", Realms.RealmValue.Object(meta));
        map.DynamicApi.Set("Hash",new string('a',64));
        var usage = realm.DynamicApi.CreateObject("Usage");
        usage.DynamicApi.Set("Filename","music.mp3");
        var hash = realm.DynamicApi.CreateObject("Hash");
        hash.DynamicApi.Set("Hash",new string('b',64));
        usage.DynamicApi.Set("File",Realms.RealmValue.Object(hash));
        s.DynamicApi.GetList<IRealmObjectBase>("Files").Add(usage);
        s.DynamicApi.GetList<IRealmObjectBase>("Beatmaps").Add(map);
    });
}
