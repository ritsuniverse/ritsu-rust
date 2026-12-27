//! Flags of countries, drawn from their shapes. Small emblems are only hinted
//! at. A country that is not here shows its code.
use super::*;
use egui::{Align2, ColorImage, Painter, TextureOptions};

/// A flag is three units wide and two high. Its shapes go one over the other:
///
/// - `h` and `v`: bands, one letter each, from the top or from the left;
/// - `q x0 y0 x1 y1`: a rectangle, `p x y x y…`: a convex shape;
/// - `o x y r`: a disc, `c x y r`: a crescent, `s x y r`: a star,
///   `l x y r`: a maple leaf, `u x y r`: the disc of Korea;
/// - `t depth`: a triangle from the left side, `d x y w h`: a diamond;
/// - `x x thickness`: an upright cross, `a thickness`: a diagonal one;
/// - `/ thickness`: a line to the top right corner;
/// - `j`: the flag of the United Kingdom in the corner.
///
/// A letter after the kind is a colour of `ink`.
#[rustfmt::skip]
const FLAGS: &[(&str, &str)] = &[
    ("country.AD", "v byr|on 1.5 1 .3"),
    ("country.AE", "h gwk|qr 0 0 .75 2"),
    ("country.AF", "v krg|ow 1.5 1 .3"),
    ("country.AL", "h r|pk 1.5 .3 1.75 .6 1.6 1.5 1.5 1.75 1.4 1.5 1.25 .6|pk .8 .6 1.5 .75 1.5 1.2 .95 1.25|pk 2.2 .6 1.5 .75 1.5 1.2 2.05 1.25"),
    ("country.AM", "h rbo"),
    ("country.AO", "h rk|cy 1.5 1 .45|sy 1.55 1 .2"),
    ("country.AR", "h cwc|od 1.5 1 .22"),
    ("country.AT", "h rwr"),
    ("country.AU", "h B|j|sw .75 1.5 .28|sw 2.25 .35 .15|sw 2.25 1.65 .15|sw 1.9 .9 .15|sw 2.6 .78 .15|sw 2.42 1.1 .08"),
    ("country.AZ", "h lrg|cw 1.42 1 .28|sw 1.62 1 .14"),
    ("country.BA", "h B|py .9 0 2.35 0 2.35 1.9|sw .8 .15 .13|sw 1.1 .55 .13|sw 1.4 .95 .13|sw 1.7 1.35 .13|sw 2 1.75 .13"),
    ("country.BB", "v byb|pk 1.42 .5 1.58 .5 1.58 1.5 1.42 1.5|pk 1.2 .65 1.3 .65 1.8 1.1 1.7 1.2 1.3 1.2 1.2 1.1"),
    ("country.BD", "h G|or 1.35 1 .6"),
    ("country.BE", "v kyr"),
    ("country.BF", "h rg|sy 1.5 1 .36"),
    ("country.BG", "h wgr"),
    ("country.BH", "h r|pw 0 0 .8 0 1.15 .2 .8 .4 0 .4|pw 0 .4 .8 .4 1.15 .6 .8 .8 0 .8|pw 0 .8 .8 .8 1.15 1 .8 1.2 0 1.2|pw 0 1.2 .8 1.2 1.15 1.4 .8 1.6 0 1.6|pw 0 1.6 .8 1.6 1.15 1.8 .8 2 0 2"),
    ("country.BJ", "h yr|qg 0 0 1.2 2"),
    ("country.BO", "h ryg|on 1.5 1 .2"),
    ("country.BR", "h g|dy 1.5 1 1.28 .82|ob 1.5 1 .5|pw 1.02 .85 1.3 .83 1.98 1.12 1.96 1.22 1.3 .95 1.01 .96"),
    ("country.BS", "h lyl|tk 1.2"),
    ("country.BW", "h cccwkkwccc"),
    ("country.BY", "h rrg|qw 0 0 .32 2|dr .16 .4 .1 .2|dr .16 1 .1 .2|dr .16 1.6 .1 .2"),
    ("country.CA", "v rwwr|lr 1.5 1 .62"),
    ("country.CD", "h l|/y .62|/r .42|sy .45 .5 .36"),
    ("country.CG", "h g|pr 3 0 3 2 0 2|/y .75"),
    ("country.CH", "h r|qw 1.3 .4 1.7 1.6|qw .9 .8 2.1 1.2"),
    ("country.CI", "v owg"),
    ("country.CL", "h wr|qb 0 0 1 1|sw .5 .5 .3"),
    ("country.CM", "v gry|sy 1.5 1 .28"),
    ("country.CN", "h r|sy .5 .5 .33|sy 1 .2 .12|sy 1.2 .42 .12|sy 1.2 .7 .12|sy 1 .92 .12"),
    ("country.CO", "h yybr"),
    ("country.CR", "h bwrrwb"),
    ("country.CU", "h bwbwb|tr 1.5|sw .48 1 .28"),
    ("country.CY", "h w|pd .95 .85 1.4 .75 2.1 .45 1.85 .95 1.4 1.15 1 1.1|pG 1.1 1.4 1.5 1.55 1.9 1.4 1.5 1.68"),
    ("country.CZ", "h wr|tb 1.5"),
    ("country.DE", "h kry"),
    ("country.DK", "h r|xw 1.1 .3"),
    ("country.DO", "h br|qr 1.5 0 3 1|qb 1.5 1 3 2|xw 1.5 .4|on 1.5 1 .13"),
    ("country.DZ", "v gw|cr 1.45 1 .5|sr 1.68 1 .22"),
    ("country.EC", "h yybr|on 1.5 .95 .3"),
    ("country.EE", "h Lkw"),
    ("country.EG", "h rwk|od 1.5 1 .22"),
    ("country.ES", "h ryyr|qR .72 .72 1.06 1.28|qw .82 .85 .96 1.05"),
    ("country.ET", "h gyr|ob 1.5 1 .48|sy 1.5 1 .36"),
    ("country.FI", "h w|xb 1.1 .5"),
    ("country.FO", "h w|xb 1.1 .5|xr 1.1 .28"),
    ("country.FR", "v bwr"),
    ("country.GA", "h gyb"),
    ("country.GB", "h b|aw .42|ar .15|xw 1.5 .66|xr 1.5 .4"),
    ("country.GE", "h w|xr 1.5 .36|qr .55 .32 .75 .62|qr .5 .37 .8 .57|qr 2.25 .32 2.45 .62|qr 2.2 .37 2.5 .57|qr .55 1.38 .75 1.68|qr .5 1.43 .8 1.63|qr 2.25 1.38 2.45 1.68|qr 2.2 1.43 2.5 1.63"),
    ("country.GH", "h ryg|sk 1.5 1 .36"),
    ("country.GL", "h wr|or 1.1 1 .6|pw .5 1 1.7 1 1.65 1.25 1.52 1.42 1.33 1.55 1.1 1.6 .87 1.55 .68 1.42 .55 1.25"),
    ("country.GM", "h rrrrrrwbbbbwgggggg"),
    ("country.GN", "v ryg"),
    ("country.GR", "h bwbwbwbwb|qb 0 0 1.11 1.11|qw .44 0 .67 1.11|qw 0 .44 1.11 .67"),
    ("country.GT", "v cwc|oe 1.5 1 .22"),
    ("country.GY", "h g|tw 3|ty 2.8|tk 1.6|tr 1.4"),
    ("country.HK", "h r|ow 1.5 .68 .2|ow 1.8 .9 .2|ow 1.69 1.26 .2|ow 1.31 1.26 .2|ow 1.2 .9 .2|or 1.5 1 .1"),
    ("country.HN", "h LwL|sL 1.5 1 .12|sL 1.15 .84 .12|sL 1.85 .84 .12|sL 1.15 1.16 .12|sL 1.85 1.16 .12"),
    ("country.HR", "h rwb|qr 1.2 .55 1.8 1.3|qw 1.35 .55 1.5 .74|qw 1.65 .55 1.8 .74|qw 1.2 .74 1.35 .93|qw 1.5 .74 1.65 .93|qw 1.35 .93 1.5 1.12|qw 1.65 .93 1.8 1.12|qw 1.2 1.12 1.35 1.3|qw 1.5 1.12 1.65 1.3"),
    ("country.HT", "h br|qw 1.15 .7 1.85 1.3|oG 1.5 1 .2"),
    ("country.HU", "h rwg"),
    ("country.ID", "h rw"),
    ("country.IE", "v gwo"),
    ("country.IL", "h w|qb 0 .18 3 .46|qb 0 1.54 3 1.82|pb 1.5 .56 1.9 1.23 1.1 1.23|pw 1.5 .72 1.76 1.15 1.24 1.15|pb 1.5 1.45 1.45 1.36 1.1 .78 1.2 .78|pb 1.5 1.45 1.9 .78 1.8 .78 1.45 1.36|qb 1.1 .78 1.9 .86"),
    ("country.IN", "h owg|ob 1.5 1 .28|ow 1.5 1 .22|ob 1.5 1 .07"),
    ("country.IQ", "h rwk|qG 1 .88 1.4 1.1|qG 1.5 .88 2 1.1"),
    ("country.IR", "h gwr|or 1.5 1 .2"),
    ("country.IS", "h b|xw 1.1 .5|xr 1.1 .25"),
    ("country.IT", "v gwr"),
    ("country.JM", "h k|pg 0 0 3 0 1.5 1|pg 0 2 3 2 1.5 1|ay .34"),
    ("country.JO", "h kwg|tr 1.4|sw .45 1 .18"),
    ("country.JP", "h w|or 1.5 1 .6"),
    ("country.KE", "h kkkkwrrrrwgggg|dR 1.5 1 .3 .7|dw 1.5 1 .08 .4"),
    ("country.KG", "h r|oy 1.5 1 .46|or 1.5 1 .24|oy 1.5 1 .17"),
    ("country.KH", "h brrb|qw 1 1.12 2 1.3|qw 1.12 .85 1.3 1.2|qw 1.7 .85 1.88 1.2|qw 1.4 .7 1.6 1.2"),
    ("country.KR", "h w|u 1.5 1 .5|pk .5 .58 .78 .2 .92 .3 .64 .68|pk 2.22 .2 2.5 .58 2.36 .68 2.08 .3|pk .5 1.42 .78 1.8 .92 1.7 .64 1.32|pk 2.22 1.8 2.5 1.42 2.36 1.32 2.08 1.7"),
    ("country.KW", "h gwr|pk 0 0 .75 .67 .75 1.33 0 2"),
    ("country.KZ", "h T|oy 1.5 .85 .34|py .95 1.05 1.5 1.42 2.05 1.05 1.5 1.55"),
    ("country.LA", "h rbbr|ow 1.5 1 .38"),
    ("country.LB", "h rwwr|pG 1.5 .55 1.85 1.05 1.15 1.05|pG 1.5 .75 2.05 1.35 .95 1.35|qG 1.43 1.3 1.57 1.46"),
    ("country.LI", "h br|od .65 .55 .22"),
    ("country.LK", "h y|qg .12 .15 .5 1.85|qo .5 .15 .88 1.85|qR 1.02 .15 2.88 1.85|oy 1.95 1 .42"),
    ("country.LR", "h rwrwrwrwrwr|qB 0 0 .91 .91|sw .45 .47 .3"),
    ("country.LT", "h ygr"),
    ("country.LU", "h rwl"),
    ("country.LV", "h RRwRR"),
    ("country.LY", "h rkkg|cw 1.42 1 .28|sw 1.65 1 .15"),
    ("country.MA", "h r|sG 1.5 1 .5|sr 1.5 1 .27"),
    ("country.MC", "h rw"),
    ("country.MD", "v byr|on 1.5 1 .3"),
    ("country.ME", "h d|qr .1 .1 2.9 1.9|od 1.5 1 .42"),
    ("country.MG", "h rg|qw 0 0 1 2"),
    ("country.MK", "h r|py 1.35 0 1.65 0 1.5 1|py 1.35 2 1.65 2 1.5 1|py 0 .8 0 1.2 1.5 1|py 3 .8 3 1.2 1.5 1|py 0 0 .4 0 1.5 1|py 3 0 2.6 0 1.5 1|py 0 2 .4 2 1.5 1|py 3 2 2.6 2 1.5 1|or 1.5 1 .44|oy 1.5 1 .36"),
    ("country.ML", "v gyr"),
    ("country.MM", "h ygr|sw 1.5 1.02 .66"),
    ("country.MN", "v rbr|qy .36 .8 .64 1.6|oy .5 .55 .14"),
    ("country.MT", "v wr|qs .2 .33 .7 .47|qs .38 .15 .52 .65"),
    ("country.MU", "h rbyg"),
    ("country.MV", "h r|qG .6 .45 2.4 1.55|cw 1.55 1 .38"),
    ("country.MX", "v gwr|on 1.5 1 .24"),
    ("country.MY", "h rwrwrwrwrwrwrw|qb 0 0 1.5 1.14|cy .6 .57 .4|sy .98 .57 .28"),
    ("country.MZ", "h gggggwkkkkkwyyyyy|tr 1.3|sy .42 1 .32"),
    ("country.NA", "h b|pg 3 0 3 2 0 2|/w .72|/r .52|oy .6 .5 .26"),
    ("country.NE", "h owg|oo 1.5 1 .24"),
    ("country.NG", "v gwg"),
    ("country.NI", "h LwL|pe 1.5 .78 1.75 1.2 1.25 1.2"),
    ("country.NL", "h rwb"),
    ("country.NO", "h r|xw 1.1 .5|xb 1.1 .25"),
    ("country.NP", "h w|pb .75 .02 2.2 1.02 .75 1.02|pb .75 .8 2.2 1.98 .75 1.98|pr .85 .2 1.93 .94 .85 .94|pr .85 .94 1.1 .94 1.95 1.88 .85 1.88|cw 1.15 .65 .16|ow 1.15 1.45 .2"),
    ("country.NZ", "h B|j|sw 2.25 .35 .2|sr 2.25 .35 .13|sw 2.25 1.6 .2|sr 2.25 1.6 .13|sw 1.9 .85 .2|sr 1.9 .85 .13|sw 2.6 .78 .2|sr 2.6 .78 .13"),
    ("country.OM", "h wrg|qr 0 0 .75 2|ow .38 .34 .15"),
    ("country.PA", "h w|qr 1.5 0 3 1|qb 0 1 1.5 2|sb .75 .5 .28|sr 2.25 1.5 .28"),
    ("country.PE", "v rwr"),
    ("country.PH", "h br|tw 1.7|oy .55 1 .22|sy .18 .32 .12|sy .18 1.68 .12|sy 1.35 1 .12"),
    ("country.PK", "h G|qw 0 0 .75 2|cw 1.85 1 .5|sw 2.12 .8 .2"),
    ("country.PL", "h wr"),
    ("country.PR", "h rwrwr|tb 1.6|sw .52 1 .3"),
    ("country.PS", "h kwg|tr 1.1"),
    ("country.PT", "h r|qG 0 0 1.2 2|oy 1.2 1 .42|or 1.2 1 .3|ow 1.2 1 .2|ob 1.2 1 .1"),
    ("country.PY", "h rwb|og 1.5 1 .24|ow 1.5 1 .16|oy 1.5 1 .08"),
    ("country.QA", "h m|pw 0 0 .8 0 1.1 .2 .8 .4 0 .4|pw 0 .4 .8 .4 1.1 .6 .8 .8 0 .8|pw 0 .8 .8 .8 1.1 1 .8 1.2 0 1.2|pw 0 1.2 .8 1.2 1.1 1.4 .8 1.6 0 1.6|pw 0 1.6 .8 1.6 1.1 1.8 .8 2 0 2"),
    ("country.RO", "v byr"),
    ("country.RS", "h rbw|oR 1.1 .95 .36|ow 1.1 .95 .24"),
    ("country.RU", "h wbr"),
    ("country.RW", "h llyg|oy 2.4 .5 .24"),
    ("country.SA", "h G|qw .6 .55 2.4 .95|qw .8 1.25 2.2 1.34"),
    ("country.SD", "h rwk|tG 1"),
    ("country.SE", "h L|xy 1.1 .4"),
    ("country.SG", "h rw|cw .6 .5 .36|ow 1.05 .28 .06|ow 1.22 .42 .06|ow 1.16 .64 .06|ow .94 .64 .06|ow .88 .42 .06"),
    ("country.SI", "h wbr|qb .6 .35 1 .95|pw .62 .85 .8 .55 .98 .85"),
    ("country.SK", "h wbr|qw .5 .45 1.3 1.5|qr .57 .52 1.23 1.43|qw .85 .6 .95 1.2|qw .72 .75 1.08 .83|qw .67 .95 1.13 1.03|qb .57 1.2 1.23 1.43"),
    ("country.SL", "h gwl"),
    ("country.SM", "h wl|od 1.5 1 .3|ow 1.5 1 .18"),
    ("country.SN", "v gyr|sg 1.5 1 .28"),
    ("country.SO", "h l|sw 1.5 1 .5"),
    ("country.SR", "h ggwrrrrwgg|sy 1.5 1 .36"),
    ("country.SV", "h bwb|og 1.5 1 .2|ow 1.5 1 .1"),
    ("country.SY", "h gwk|sr .75 1 .22|sr 1.5 1 .22|sr 2.25 1 .22"),
    ("country.TD", "v byr"),
    ("country.TG", "h gygyg|qr 0 0 1.2 1.2|sw .6 .62 .4"),
    ("country.TH", "h rwbbwr"),
    ("country.TN", "h r|ow 1.5 1 .52|cr 1.52 1 .36|sr 1.66 1 .19"),
    ("country.TR", "h r|cw 1.1 1 .5|sw 1.62 1 .25"),
    ("country.TT", "h r|pw 0 0 1.02 0 3 2 1.98 2|pk .16 0 .86 0 2.84 2 2.14 2"),
    ("country.TW", "h r|qb 0 0 1.5 1|ow .75 .5 .3|ob .75 .5 .2|ow .75 .5 .16"),
    ("country.TZ", "h g|pl 3 0 3 2 0 2|/y .8|/k .55"),
    ("country.UA", "h Ly"),
    ("country.UG", "h kyrkyr|ow 1.5 1 .33|or 1.5 1 .12"),
    ("country.US", "h rwrwrwrwrwrwr|qB 0 0 1.25 1.077|ow .2 .2 .06|ow .48 .2 .06|ow .76 .2 .06|ow 1.04 .2 .06|ow .34 .42 .06|ow .62 .42 .06|ow .9 .42 .06|ow .2 .64 .06|ow .48 .64 .06|ow .76 .64 .06|ow 1.04 .64 .06|ow .34 .86 .06|ow .62 .86 .06|ow .9 .86 .06"),
    ("country.UY", "h wbwbwbwbw|qw 0 0 1.11 1.11|oy .55 .55 .33"),
    ("country.UZ", "h llllllrwwwwwwrgggggg|cw .45 .34 .22|ow .85 .45 .05|ow 1 .45 .05|ow 1.15 .45 .05|ow 1 .3 .05|ow 1.15 .3 .05|ow 1.15 .15 .05"),
    ("country.VA", "v yw|os 2.25 1 .32|oy 2.25 .8 .12"),
    ("country.VE", "h ybr|ow 1 1.1 .06|ow 1.08 .95 .06|ow 1.22 .85 .06|ow 1.4 .78 .06|ow 1.6 .78 .06|ow 1.78 .85 .06|ow 1.92 .95 .06|ow 2 1.1 .06"),
    ("country.VN", "h r|sy 1.5 1 .6"),
    ("country.XK", "h b|pd 1.4 .75 1.65 .6 1.95 1 1.6 1.55 1.45 1.3 1.1 1|ow .95 .6 .06|ow 1.15 .48 .06|ow 1.38 .42 .06|ow 1.62 .42 .06|ow 1.85 .48 .06|ow 2.05 .6 .06"),
    ("country.YE", "h rwk"),
    ("country.ZA", "h rb|pw 0 0 .55 0 1.65 .62 3 .62 3 1.38 1.65 1.38 .55 2 0 2|pg 0 0 .3 0 1.6 .8 3 .8 3 1.2 1.6 1.2 .3 2 0 2|ty 1.15|tk .9"),
    ("country.ZM", "h g|qr 1.95 .8 2.3 2|qk 2.3 .8 2.65 2|qo 2.65 .8 3 2|po 2.05 .42 2.95 .42 2.5 .66"),
    ("country.ZW", "h gyrkryg|tw 1.2|sr .4 1 .3"),
];

