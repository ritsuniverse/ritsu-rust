using System.Text.Json;
using osu.Game.Beatmaps;
using osu.Game.Rulesets.Judgements;
using osu.Game.Rulesets.Objects;
using osu.Game.Rulesets.Osu;
using osu.Game.Rulesets.Osu.Objects;
using osu.Game.Rulesets.Osu.Objects.Drawables;
using osu.Game.Rulesets.Osu.Scoring;
using osu.Game.Rulesets.Scoring;
using osuTK;

// Headless adapter over the reference assemblies. Input routing is modelled here,
// not obtained from a running DrawableRuleset. Never consume Rust outcomes until
// the independent C# event stream has been judged.
internal static class Compare
{
    private record Frame(double ms, float[] pos, int keys)
    {
        public Vector2 Position => new(pos[0], pos[1]);
    }
    private record Event(int Object, int Part, double Time, HitObject Target, HitResult Type, int Value);

    public static int Run(string file)
    {
        using var document = JsonDocument.Parse(Console.OpenStandardInput());
        var root = document.RootElement;
        var frames = root.GetProperty("frames").Deserialize<Frame[]>()!;
        var map = new FlatWorkingBeatmap(file).GetPlayableBeatmap(new OsuRuleset().RulesetInfo);
        var objects = map.HitObjects.Cast<OsuHitObject>().ToArray();
        var windows = new OsuHitWindows();
        windows.SetDifficulty(map.Difficulty.OverallDifficulty);
        var hp = new OsuHealthProcessor(objects[0].StartTime);
        hp.ApplyBeatmap(map);
        var score = new OsuScoreProcessor();
        score.ApplyBeatmap(map);
        var events = new List<Event>();
        var presses = frames.Select((f, i) => (frame: f, mask: f.keys & ~(i == 0 ? 0 : frames[i - 1].keys)))
                            .Where(p => p.mask != 0).ToArray();
        var used = new HashSet<int>();
        int nextPress = 0;
        for (int i = 0; i < objects.Length; i++)
        {
            var obj = objects[i];
            if (obj is Spinner spinner)
            {
                var history = new SpinnerSpinHistory();
                var ticks = spinner.NestedHitObjects.ToArray();
                int awarded = 0;
                foreach (var f in Between(frames, spinner.StartTime, spinner.EndTime))
                {
                    if (f.previous.ms < spinner.StartTime || f.current.keys == 0 || f.current.ms >= spinner.EndTime) continue;
                    static float Angle(Vector2 p) => MathF.Atan2(p.Y - 192, p.X - 256);
                    float delta = Angle(f.current.Position) - Angle(f.previous.Position);
                    history.ReportDelta(f.current.ms, MathF.Atan2(MathF.Sin(delta), MathF.Cos(delta)) * 180 / MathF.PI);
                    while (awarded < ticks.Length && history.TotalRotation >= (awarded + 1) * 360)
                    {
                        var tick = ticks[awarded++];
                        events.Add(new(i, -1, f.current.ms, tick, tick.Judgement.MaxResult, 0));
                    }
                }
                double progress = spinner.SpinsRequired == 0 ? 1 : history.TotalRotation / (360 * spinner.SpinsRequired);
                AddHead(spinner, Math.Ceiling(spinner.EndTime), progress >= 1 ? HitResult.Great : progress > .9 ? HitResult.Ok : progress > .75 ? HitResult.Meh : HitResult.Miss);
                continue;
            }

            var start = obj.StartTime;
            while (nextPress < presses.Length && presses[nextPress].frame.ms < start - OsuHitWindows.MISS_WINDOW) nextPress++;
            double at = Math.Floor(start + windows.WindowFor(HitResult.Meh)) + 1;
            var result = HitResult.Miss;
            int button = 0;
            for (int j = nextPress; j < presses.Length && presses[j].frame.ms < at; j++)
            {
                var (f, mask) = presses[j];
                if (used.Contains(j) || (f.Position - obj.StackedPosition).Length > obj.Radius) continue;
                used.Add(j);
                at = f.ms;
                result = windows.ResultFor(at - start);
                if (result.IsHit()) button = mask;
                break;
            }
            if (obj is not Slider slider) { AddHead(obj, at, result); continue; }
            AddHead(slider.NestedHitObjects.OfType<SliderHeadCircle>().Single(), at, result);
            var nodes = slider.NestedHitObjects.Where(n => n is SliderRepeat or SliderTick or SliderTailCircle).ToArray();
            int node = 0;
            bool tracking = result.IsHit(), any = tracking;
            foreach (var pair in Between(frames, at, Math.Max(at, Math.Ceiling(slider.EndTime))))
            {
                var f = pair.current;
                var ball = slider.StackedPositionAt(Math.Clamp((f.ms - start) / slider.Duration, 0, 1));
                var radius = slider.Radius * (tracking ? DrawableSliderBall.FOLLOW_AREA : 1);
                if ((pair.previous.keys & ~button) == 0) button = 0;
                tracking = (button == 0 ? f.keys != 0 : (button & f.keys) != 0) && (f.Position - ball).Length <= radius;
                while (node < nodes.Length)
                {
                    var n = nodes[node];
                    bool tail = n is SliderTailCircle;
                    if (f.ms < n.StartTime - (tail ? 36 : 0) || (!tracking && f.ms < n.StartTime)) break;
                    any |= tracking;
                    events.Add(new(i, ++node, f.ms, n, tracking ? n.Judgement.MaxResult : HitResult.LargeTickMiss, tracking ? (tail ? 150 : 30) : 0));
                }
            }
            events.Add(new(i, -1, Math.Max(at, Math.Ceiling(slider.EndTime)), slider, any ? HitResult.IgnoreHit : HitResult.IgnoreMiss, 0));

            void AddHead(HitObject target, double time, HitResult type)
            {
                events.Add(new(i, 0, time, target, type, type switch { HitResult.Great => 300, HitResult.Ok => 100, HitResult.Meh => 50, _ => 0 }));
            }
        }

        var rust = root.GetProperty("judgements").EnumerateArray().ToDictionary(r => (r[0].GetInt32(), r[1].GetInt32()));
        double previous = objects[0].StartTime, end = objects[^1].GetEndTime();
        var gaps = map.Breaks.Select(b => (From: objects.Select(o => o.GetEndTime()).LastOrDefault(t => t <= b.StartTime, double.MinValue),
            To: objects.Select(o => o.StartTime).FirstOrDefault(t => t >= b.EndTime, double.MaxValue))).ToArray();
        int mismatches = 0, compared = 0;
        foreach (var e in events.OrderBy(e => e.Time))
        {
            var until = Math.Clamp(e.Time, objects[0].StartTime, end);
            var elapsed = until - previous;
            foreach (var gap in gaps) elapsed -= Math.Max(0, Math.Min(until, gap.To) - Math.Max(previous, gap.From));
            hp.Health.Value -= hp.DrainRate * Math.Max(0, elapsed);
            previous = until;
            var judgement = new JudgementResult(e.Target, e.Target.Judgement) { Type = e.Type };
            score.ApplyResult(judgement);
            hp.ApplyResult(judgement);
            if (e.Part < 0) continue;
            compared++;
            if (!rust.Remove((e.Object, e.Part), out var r))
            {
                Console.WriteLine($"#{e.Object + 1}.{e.Part} missing in Rust"); mismatches++; continue;
            }
            if (r[3].GetInt32() != e.Value || Math.Abs(r[2].GetDouble() - e.Time) > .01 ||
               Math.Abs(r[4].GetDouble() - hp.Health.Value) > .0001 || r[5].GetInt64() != score.TotalScore.Value)
            {
                mismatches++;
                if (mismatches <= 20)
                    Console.WriteLine($"#{e.Object + 1}.{e.Part} C# {e.Value}@{e.Time:F2} HP {hp.Health.Value:F5} score {score.TotalScore.Value} | Rust {r[3]}@{r[2].GetDouble():F2} HP {r[4].GetDouble():F5} score {r[5]}");
            }
        }
        mismatches += rust.Count;
        bool totals = score.TotalScore.Value == root.GetProperty("score").GetInt64() &&
            score.HighestCombo.Value == root.GetProperty("combo").GetInt32() &&
            Math.Abs(hp.DrainRate - root.GetProperty("drain").GetDouble()) < 1e-10 &&
            Math.Abs(hp.Health.Value - root.GetProperty("hp").GetDouble()) < .0001;
        Console.WriteLine($"{Path.GetFileName(file)}: {frames.Length} frames, {compared} judgements, {mismatches} mismatches, C# score {score.TotalScore.Value} combo {score.HighestCombo.Value} HP {hp.Health.Value:F5}, Rust {root.GetProperty("score")} / {root.GetProperty("combo")} / {root.GetProperty("hp").GetDouble():F5}");
        return mismatches == 0 && totals ? 0 : 1;
    }

    // Merge original input edges with integer simulation steps, holding the last position.
    private static IEnumerable<(Frame previous, Frame current)> Between(Frame[] frames, double from, double to)
    {
        int lo = 0, hi = frames.Length;
        while (lo < hi) { int m = (lo + hi) / 2; if (frames[m].ms < from) lo = m + 1; else hi = m; }
        Frame last = lo == 0 ? new Frame(0, [0, 0], 0) : frames[lo - 1];
        double tick = Math.Ceiling(from);
        while (true)
        {
            Frame current = lo < frames.Length && frames[lo].ms <= tick ? frames[lo++] : last with { ms = tick };
            if (current.ms > to) yield break;
            if (current.ms == tick) tick++;
            yield return (last, current);
            last = current;
        }
    }
}
