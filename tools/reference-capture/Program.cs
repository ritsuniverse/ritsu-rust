// Adapted from Ritsu.Validation's isolated SmokeGame and osu! SoloSongSelect (ppy, MIT).
using System.Diagnostics;
using System.Globalization;
using System.IO.Compression;
using System.Security.Cryptography;
using osu.Framework;
using osu.Framework.Configuration;
using osu.Framework.Platform;
using osu.Framework.Screens;
using osu.Game;
using osu.Game.Configuration;
using osu.Game.Rulesets.Mods;
using osu.Game.Rulesets.Osu.Mods;
using osu.Game.Screens.Menu;
using osu.Game.Screens.Play;
using osu.Game.Screens.Ranking;
using osu.Game.Screens.Select;

if (args.Length != 4)
{
    Console.Error.WriteLine("Usage: ReferenceCapture <single-map.osz> <skin.osk> <new-directory> <ffmpeg.exe>");
    return 2;
}

var paths = args.Select(Path.GetFullPath).ToArray();
var output = paths[2];
if (Path.Exists(output)) throw new IOException("Capture requires a new output directory.");
if (!File.Exists(paths[3])) throw new FileNotFoundException(paths[3]);
Directory.CreateDirectory(output);
string hash;
using (var zip = ZipFile.OpenRead(paths[0]))
using (var source = zip.Entries.Single(e => e.Name.EndsWith(".osu", StringComparison.OrdinalIgnoreCase)).Open())
    hash = Convert.ToHexStringLower(MD5.HashData(source));

var imports = Directory.CreateDirectory(Path.Combine(output, "imports")).FullName;
for (int i = 0; i < 2; i++)
{
    var copy = Path.Combine(imports, Path.GetFileName(paths[i]));
    File.Copy(paths[i], copy);
    paths[i] = copy;
}

using var host = Host.GetSuitableDesktopHost("ritsu-reference-capture", new HostOptions
{
    PortableInstallation = true,
    FriendlyGameName = "Ritsu reference capture",
});
// A portable host stores framework.ini beside this harness, separately from game data.
using (var config = new FrameworkConfigManager(host.GetStorage(AppContext.BaseDirectory)))
{
    config.SetValue(FrameworkSetting.WindowMode, WindowMode.Windowed);
    config.SetValue(FrameworkSetting.WindowedSize, new System.Drawing.Size(1280, 720));
    config.SetValue(FrameworkSetting.VolumeUniversal, 0.0);
}
using var writer = new Movie(output, paths[3]);
var game = new CaptureGame(paths[0], paths[1], hash, output, writer);
host.Run(game);
return game.Success ? 0 : 1;

internal partial class CaptureGame(string osz, string osk, string hash, string output, Movie movie) : OsuGame(Array.Empty<string>())
{
    private readonly Stopwatch wall = Stopwatch.StartNew();
    private Task pending = Task.CompletedTask;
    private HashSet<Guid> originalSkins = new();
    private int stage;
    private double next;
    private double lastProgress;
    private Guid selectedSkin;
    private int retries;
    public bool Success { get; private set; }

    public override void SetHost(GameHost host)
    {
        Storage = host.GetStorage(Path.Combine(output, "profile"));
        base.SetHost(host);
        LocalConfig.SetValue(OsuSetting.ShowFirstRunSetup, false);
        LocalConfig.SetValue(OsuSetting.ShowToriiWelcome, false);
        LocalConfig.SetValue(OsuSetting.DimLevel, 1.0);
        LocalConfig.SetValue(OsuSetting.PreferNoVideo, true);
        LocalConfig.SetValue(OsuSetting.ShowStoryboard, false);
        LocalConfig.SetValue(OsuSetting.BeatmapSkins, false);
    }