fn ink(letter: u8) -> [f32; 3] {
    let hex: u32 = match letter {
        b'k' => 0x1a1a1a,
        b'r' => 0xd8262f,
        b'R' => 0x9e1b32,
        b'm' => 0x8a1538,
        b'b' => 0x1f45a5,
        b'B' => 0x0a2463,
        b'L' => 0x1a6fc4,
        b'l' => 0x3fa0dd,
        b'c' => 0x7ab8e6,
        b'T' => 0x00a9c0,
        b'g' => 0x1f9a4c,
        b'G' => 0x066a3a,
        b'e' => 0x5bb450,
        b'y' => 0xf9cf1c,
        b'd' => 0xd9a520,
        b'o' => 0xf58426,
        b'n' => 0x8d5a2b,
        b's' => 0xaeb4bb,
        _ => 0xffffff,
    };
    [hex >> 16, (hex >> 8) & 255, hex & 255].map(|part| part as f32)
}

/// Every country with a flag, as the key of its name.
pub(super) fn all() -> impl Iterator<Item = &'static str> {
    FLAGS.iter().map(|flag| flag.0)
}
/// The two letters of a key of `all`.
pub(super) fn letters(key: &'static str) -> &'static str {
    &key["country.".len()..]
}
/// The country, in the language of the player.
pub(super) fn name(country: &str) -> Option<&'static str> {
    let known = code(country);
    all().find(|key| letters(key) == known).map(tr)
}

