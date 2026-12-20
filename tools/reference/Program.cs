using osu.Game.Beatmaps;
using osu.Game.Rulesets.Osu;
using osu.Game.Rulesets.Osu.Scoring;
using osu.Game.Rulesets.Scoring;
using osu.Game.Rulesets.Judgements;

if (args is ["--compare", var path]) {
    Environment.ExitCode = Compare.Run(path);
    return;
}

foreach (string file in args)
{
    var map = new FlatWorkingBeatmap(file).GetPlayableBeatmap(new OsuRuleset().RulesetInfo);
    var hp = new OsuHealthProcessor(map.HitObjects[0].StartTime);
    hp.ApplyBeatmap(map);
    Console.WriteLine(FormattableString.Invariant($"{Path.GetFileName(file)} drain/ms {hp.DrainRate:R}"));
    foreach (var scenario in new[] {"perfect", "first100", "firstMiss", "tailMiss"})
        new ReferenceProcessor().Run(file, map, scenario);
}

sealed class ReferenceProcessor : OsuScoreProcessor
{
    public void Run(string file, IBeatmap map, string scenario)
    {
        ApplyBeatmap(map);
        int index = 0;
        foreach (var obj in EnumerateHitObjects(map))
        {
            var max = obj.Judgement.MaxResult;
            var result = new JudgementResult(obj, obj.Judgement);
            result.Type = (scenario,index,max) switch
            {
                ("first100",0,_) => HitResult.Ok,
                ("firstMiss",0,_) => HitResult.Miss,
                ("tailMiss",_,HitResult.SliderTailHit) => HitResult.LargeTickMiss,
                _ => max
            };
            ApplyResult(result);
            index++;
        }
        Console.WriteLine($"{Path.GetFileName(file)} {scenario} {TotalScore.Value} {HighestCombo.Value} {Accuracy.Value:R}");
    }
}
