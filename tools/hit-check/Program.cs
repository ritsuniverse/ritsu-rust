using System.Globalization;
using System.Text.Json;
using osu.Framework;
using osu.Framework.Allocation;
using osu.Framework.Configuration;
using osu.Framework.Graphics;
using osu.Framework.Platform;
using osu.Game;
using osu.Game.Beatmaps;
using osu.Game.Configuration;
using osu.Game.Online;
using osu.Game.Replays;
using osu.Game.Rulesets.Mods;
using osu.Game.Rulesets.Osu;
using osu.Game.Rulesets.Osu.Configuration;
using osu.Game.Rulesets.Osu.Replays;
using osu.Game.Rulesets.Osu.Mods;
using osu.Game.Scoring;
using osu.Game.Screens;
using osu.Game.Screens.Play;
using osuTK;
using SixLabors.ImageSharp;

// HitCheck MAP SKIN.osk|- FRAMES.json OUT ANIMATIONS(0|1) LIGHTING(0|1) CURSOR(0|1)|judge FROM:TO:STEP,... [MOD ...]
// Drives the osu!lazer installed on this computer in a profile of its own, signed out.
var ci = CultureInfo.InvariantCulture;
Directory.CreateDirectory(args[3]);
using var host = Host.GetSuitableDesktopHost("ritsu-hit-check", new HostOptions { PortableInstallation = true });
using (var config = new FrameworkConfigManager(host.GetStorage(AppContext.BaseDirectory)))
{
    config.SetValue(FrameworkSetting.WindowMode, WindowMode.Windowed);
    config.SetValue(FrameworkSetting.WindowedSize, new System.Drawing.Size(1280, 720));
    config.SetValue(FrameworkSetting.VolumeUniversal, 0.0);
    config.SetValue(FrameworkSetting.FrameSync, args[6] == "judge" ? FrameSync.Unlimited : FrameSync.Limit2x);
    // An image must show the time that was asked for: update and draw take turns.
    config.SetValue(FrameworkSetting.ExecutionMode, args[6] == "judge" ? ExecutionMode.MultiThreaded : ExecutionMode.SingleThread);
}
var game = new Check(args, args[7].Split(',').SelectMany(w =>
{
    var p = w.Split(':').Select(v => double.Parse(v, ci)).ToArray();
    return Enumerable.Range(0, (int)Math.Floor((p[1] - p[0]) / p[2] + 1e-6) + 1).Select(i => p[0] + i * p[2]);
}).ToArray());
host.Run(game);
return game.Done ? 0 : 1;

partial class Check(string[] args, double[] times) : OsuGameBase
{
    public bool Done;
    private Run? player;
    private int stage = -1, index, settle;
    private bool ready;
    private double clock;
    private Task pending = Task.CompletedTask;
    private readonly System.Diagnostics.Stopwatch wall = System.Diagnostics.Stopwatch.StartNew();
    private OsuScreenStack stack = null!;

    // Nothing leaves this computer.
    public override EndpointConfiguration CreateEndpoints() => new EndpointConfiguration
    {
        WebsiteUrl = "http://127.0.0.1:9", APIUrl = "http://127.0.0.1:9", APIClientID = "0", APIClientSecret = "0",
        SpectatorUrl = "http://127.0.0.1:9", MultiplayerUrl = "http://127.0.0.1:9", MetadataUrl = "http://127.0.0.1:9",
    };

    public override void SetHost(GameHost host)
    {
        Storage = host.GetStorage(Path.GetFullPath("profile"));
        base.SetHost(host);
    }

    protected override void LoadComplete()
    {
        base.LoadComplete();
        LocalConfig.SetValue(OsuSetting.DimLevel, 1.0);
        LocalConfig.SetValue(OsuSetting.BlurLevel, 0.0);
        LocalConfig.SetValue(OsuSetting.HitLighting, args[5] == "1");
        LocalConfig.SetValue(OsuSetting.HUDVisibilityMode, HUDVisibilityMode.Never);
        LocalConfig.SetValue(OsuSetting.ShowStoryboard, false);
        LocalConfig.SetValue(OsuSetting.FadePlayfieldWhenHealthLow, false);
        Add(stack = new OsuScreenStack { RelativeSizeAxes = Axes.Both });
        ready = true;
    }

