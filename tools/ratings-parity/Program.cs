using osu.Game.Beatmaps;
using osu.Game.Beatmaps.Legacy;
using osu.Game.Rulesets.Osu;
using osu.Game.Rulesets.Osu.Difficulty;
using osu.Game.Rulesets.Scoring;
using osu.Game.Scoring;
using static osu.Game.Beatmaps.Legacy.LegacyMods;

if (args.Length != 2)
    throw new ArgumentException("Expected maps.txt and a new output TSV path.");

var paths = File.ReadAllLines(args[0]);
if (paths.Length == 0 || paths.Any(string.IsNullOrWhiteSpace))
    throw new InvalidDataException("Expected one standard beatmap path per line.");

var variants = from speed in new[] { None, DoubleTime, HalfTime }
               from stats in new[] { None, HardRock, Easy }
               from sight in new[] { None, Hidden, Flashlight, Hidden | Flashlight }
               select speed | stats | sight;

var results = new string[paths.Length][];
int completed = 0;
Parallel.For(0, paths.Length, new ParallelOptions { MaxDegreeOfParallelism = 6 }, index =>
{
    var map = new FlatWorkingBeatmap(paths[index]);
    if (map.BeatmapInfo.Ruleset.OnlineID != 0)
        throw new InvalidDataException($"Map {index} is not standard.");

    var osu = new OsuRuleset();
    results[index] = variants.Select(bits =>
    {
        var mods = osu.ConvertFromLegacyMods(bits).ToArray();
        var attributes = (OsuDifficultyAttributes)osu.CreateDifficultyCalculator(map).Calculate(mods);
        // Perfect lazer score. Miss counters default to zero in OsuPerformanceCalculator.
        var score = new ScoreInfo
        {
            Ruleset = osu.RulesetInfo,
            BeatmapInfo = map.BeatmapInfo,
            Mods = mods,
            Accuracy = 1,
            MaxCombo = attributes.MaxCombo,
            Statistics = new Dictionary<HitResult, int>
            {
                [HitResult.Great] = attributes.HitCircleCount + attributes.SliderCount + attributes.SpinnerCount,
                [HitResult.SliderTailHit] = attributes.SliderCount,
            },
        };
        var perfect = (OsuPerformanceAttributes)osu.CreatePerformanceCalculator().Calculate(score, attributes);
        double pp = perfect.Total;
        // A second, reproducible score with one 100, remaining 300s and full combo.
        int count = score.Statistics[HitResult.Great];
        score.Statistics[HitResult.Great] = count - 1;
        score.Statistics[HitResult.Ok] = 1;
        int largeTicks = attributes.MaxCombo - count - attributes.SliderCount;
        score.Statistics[HitResult.LargeTickHit] = largeTicks;
        double maxWeight = 300.0 * count + 150.0 * attributes.SliderCount + 30.0 * largeTicks;
        score.Accuracy = (maxWeight - 200) / maxWeight;
        double imperfect = osu.CreatePerformanceCalculator().Calculate(score, attributes).Total;
        // Synthetic half-combo scores isolate a missed object and a missed large tick.
        score.MaxCombo = attributes.MaxCombo / 2;
        score.Statistics[HitResult.Ok] = 0;
        score.Statistics[HitResult.Miss] = 1;
        score.Accuracy = (maxWeight - 300) / maxWeight;
        double oneMiss = osu.CreatePerformanceCalculator().Calculate(score, attributes).Total;

        // Maps without ticks or repeats keep the perfect score in this column.
        double sliderBreak = pp;
        if (largeTicks > 0)
        {
            score.Statistics[HitResult.Great] = count;
            score.Statistics[HitResult.Miss] = 0;
            score.Statistics[HitResult.LargeTickHit] = largeTicks - 1;
            score.Statistics[HitResult.LargeTickMiss] = 1;
            score.Accuracy = (maxWeight - 30) / maxWeight;
            sliderBreak = osu.CreatePerformanceCalculator().Calculate(score, attributes).Total;
        }

        // Keep non-finite break results visible for diagnosis on degenerate maps.
        if (!double.IsFinite(oneMiss) || !double.IsFinite(sliderBreak))
            Console.Error.WriteLine($"Map {index}, mods {bits}, combo {attributes.MaxCombo}, one_miss {oneMiss}, slider_break {sliderBreak}.");

        if (!double.IsFinite(imperfect)
            || !double.IsFinite(pp) || !double.IsFinite(attributes.StarRating) || attributes.MaxCombo <= 0)
            throw new InvalidDataException($"Invalid result for map {index}, mods {bits}.");

        return FormattableString.Invariant($"{index}\t{(int)bits}\t{attributes.StarRating:R}\t{pp:R}\t{attributes.MaxCombo}\t{attributes.AimDifficulty:R}\t{attributes.SpeedDifficulty:R}\t{attributes.ReadingDifficulty:R}\t{attributes.FlashlightDifficulty:R}\t{perfect.Aim:R}\t{perfect.Speed:R}\t{perfect.Reading:R}\t{perfect.Accuracy:R}\t{imperfect:R}\t{oneMiss:R}\t{sliderBreak:R}");
    }).ToArray();
    int count = Interlocked.Increment(ref completed);
    if (count % 25 == 0 || count == paths.Length)
        Console.Error.WriteLine($"{count}/{paths.Length}");
});

using var output = new StreamWriter(File.Open(args[1], FileMode.CreateNew, FileAccess.Write));
output.WriteLine("index\tmods\tstars\tpp\tcombo\taim\tspeed\treading\tflashlight\tpp_aim\tpp_speed\tpp_reading\tpp_acc\tone_ok\tone_miss\tslider_break");
foreach (var row in results.SelectMany(rows => rows))
    output.WriteLine(row);