/// Two letters, as the player writes them.
pub(super) fn code(text: &str) -> String {
    let letters = text.chars().filter(char::is_ascii_alphabetic);
    letters.take(2).collect::<String>().to_ascii_uppercase()
}

struct Shape {
    kind: u8,
    letter: u8,
    bands: &'static [u8],
    at: Vec<f32>,
}

fn shapes(text: &'static str) -> Vec<Shape> {
    let shape = |part: &'static str| {
        let mut words = part.split(' ');
        let head = words.next().unwrap_or_default().as_bytes();
        let kind = head.first().copied().unwrap_or_default();
        let bands = if matches!(kind, b'h' | b'v') {
            words.next().unwrap_or_default().as_bytes()
        } else {
            &[]
        };
        Shape {
            kind,
            letter: head.get(1).copied().unwrap_or_default(),
            bands,
            at: words.filter_map(|word| word.parse().ok()).collect(),
        }
    };
    text.split('|').map(shape).collect()
}

/// Inside a convex shape, whichever way it turns.
fn inside(corners: &[f32], x: f32, y: f32) -> bool {
    let n = corners.len() / 2;
    let corner = |i: usize| (corners[i % n * 2], corners[i % n * 2 + 1]);
    let side = |i: usize| {
        let ((ax, ay), (bx, by)) = (corner(i), corner(i + 1));
        (bx - ax) * (y - ay) - (by - ay) * (x - ax)
    };
    (0..n).all(|i| side(i) >= 0.) || (0..n).all(|i| side(i) <= 0.)
}

