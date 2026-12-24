using osu.Game.Beatmaps;
using osu.Game.Rulesets.Mods;
using osu.Game.Rulesets.Osu;
using osu.Game.Rulesets.Osu.Mods;
using osu.Game.Rulesets.Osu.Objects;

var cases = new (string id, Mod mod)[] {
    ("HST", new OsuModHalfStream { TransformationVersion = { Value = 2 }, MinimumStreamLength = { Value = 6 } }),
    ("NL", new OsuModNoSliding()),
    ("NL1", new OsuModNoSliding { Conversion = { Value = OsuModNoSliding.SliderConversion.HeadOnly } }),
    ("NL2", new OsuModNoSliding { Conversion = { Value = OsuModNoSliding.SliderConversion.HeadAndTail } }),
    ("RSL", new OsuModReversedSliders()),
    ("SA", new OsuModSpacingAdjust { ObjectSpacing = { Value = 1.5f } }),
    ("SOT", new OsuModSpacingOvertime { StartSpacing = { Value = 0.8f }, EndSpacing = { Value = 1.2f } }),
    ("CG", new OsuModCircleGeneration()),
};
using var output = new StreamWriter("expected.txt");
foreach (var (id, mod) in cases)
{
    var map = new FlatWorkingBeatmap(Path.GetFullPath("sample.osu")).GetPlayableBeatmap(new OsuRuleset().RulesetInfo, new[] { mod });
    foreach (var o in map.HitObjects.Cast<OsuHitObject>())
    {
        double end = o is Slider slider ? slider.EndTime : o.StartTime;
        var p = o.StackedPosition;
        output.WriteLine(FormattableString.Invariant($"{id} {o.GetType().Name} {o.StartTime:R} {end:R} {p.X:R} {p.Y:R} {o.IndexInCurrentCombo+1}"));
    }
}