    protected override void Update()
    {
        base.Update();
        try
        {
            if (wall.Elapsed.TotalSeconds > 560) throw new TimeoutException($"stage {stage} index {index}");
            if (!ready || !pending.IsCompleted) return;
            pending.GetAwaiter().GetResult();
            switch (stage)
            {
                case -1:
                    stage++;
                    if (args[1] != "-") pending = import();
                    break;
                case 0:
        ((OsuRulesetConfigManager)Dependencies.Get<osu.Game.Rulesets.IRulesetConfigCache>().GetConfigFor(new OsuRuleset())!)
            .SetValue(OsuRulesetSetting.HitAnimations, args[4] == "1");
                    if (args[1] != "-") SkinManager.CurrentSkinInfo.Value = imported!;
                    Console.WriteLine("skin " + SkinManager.CurrentSkin.Value.SkinInfo.PerformRead(s => s.Name) + " · " + typeof(OsuGameBase).Assembly.GetName().Version);
                    if (args.Length > 8) SelectedMods.Value = args[8..].Select(m => new OsuRuleset().CreateModFromAcronym(m)!).ToArray();
                    Beatmap.Value = new Silent(new FlatWorkingBeatmap(Path.GetFullPath(args[0])).Beatmap, Audio);
                    Ruleset.Value = new OsuRuleset().RulesetInfo;
                    var frames = JsonDocument.Parse(File.ReadAllText(args[2])).RootElement.EnumerateArray().Select(f => (osu.Game.Rulesets.Replays.ReplayFrame)new OsuReplayFrame(
                        f.GetProperty("ms").GetDouble(), new Vector2(f.GetProperty("pos")[0].GetSingle(), f.GetProperty("pos")[1].GetSingle()),
                        f.GetProperty("keys").GetInt32() != 0 ? [OsuAction.LeftButton] : [])).ToList();
                    stack.Push(player = new Run(new Score { Replay = new Replay { Frames = frames, HasReceivedAllFrames = true }, ScoreInfo = { Ruleset = Ruleset.Value, BeatmapInfo = Beatmap.Value.BeatmapInfo, Mods = SelectedMods.Value.ToArray() } }));
                    stage++;
                    break;
                case 1:
                    if (player is not { LoadedBeatmapSuccessfully: true, IsLoaded: true } || stack.CurrentScreen != player) return;
                    if (++settle < 60) return;
                    player.Prepare(args[6] == "1");
                    settle = 0;
                    if (args[6] == "judge") { stage = 11; player.Record(); Host.UpdateThread.InactiveHz = 100000; Host.UpdateThread.ActiveHz = 100000; Host.DrawThread.InactiveHz = 10; Host.DrawThread.ActiveHz = 10; clock = Math.Ceiling(player.Now); player.Go(clock); return; }
                    stage++;
                    player.Go(times[0]);
                    break;
                case 1 + 10:
                    if (Math.Abs(player!.Now - clock) > 0.01) return;
                    if (clock >= times[^1]) { File.WriteAllLines(Path.Combine(args[3], "judged.txt"), player.Log); Console.WriteLine($"{player.Log.Count} judgements · {player.Totals} · {player.Verdicts}"); Done = true; stage = 9; Host.Exit(); return; }
                    if (clock % 5000 == 0) Console.WriteLine($"{clock} at {wall.Elapsed.TotalSeconds:F1}s");
                    player.Go(++clock);
                    break;
                case 2:
                    // The playfield catches up by itself; then one more drawn frame.
                    if (Math.Abs(player!.Now - times[index]) > 0.01) return;
                    if (++settle < 5) return;
                    settle = 0;
                    pending = Shot(times[index]);
                    stage = 3;
                    break;
                case 3:
                    if (++index == times.Length)
                    {
                        Console.WriteLine($"{index} images, {player!.Verdicts}");
                        Done = true; stage = 9; Host.Exit(); return;
                    }
                    player!.Go(times[index]); stage = 2;
                    break;
            }
        }
        catch (Exception e) { Console.Error.WriteLine(e); stage = 9; pending = Task.CompletedTask; Host.Exit(); }
    }

    private osu.Game.Database.Live<osu.Game.Skinning.SkinInfo>? imported;
    private async Task import()
    {
        imported = await SkinManager.Import(new osu.Game.Database.ImportTask(Path.GetFullPath(args[1]))).ConfigureAwait(false);
        Console.WriteLine(imported == null ? "import failed" : "imported");
    }

    private async Task Shot(double ms)
    {
        using var image = await Host.TakeScreenshotAsync().ConfigureAwait(false);
        await image.SaveAsPngAsync(Path.Combine(args[3], $"{ms.ToString("00000.0", CultureInfo.InvariantCulture)}.png")).ConfigureAwait(false);
    }
}

partial class Run(Score score) : ReplayPlayer(score, new PlayerConfiguration { AllowUserInteraction = false, ShowResults = false, AllowRestart = false })
{
    protected override bool PauseOnFocusLost => false;
    public double Now => DrawableRuleset.FrameStableClock.CurrentTime;
    public string Verdicts => string.Join(" ", ScoreProcessor.Statistics.Where(s => s.Value > 0).Select(s => $"{s.Key}={s.Value}"));
    public string Totals => FormattableString.Invariant($"score={ScoreProcessor.TotalScore.Value} combo={ScoreProcessor.HighestCombo.Value} acc={ScoreProcessor.Accuracy.Value:F6} hp={HealthProcessor.Health.Value:F4}");
    public void Prepare(bool cursor)
    {
        GameplayClockContainer.Stop();
        if (!cursor && DrawableRuleset.Cursor != null) DrawableRuleset.Cursor.Alpha = 0;
    }
    public readonly List<string> Log = new();
    public void Record() => DrawableRuleset.NewResult += r => Log.Add(FormattableString.Invariant($"{r.HitObject.GetType().Name};{r.HitObject.StartTime:F3};{r.TimeAbsolute:F3};{(r.IsHit ? 1 : 0)};{r.Type}"));
    public void Go(double ms) => GameplayClockContainer.Seek(ms);
}

class Silent(IBeatmap map, osu.Framework.Audio.AudioManager audio) : WorkingBeatmap(map.BeatmapInfo, audio)
{
    protected override IBeatmap GetBeatmap() => map;
    public override osu.Framework.Graphics.Textures.Texture? GetBackground() => null;
    protected override osu.Framework.Audio.Track.Track GetBeatmapTrack() => new osu.Framework.Audio.Track.TrackVirtual(600000);
    protected override osu.Game.Skinning.ISkin? GetSkin() => null;
    public override Stream? GetStream(string storagePath) => null;
}