fn starred(x: f32, y: f32) -> bool {
    // Five points, the first one up. Its sides follow the lines between them.
    let fifth = std::f32::consts::TAU / 5.;
    let turn = x.atan2(-y).rem_euclid(fifth);
    let turn = turn.min(fifth - turn);
    let size = x.hypot(y);
    let (px, py) = (size * turn.sin(), size * turn.cos());
    // From the tip (0, 1) to the notch between two points.
    let notch = 0.382;
    let (nx, ny) = (notch * (fifth * 0.5).sin(), notch * (fifth * 0.5).cos());
    nx * (py - 1.) - (ny - 1.) * px <= 0.
}

/// Half of the outline of the leaf, from its tip to its stem.
const LEAF: [(f32, f32); 12] = [
    (0., -1.),
    (0.2, -0.65),
    (0.4, -0.75),
    (0.32, -0.2),
    (0.58, -0.45),
    (0.66, -0.3),
    (0.95, -0.35),
    (0.85, -0.05),
    (0.98, 0.05),
    (0.45, 0.45),
    (0.5, 0.62),
    (0.06, 0.55),
];
fn leafy(x: f32, y: f32) -> bool {
    let x = x.abs();
    if x < 0.06 && (0.5..1.).contains(&y) {
        return true;
    }
    let corners = LEAF.iter().chain([&(0., 0.55)]);
    let next = LEAF.iter().chain([&(0., 0.55)]).cycle().skip(1);
    let crossed = corners.zip(next).filter(|((ax, ay), (bx, by))| {
        (*ay > y) != (*by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax
    });
    crossed.count() % 2 == 1
}

fn british(x: f32, y: f32) -> [f32; 3] {
    let (dx, dy) = ((x - 1.5).abs(), (y - 1.).abs());
    let across = (dx * 2. - dy * 3.).abs() / 13_f32.sqrt();
    if dx < 0.2 || dy < 0.2 {
        ink(b'r')
    } else if dx < 0.33 || dy < 0.33 {
        ink(b'w')
    } else if across < 0.075 {
        ink(b'r')
    } else if across < 0.21 {
        ink(b'w')
    } else {
        ink(b'b')
    }
}

impl Shape {
    fn at(&self, i: usize) -> f32 {
        self.at.get(i).copied().unwrap_or_default()
    }
    /// The colour it gives to a point.
    fn colour(&self, x: f32, y: f32) -> Option<[f32; 3]> {
        let band = |part: f32| {
            let last = self.bands.len().saturating_sub(1);
            let at = (part * self.bands.len() as f32) as usize;
            self.bands.get(at.min(last)).map(|letter| ink(*letter))
        };
        // From the centre of the round ones, for a radius of 1.
        let (rx, ry) = (
            (x - self.at(0)) / self.at(2).max(0.01),
            (y - self.at(1)) / self.at(2).max(0.01),
        );
        let on = match self.kind {
            b'h' => return band(y / 2.),
            b'v' => return band(x / 3.),
            b'j' => return (x < 1.5 && y < 1.).then(|| british(x * 2., y * 2.)),
            b'u' => {
                if rx.hypot(ry) > 1. {
                    return None;
                }
                // Turned a little, like on the flag.
                let (sin, cos) = 0.588_f32.sin_cos();
                let (a, b) = (rx * cos + ry * sin, ry * cos - rx * sin);
                let red = if (a + 0.5).hypot(b) < 0.5 {
                    true
                } else {
                    b < 0. && (a - 0.5).hypot(b) >= 0.5
                };
                return Some(ink(if red { b'r' } else { b'b' }));
            }
            b'q' => (self.at(0)..self.at(2)).contains(&x) && (self.at(1)..self.at(3)).contains(&y),
            b'p' => inside(&self.at, x, y),
            b'o' => rx.hypot(ry) <= 1.,
            b'c' => rx.hypot(ry) <= 1. && (rx - 0.26).hypot(ry) > 0.8,
            b's' => rx.hypot(ry) <= 1. && starred(rx, ry),
            b'l' => leafy(rx, ry),
            b't' => x <= self.at(0) * (1. - (y - 1.).abs()),
            b'd' => (x - self.at(0)).abs() / self.at(2) + (y - self.at(1)).abs() / self.at(3) <= 1.,
            b'x' => {
                let half = self.at(1) * 0.5;
                (x - self.at(0)).abs() < half || (y - 1.).abs() < half
            }
            b'a' => {
                let (dx, dy) = ((x - 1.5).abs(), (y - 1.).abs());
                (dx * 2. - dy * 3.).abs() / 13_f32.sqrt() < self.at(0) * 0.5
            }
            b'/' => (x * 2. + y * 3. - 6.).abs() / 13_f32.sqrt() < self.at(0) * 0.5,
            _ => false,
        };
        on.then(|| ink(self.letter))
    }
}

/// The flag on this many pixels, with round corners.
fn drawn(text: &'static str, size: [usize; 2]) -> ColorImage {
    /// Points in a pixel, on each side.
    const FINE: usize = 4;
    let shapes = shapes(text);
    let [w, h] = size.map(|side| side as f32);
    let round = h * 0.16;
    let mut pixels = Vec::with_capacity(size[0] * size[1]);
    for i in 0..size[0] * size[1] {
        let (mut sum, mut seen) = ([0.; 3], 0.);
        for n in 0..FINE * FINE {
            let part = |n: usize| (n as f32 + 0.5) / FINE as f32;
            let x = (i % size[0]) as f32 + part(n % FINE);
            let y = (i / size[0]) as f32 + part(n / FINE);
            let dx = (round - x).max(x - w + round).max(0.);
            let dy = (round - y).max(y - h + round).max(0.);
            if dx.hypot(dy) > round {
                continue;
            }
            let (x, y) = (x / w * 3., y / h * 2.);
            let top = shapes.iter().rev().find_map(|shape| shape.colour(x, y));
            if let Some(colour) = top {
                seen += 1.;
                for (sum, part) in sum.iter_mut().zip(colour) {
                    *sum += part;
                }
            }
        }
        let all = (FINE * FINE) as f32;
        let [r, g, b] = sum.map(|part| (part / all).round() as u8);
        let alpha = (seen / all * 255_f32).round() as u8;
        pixels.push(Color32::from_rgba_premultiplied(r, g, b, alpha));
    }
    ColorImage { size, pixels }
}

pub(super) fn paint(p: &Painter, rect: Rect, country: &str) {
    let known = code(country);
    let flag = FLAGS.iter().find(|flag| letters(flag.0) == known);
    let Some(&(key, text)) = flag else {
        let shape = Panel::new(super::veil(super::BACK, 18)).rounded(rect.height() * 0.18);
        shape
            .border(rect.height() * 0.07, super::veil(super::BACK, 80))
            .paint(p, Region::new(rect));
        if !known.is_empty() {
            let label = Label::new(rect.height() * 0.62, TEXT).bold();
            label.at(p, rect.center(), Align2::CENTER_CENTER, &known);
        }
        return;
    };
    // One pixel of the picture on each pixel of the screen.
    let ctx = p.ctx();
    let scale = ctx.pixels_per_point();
    let snap = |x: f32| (x * scale).round() / scale;
    let size = [rect.width(), rect.height()].map(|side| ((side * scale).round() as usize).max(1));
    let id = Id::new(("flag", key, size));
    let picture = ctx.data(|d| d.get_temp::<TextureHandle>(id));
    let picture = picture.unwrap_or_else(|| {
        let picture = crate::load_texture(ctx, key, drawn(text, size), TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, picture.clone()));
        picture
    });
    let place = Rect::from_min_size(
        pos2(snap(rect.left()), snap(rect.top())),
        vec2(size[0] as f32, size[1] as f32) / scale,
    );
    let whole = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
    p.image(picture.id(), place, whole, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_country_is_two_letters() {
        assert_eq!(code(" fr"), "FR");
        assert_eq!(code("Germany"), "GE");
        assert_eq!(code("1"), "");
    }

    #[test]
    fn every_flag_covers_its_place_and_has_a_name() {
        let mut seen = std::collections::HashSet::new();
        for (key, text) in FLAGS {
            assert!(seen.insert(key), "{key} twice");
            assert_ne!(tr(key), *key);
            let image = drawn(text, [36, 24]);
            let middle = &image.pixels[36 * 12..36 * 13];
            assert!(middle.iter().all(|pixel| pixel.a() == 255), "{key}");
            assert_eq!(image.pixels[0].a(), 0, "{key} has square corners");
        }
        assert!(FLAGS.len() > 140);
    }

    #[test]
    fn known_flags_have_their_colours() {
        let at = |code: &str, x: f32, y: f32| {
            let flag = FLAGS.iter().find(|f| letters(f.0) == code).unwrap();
            let shapes = shapes(flag.1);
            shapes.iter().rev().find_map(|s| s.colour(x, y)).unwrap()
        };
        assert_eq!(at("FR", 0.2, 1.), ink(b'b'));
        assert_eq!(at("FR", 2.8, 1.), ink(b'r'));
        assert_eq!(at("JP", 1.5, 1.), ink(b'r'));
        assert_eq!(at("JP", 0.3, 0.3), ink(b'w'));
        assert_eq!(at("CN", 0.5, 0.5), ink(b'y'));
        assert_eq!(at("CN", 0.5, 0.15), ink(b'r'));
        assert_eq!(at("CA", 1.5, 1.), ink(b'r'));
        assert_eq!(at("CA", 1., 0.5), ink(b'w'));
        assert_eq!(at("KR", 1.5, 0.7), ink(b'r'));
        assert_eq!(at("KR", 1.5, 1.3), ink(b'b'));
        assert_eq!(at("GB", 1.5, 1.), ink(b'r'));
    }

    /// `cargo test -p ritsu-client flags -- --ignored` puts them all in a file.
    #[test]
    #[ignore = "writes a picture to look at"]
    fn all_of_them_on_a_page() {
        let (across, w, h) = (15, 90, 60);
        let down = FLAGS.len().div_ceil(across);
        let size = ((across * (w + 10)) as u32, (down * (h + 10)) as u32);
        let mut page = image::RgbaImage::from_pixel(size.0, size.1, image::Rgba([40; 4]));
        for (i, (_, text)) in FLAGS.iter().enumerate() {
            let flag = drawn(text, [w, h]);
            for (n, pixel) in flag.pixels.iter().enumerate() {
                let x = i % across * (w + 10) + n % w;
                let y = i / across * (h + 10) + n / w;
                page.put_pixel(x as u32, y as u32, image::Rgba(pixel.to_array()));
            }
        }
        page.save("../../target/flags.png").unwrap();
    }
}