    protected override void Update()
    {
        base.Update();
        if (stage < 0) return;
        try
        {
            if (wall.Elapsed.TotalSeconds - lastProgress > 120)
                throw new TimeoutException($"Stage {stage}, screen {ScreenStack?.CurrentScreen?.GetType().Name}");
            if (!pending.IsCompleted || Time.Current < next) return;
            pending.GetAwaiter().GetResult();
            var screen = ScreenStack?.CurrentScreen;
            switch (stage)
            {
                case 0:
                    if (screen is not MainMenu { IsLoaded: true } || wall.Elapsed.TotalSeconds < 10) return;
                    if (API.IsLoggedIn) throw new InvalidOperationException("Expected offline game.");
                    Console.WriteLine("Importing local archives");
                    originalSkins = SkinManager.GetAllUsableSkins().Select(s => s.ID).ToHashSet();
                    BeatmapManager.PresentImport = null;
                    pending = Task.WhenAll(BeatmapManager.Import(osz), SkinManager.Import(osk));
                    stage++;
                    break;
                case 1:
                    var map = BeatmapManager.QueryBeatmap("MD5Hash == $0", hash) ?? throw new Exception($"Missing map {hash}");
                    var skin = SkinManager.GetAllUsableSkins().Single(s => !originalSkins.Contains(s.ID));
                    selectedSkin = skin.ID;
                    LocalConfig.SetValue(OsuSetting.Skin, selectedSkin.ToString());
                    Beatmap.Value = BeatmapManager.GetWorkingBeatmap(map);
                    Ruleset.Value = map.Ruleset;
                    Console.WriteLine($"Map {hash} skin {skin.PerformRead(s => s.Name)}");
                    ScreenStack!.Push(new SoloSongSelect());
                    next = Time.Current + 2000;
                    stage++;
                    break;
                case 2:
                    if (screen is not SoloSongSelect { IsLoaded: true }) return;
                    if (SkinManager.CurrentSkinInfo.Value.ID != selectedSkin || Beatmap.Value.BeatmapInfo.MD5Hash != hash)
                    {
                        Console.WriteLine($"Re-selecting requested map and skin. Current map {Beatmap.Value.BeatmapInfo.MD5Hash}, current skin {SkinManager.CurrentSkinInfo.Value.ID}, expected {selectedSkin}");
                        if (++retries > 5) throw new Exception("Couldn't keep the selected map and skin");
                        var target = BeatmapManager.QueryBeatmap("MD5Hash == $0", hash) ?? throw new Exception("Difficulty unavailable");
                        SkinManager.CurrentSkinInfo.Value = SkinManager.GetAllUsableSkins().Single(s => s.ID == selectedSkin);
                        Ruleset.Value = target.Ruleset;
                        Beatmap.Value = BeatmapManager.GetWorkingBeatmap(target);
                        next = Time.Current + 1000;
                        return;
                    }
                    var autoplay = new OsuModAutoplay();
                    SelectedMods.Value = new Mod[] { autoplay };
                    ScreenStack!.Push(new Loader(() => new Playback(autoplay)));
                    stage++;
                    break;
                case 3:
                    if (screen is Playback { LoadedBeatmapSuccessfully: true } player)
                    {
                        if (SkinManager.CurrentSkinInfo.Value.ID != selectedSkin || Beatmap.Value.BeatmapInfo.MD5Hash != hash)
                            throw new Exception("The playback changed the selected difficulty or skin.");
                        double ms = player.MapTime;
                        if (ms < movie.NextTime) return;
                        lastProgress = wall.Elapsed.TotalSeconds;
                        pending = movie.Capture(Host, ms);
                    }
                    else if (screen is ResultsScreen)
                    {
                        pending = movie.Finish();
                        stage++;
                    }
                    break;
                case 4:
                    Success = true;
                    stage = -1;
                    Host.Exit();
                    break;
            }
        }
        catch (Exception e)
        {
            Console.Error.WriteLine($"Stage {stage}: {e}");
            stage = -1;
            Host.Exit();
        }
    }

    private partial class Loader(Func<Player> create) : PlayerLoader(create)
    {
        protected override bool ReadyForGameplay => true;
    }

    private partial class Playback(ICreateReplayData mod) : ReplayPlayer(mod.CreateScoreFromReplayData,
        new PlayerConfiguration { AutomaticallySkipIntro = false, AllowUserInteraction = false })
    {
        protected override bool PauseOnFocusLost => false;
        public double MapTime => GameplayClockContainer.CurrentTime;
    }
}

internal sealed class Movie(string output, string executable) : IDisposable
{
    private const int fps = 30;
    private Process? encoder;
    private readonly StreamWriter log = new(Path.Combine(output, "timeline.csv"));
    private byte[] pixels = [];
    private int frame;
    private int width, height;

    public double NextTime => frame * 1000.0 / fps;

    public async Task Capture(GameHost host, double ms)
    {
        using var image = await host.TakeScreenshotAsync().ConfigureAwait(false);
        if (encoder == null)
        {
            width = image.Width;
            height = image.Height;
            Console.WriteLine($"First capture {ms:F1} ms, {width}x{height}");
            pixels = new byte[width * height * 4];
            var info = new ProcessStartInfo(executable) { UseShellExecute = false, RedirectStandardInput = true, CreateNoWindow = true };
            foreach (string arg in new[] { "-nostdin", "-loglevel", "warning", "-n", "-f", "rawvideo", "-pixel_format", "rgba",
                "-video_size", $"{width}x{height}", "-framerate", "30", "-i", "pipe:0", "-an", "-vf", "scale=1280:720",
                "-c:v", "libx264", "-preset", "veryfast", "-crf", "16", "-pix_fmt", "yuv420p", "-movflags", "+faststart",
                Path.Combine(output, "gameplay.mp4") })
                info.ArgumentList.Add(arg);
            encoder = Process.Start(info) ?? throw new Exception("Cannot start ffmpeg");
            log.WriteLine("frame,video_ms,request_map_ms,duplicate");
        }
        if (image.Width != width || image.Height != height) throw new Exception("Capture window resized");
        image.CopyPixelDataTo(pixels);
        int target = (int)Math.Floor(ms * fps / 1000.0);
        while (frame <= target)
        {
            await encoder.StandardInput.BaseStream.WriteAsync(pixels).ConfigureAwait(false);
            log.WriteLine(FormattableString.Invariant($"{frame},{NextTime:F3},{ms:F3},{(frame == target ? 0 : 1)}"));
            if (++frame % 300 == 0)
            {
                log.Flush();
                Console.WriteLine($"Encoded {frame / fps}s");
            }
        }
    }

    public async Task Finish()
    {
        if (encoder == null) throw new Exception("No gameplay captured");
        encoder.StandardInput.Close();
        await encoder.WaitForExitAsync().ConfigureAwait(false);
        if (encoder.ExitCode != 0) throw new Exception($"ffmpeg failed ({encoder.ExitCode})");
        Console.WriteLine($"Completed {frame} frames");
    }

    public void Dispose()
    {
        log.Dispose();
        if (encoder is { HasExited: false }) encoder.StandardInput.Close();
        encoder?.Dispose();
    }
}
