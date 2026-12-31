//! More worksheet functions: statistics, engineering, databases, texts and shapes of lists.
use crate::eval::{finite, to_num, to_text, Criterion, Ctx, Grid, Val, R};
use crate::formula::{self, cell_name};
use crate::value::{serial_to_date, ErrorKind, Value};
use crate::workbook::{Rect, Workbook};
use std::f64::consts::PI;
use ErrorKind::{Calc, Div0, Name, Num as NumErr, Value as Bad, NA};

pub(crate) const MORE: &[(&str, usize, usize, &str)] = &[
    ("LAMBDA", 1, 255, "lazy"), ("MAP", 2, 255, "lazy"), ("REDUCE", 2, 3, "lazy"), ("SCAN", 2, 3, "lazy"), ("BYROW", 2, 2, "lazy"), ("BYCOL", 2, 2, "lazy"), ("MAKEARRAY", 3, 3, "lazy"),
    ("EXPAND", 2, 4, "asss"), ("WRAPROWS", 2, 3, "ass"), ("WRAPCOLS", 2, 3, "ass"), ("ARRAYTOTEXT", 1, 2, "as"), ("VALUETOTEXT", 1, 2, "s"), ("TEXTSPLIT", 2, 6, "saasss"), ("TEXTBEFORE", 2, 6, "sassss"), ("TEXTAFTER", 2, 6, "sassss"),
    ("NETWORKDAYS.INTL", 2, 4, "sssa"), ("WORKDAY.INTL", 2, 4, "sssa"),
    ("ACOSH", 1, 1, "s"), ("ASINH", 1, 1, "s"), ("ATANH", 1, 1, "s"), ("COT", 1, 1, "s"), ("ACOT", 1, 1, "s"), ("CSC", 1, 1, "s"), ("SEC", 1, 1, "s"), ("COMBINA", 2, 2, "s"), ("PERMUTATIONA", 2, 2, "s"), ("FACTDOUBLE", 1, 1, "s"), ("MULTINOMIAL", 1, 255, "a"), ("SERIESSUM", 4, 4, "sssa"),
    ("MDETERM", 1, 1, "a"), ("MINVERSE", 1, 1, "a"), ("MUNIT", 1, 1, "s"), ("SUMX2MY2", 2, 2, "a"), ("SUMX2PY2", 2, 2, "a"), ("SUMXMY2", 2, 2, "a"), ("CEILING.PRECISE", 1, 2, "s"), ("ISO.CEILING", 1, 2, "s"), ("FLOOR.PRECISE", 1, 2, "s"),
    ("MAXA", 1, 255, "a"), ("MINA", 1, 255, "a"), ("STDEVA", 1, 255, "a"), ("STDEVPA", 1, 255, "a"), ("VARA", 1, 255, "a"), ("VARPA", 1, 255, "a"), ("MODE.MULT", 1, 255, "a"), ("SKEW.P", 1, 255, "a"), ("PERCENTRANK.EXC", 2, 3, "as"), ("STEYX", 2, 2, "a"), ("FISHER", 1, 1, "s"), ("FISHERINV", 1, 1, "s"),
    ("LINEST", 1, 4, "aass"), ("LOGEST", 1, 4, "aass"), ("TREND", 1, 4, "aaas"), ("GROWTH", 1, 4, "aaas"),
    ("BINOM.DIST", 4, 4, "s"), ("BINOMDIST", 4, 4, "s"), ("BINOM.INV", 3, 3, "s"), ("CRITBINOM", 3, 3, "s"), ("NEGBINOM.DIST", 4, 4, "s"), ("HYPGEOM.DIST", 5, 5, "s"), ("POISSON.DIST", 3, 3, "s"), ("POISSON", 3, 3, "s"), ("EXPON.DIST", 3, 3, "s"), ("EXPONDIST", 3, 3, "s"), ("WEIBULL.DIST", 4, 4, "s"), ("WEIBULL", 4, 4, "s"), ("LOGNORM.DIST", 4, 4, "s"), ("GAMMA.DIST", 4, 4, "s"), ("GAMMADIST", 4, 4, "s"), ("BETA.DIST", 4, 6, "s"),
    ("T.DIST", 3, 3, "s"), ("T.DIST.2T", 2, 2, "s"), ("T.DIST.RT", 2, 2, "s"), ("TDIST", 3, 3, "s"), ("T.INV", 2, 2, "s"), ("T.INV.2T", 2, 2, "s"), ("TINV", 2, 2, "s"), ("T.TEST", 4, 4, "aass"), ("TTEST", 4, 4, "aass"), ("Z.TEST", 2, 3, "as"), ("ZTEST", 2, 3, "as"),
    ("CHISQ.DIST", 3, 3, "s"), ("CHISQ.DIST.RT", 2, 2, "s"), ("CHIDIST", 2, 2, "s"), ("CHISQ.INV", 2, 2, "s"), ("CHISQ.INV.RT", 2, 2, "s"), ("CHIINV", 2, 2, "s"), ("CHISQ.TEST", 2, 2, "a"), ("CHITEST", 2, 2, "a"),
    ("F.DIST", 4, 4, "s"), ("F.DIST.RT", 3, 3, "s"), ("FDIST", 3, 3, "s"), ("F.INV", 3, 3, "s"), ("F.INV.RT", 3, 3, "s"), ("FINV", 3, 3, "s"), ("CONFIDENCE.NORM", 3, 3, "s"), ("CONFIDENCE", 3, 3, "s"), ("CONFIDENCE.T", 3, 3, "s"),
    ("GAMMA", 1, 1, "s"), ("GAMMALN", 1, 1, "s"), ("GAMMALN.PRECISE", 1, 1, "s"), ("GAUSS", 1, 1, "s"), ("PHI", 1, 1, "s"), ("ERF", 1, 2, "s"), ("ERFC", 1, 1, "s"),
    ("BIN2DEC", 1, 1, "s"), ("BIN2HEX", 1, 2, "s"), ("BIN2OCT", 1, 2, "s"), ("DEC2BIN", 1, 2, "s"), ("DEC2HEX", 1, 2, "s"), ("DEC2OCT", 1, 2, "s"), ("HEX2BIN", 1, 2, "s"), ("HEX2DEC", 1, 1, "s"), ("HEX2OCT", 1, 2, "s"), ("OCT2BIN", 1, 2, "s"), ("OCT2DEC", 1, 1, "s"), ("OCT2HEX", 1, 2, "s"),
    ("BITAND", 2, 2, "s"), ("BITOR", 2, 2, "s"), ("BITXOR", 2, 2, "s"), ("BITLSHIFT", 2, 2, "s"), ("BITRSHIFT", 2, 2, "s"), ("DELTA", 1, 2, "s"), ("GESTEP", 1, 2, "s"), ("CONVERT", 3, 3, "s"),
    ("AREAS", 1, 1, "a"), ("CELL", 1, 2, "sa"), ("DB", 4, 5, "s"), ("VDB", 5, 7, "s"), ("RRI", 3, 3, "s"), ("PDURATION", 3, 3, "s"), ("FVSCHEDULE", 2, 2, "sa"), ("ISPMT", 4, 4, "s"), ("DOLLARDE", 2, 2, "s"), ("DOLLARFR", 2, 2, "s"),
    ("DSUM", 3, 3, "asa"), ("DAVERAGE", 3, 3, "asa"), ("DCOUNT", 3, 3, "asa"), ("DCOUNTA", 3, 3, "asa"), ("DGET", 3, 3, "asa"), ("DMAX", 3, 3, "asa"), ("DMIN", 3, 3, "asa"), ("DPRODUCT", 3, 3, "asa"), ("DSTDEV", 3, 3, "asa"), ("DSTDEVP", 3, 3, "asa"), ("DVAR", 3, 3, "asa"), ("DVARP", 3, 3, "asa"),
];

fn n(x: f64) -> R<Val> { finite(x).map(Val::One) }
fn t(s: impl Into<String>) -> R<Val> { let s = s.into(); if s.chars().count() > 32_767 { Err(Bad) } else { Ok(Val::One(Value::Text(s))) } }
fn need(ok: bool) -> R<()> { if ok { Ok(()) } else { Err(NumErr) } }

/// The logarithm of the gamma function, after Lanczos.
fn gamma_ln(x: f64) -> f64 {
    const G: [f64; 9] = [0.999_999_999_999_809_9, 676.520_368_121_885_1, -1_259.139_216_722_402_8, 771.323_428_777_653_1, -176.615_029_162_140_6, 12.507_343_278_686_905, -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7];
    if x < 0.5 { return (PI / (PI * x).sin().abs()).ln() - gamma_ln(1.0 - x); }
    let x = x - 1.0;
    let t = x + 7.5;
    0.5 * (2.0 * PI).ln() + (x + 0.5) * t.ln() - t + G.iter().enumerate().skip(1).fold(G[0], |s, (i, g)| s + g / (x + i as f64)).ln()
}
/// The share of a gamma distribution below x.
fn gamma_p(a: f64, x: f64) -> f64 {
    if x <= 0.0 { return 0.0; }
    let front = (a * x.ln() - x - gamma_ln(a)).exp();
    if x < a + 1.0 {
        let (mut term, mut sum, mut k) = (1.0 / a, 1.0 / a, a);
        for _ in 0..10_000 { k += 1.0; term *= x / k; sum += term; if term.abs() < sum.abs() * 1e-16 { break; } }
        return (sum * front).min(1.0);
    }
    let mut b = x + 1.0 - a;
    let (mut c, mut d) = (1e300, 1.0 / b);
    let mut h = d;
    for i in 1..10_000 {
        let an = -f64::from(i) * (f64::from(i) - a);
        b += 2.0;
        d = 1.0 / { let v = an * d + b; if v.abs() < 1e-300 { 1e-300 } else { v } };
        c = { let v = b + an / c; if v.abs() < 1e-300 { 1e-300 } else { v } };
        h *= d * c;
        if (d * c - 1.0).abs() < 1e-16 { break; }
    }
    1.0 - front * h
}
/// The share of a beta distribution below x.
fn beta_i(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 { return 0.0; }
    if x >= 1.0 { return 1.0; }
    if x > (a + 1.0) / (a + b + 2.0) { return 1.0 - beta_i(b, a, 1.0 - x); }
    let front = (gamma_ln(a + b) - gamma_ln(a) - gamma_ln(b) + a * x.ln() + b * (1.0 - x).ln()).exp() / a;
    let small = |v: f64| if v.abs() < 1e-300 { 1e-300 } else { v };
    let (mut c, mut d) = (1.0, 1.0 / small(1.0 - (a + b) * x / (a + 1.0)));
    let mut h = d;
    for m in 1..10_000 {
        let m = f64::from(m);
        let e = m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m));
        d = 1.0 / small(1.0 + e * d); c = small(1.0 + e / c); h *= d * c;
        let e = -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0));
        d = 1.0 / small(1.0 + e * d); c = small(1.0 + e / c); h *= d * c;
        if (d * c - 1.0).abs() < 1e-16 { break; }
    }
    front * h
}
/// Where a rising function reaches p.
fn inverse(p: f64, mut lo: f64, mut hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    while f(hi) < p && hi < 1e300 { hi *= 2.0; }
    while f(lo) > p && lo < -1e-300 && lo > -1e300 { lo *= 2.0; }
    for _ in 0..400 { let m = (lo + hi) / 2.0; if m == lo || m == hi { break; } if f(m) < p { lo = m } else { hi = m } }
    (lo + hi) / 2.0
}
fn t_cdf(x: f64, df: f64) -> f64 { let tail = beta_i(df / 2.0, 0.5, df / (df + x * x)) / 2.0; if x > 0.0 { 1.0 - tail } else { tail } }
fn t_two(x: f64, df: f64) -> f64 { beta_i(df / 2.0, 0.5, df / (df + x * x)) }
fn t_inv_two(p: f64, df: f64) -> f64 { inverse(1.0 - p, 0.0, 10.0, |x| 1.0 - t_two(x, df)) }
fn f_cdf(x: f64, a: f64, b: f64) -> f64 { if x <= 0.0 { 0.0 } else { beta_i(a / 2.0, b / 2.0, a * x / (a * x + b)) } }
fn erf(x: f64) -> f64 { gamma_p(0.5, x * x).copysign(x) }
fn normal(z: f64) -> f64 { if z < 0.0 { 0.5 * (1.0 - gamma_p(0.5, z * z / 2.0)) } else { 0.5 + 0.5 * gamma_p(0.5, z * z / 2.0) } }
fn choose_ln(n: f64, k: f64) -> f64 { gamma_ln(n + 1.0) - gamma_ln(k + 1.0) - gamma_ln(n - k + 1.0) }
fn binom(k: f64, n: f64, p: f64) -> f64 {
    if k < 0.0 || k > n { return 0.0; }
    if p == 0.0 { return f64::from(u8::from(k == 0.0)); }
    if p == 1.0 { return f64::from(u8::from(k == n)); }
    (choose_ln(n, k) + k * p.ln() + (n - k) * (1.0 - p).ln()).exp()
}
fn sums(v: &[f64]) -> (f64, f64) { let m = v.iter().sum::<f64>() / v.len() as f64; (m, v.iter().map(|x| (x - m).powi(2)).sum()) }

/// Solves or inverts by elimination. Returns the determinant.
fn eliminate(a: &mut [Vec<f64>], size: usize) -> f64 {
    let mut det = 1.0;
    for i in 0..size {
        let p = (i..size).max_by(|x, y| a[*x][i].abs().total_cmp(&a[*y][i].abs())).unwrap();
        if a[p][i].abs() < 1e-300 { return 0.0; }
        if p != i { a.swap(p, i); det = -det; }
        let d = a[i][i];
        det *= d;
        a[i].iter_mut().for_each(|x| *x /= d);
        for r in 0..size { if r != i && a[r][i] != 0.0 { let f = a[r][i]; for c in 0..a[r].len() { a[r][c] -= f * a[i][c]; } } }
    }
    det
}
/// A line through points with any number of x: what each x counts, the constant, and how good it is.
struct Fit { b: Vec<f64>, c: f64, se: Vec<f64>, se_c: f64, r2: f64, se_y: f64, f: f64, df: f64, reg: f64, res: f64 }
fn fit(y: &[f64], x: &[Vec<f64>], constant: bool) -> R<Fit> {
    let (n, k) = (y.len(), x.len());
    let mid = |v: &[f64]| if constant { v.iter().sum::<f64>() / n as f64 } else { 0.0 };
    let (my, mx): (f64, Vec<f64>) = (mid(y), x.iter().map(|v| mid(v)).collect());
    let mut m: Vec<Vec<f64>> = (0..k).map(|i| (0..k).map(|j| (0..n).map(|r| (x[i][r] - mx[i]) * (x[j][r] - mx[j])).sum()).chain([(0..n).map(|r| (x[i][r] - mx[i]) * (y[r] - my)).sum()]).chain((0..k).map(|j| f64::from(u8::from(i == j)))).collect()).collect();
    if eliminate(&mut m, k) == 0.0 { return Err(NumErr); }
    let b: Vec<f64> = m.iter().map(|r| r[k]).collect();
    let c = my - b.iter().zip(&mx).map(|(b, m)| b * m).sum::<f64>();
    let res: f64 = (0..n).map(|r| (y[r] - c - (0..k).map(|i| b[i] * x[i][r]).sum::<f64>()).powi(2)).sum();
    let all: f64 = y.iter().map(|v| (v - my).powi(2)).sum();
    let df = n as f64 - k as f64 - f64::from(u8::from(constant));
    let s2 = if df > 0.0 { res / df } else { 0.0 };
    let se = (0..k).map(|i| (s2 * m[i][k + 1 + i]).max(0.0).sqrt()).collect();
    let se_c = (s2 * (1.0 / n as f64 + (0..k).map(|i| (0..k).map(|j| mx[i] * mx[j] * m[i][k + 1 + j]).sum::<f64>()).sum::<f64>())).max(0.0).sqrt();
    Ok(Fit { b, c, se, se_c, r2: if all == 0.0 { 1.0 } else { 1.0 - res / all }, se_y: s2.sqrt(), f: (all - res) / k as f64 / s2, df, reg: all - res, res })
}

/// Units by kind, with how many of the kind's own unit one is. The last part says whether prefixes such as k and m go with it.
const UNITS: &[(char, &str, f64, bool)] = &[
    ('m', "g", 1.0, true), ('m', "sg", 14_593.902_937_206_36, false), ('m', "lbm", 453.592_37, false), ('m', "u", 1.660_538_782e-24, true), ('m', "ozm", 28.349_523_125, false), ('m', "grain", 0.064_798_91, false), ('m', "cwt", 45_359.237, false), ('m', "shweight", 45_359.237, false), ('m', "uk_cwt", 50_802.345_44, false), ('m', "stone", 6_350.293_18, false), ('m', "ton", 907_184.74, false), ('m', "uk_ton", 1_016_046.908_8, false),
    ('l', "m", 1.0, true), ('l', "mi", 1_609.344, false), ('l', "Nmi", 1852.0, false), ('l', "in", 0.0254, false), ('l', "ft", 0.3048, false), ('l', "yd", 0.9144, false), ('l', "ang", 1e-10, true), ('l', "ell", 1.143, false), ('l', "ly", 9.460_730_472_580_8e15, true), ('l', "pc", 3.085_677_581_28e16, true), ('l', "parsec", 3.085_677_581_28e16, true), ('l', "Pica", 0.0254 / 72.0, false), ('l', "Picapt", 0.0254 / 72.0, false), ('l', "pica", 0.0254 / 6.0, false), ('l', "survey_mi", 1_609.347_218_694, false),
    ('t', "sec", 1.0, true), ('t', "s", 1.0, true), ('t', "min", 60.0, false), ('t', "mn", 60.0, false), ('t', "hr", 3600.0, false), ('t', "day", 86_400.0, false), ('t', "d", 86_400.0, false), ('t', "yr", 31_557_600.0, false),
    ('p', "Pa", 1.0, true), ('p', "p", 1.0, true), ('p', "atm", 101_325.0, true), ('p', "at", 101_325.0, true), ('p', "mmHg", 133.322, true), ('p', "psi", 6_894.757_293_168_36, false), ('p', "Torr", 133.322_368_421_053, false),
    ('f', "N", 1.0, true), ('f', "dyn", 1e-5, true), ('f', "dy", 1e-5, true), ('f', "lbf", 4.448_221_615_260_5, false), ('f', "pond", 9.806_65e-3, true),
    ('e', "J", 1.0, true), ('e', "e", 1e-7, true), ('e', "c", 4.184, true), ('e', "cal", 4.1868, true), ('e', "eV", 1.602_176_487e-19, true), ('e', "ev", 1.602_176_487e-19, true), ('e', "HPh", 2_684_519.537_696_17, false), ('e', "hh", 2_684_519.537_696_17, false), ('e', "Wh", 3600.0, true), ('e', "wh", 3600.0, true), ('e', "flb", 1.355_817_948_331_4, false), ('e', "BTU", 1_055.055_852_62, false), ('e', "btu", 1_055.055_852_62, false),
    ('w', "W", 1.0, true), ('w', "w", 1.0, true), ('w', "HP", 745.699_871_582_27, false), ('w', "h", 745.699_871_582_27, false), ('w', "PS", 735.498_75, false), ('g', "T", 1.0, true), ('g', "ga", 1e-4, true),
    ('v', "l", 1.0, true), ('v', "L", 1.0, true), ('v', "lt", 1.0, true), ('v', "tsp", 0.004_928_921_593_75, false), ('v', "tspm", 0.005, false), ('v', "tbs", 0.014_786_764_781_25, false), ('v', "oz", 0.029_573_529_562_5, false), ('v', "cup", 0.236_588_236_5, false), ('v', "pt", 0.473_176_473, false), ('v', "us_pt", 0.473_176_473, false), ('v', "uk_pt", 0.568_261_25, false), ('v', "qt", 0.946_352_946, false), ('v', "uk_qt", 1.136_522_5, false), ('v', "gal", 3.785_411_784, false), ('v', "uk_gal", 4.546_09, false), ('v', "barrel", 158.987_294_928, false), ('v', "bushel", 35.239_070_166_88, false),
    ('v', "m3", 1000.0, false), ('v', "m^3", 1000.0, false), ('v', "ft3", 28.316_846_592, false), ('v', "ft^3", 28.316_846_592, false), ('v', "in3", 0.016_387_064, false), ('v', "in^3", 0.016_387_064, false), ('v', "yd3", 764.554_857_984, false), ('v', "yd^3", 764.554_857_984, false), ('v', "cm3", 0.001, false), ('v', "cm^3", 0.001, false), ('v', "dm3", 1.0, false), ('v', "dm^3", 1.0, false), ('v', "mm3", 1e-6, false), ('v', "mm^3", 1e-6, false), ('v', "km3", 1e12, false), ('v', "km^3", 1e12, false),
    ('a', "m2", 1.0, false), ('a', "m^2", 1.0, false), ('a', "km2", 1e6, false), ('a', "km^2", 1e6, false), ('a', "cm2", 1e-4, false), ('a', "cm^2", 1e-4, false), ('a', "mm2", 1e-6, false), ('a', "mm^2", 1e-6, false), ('a', "ha", 1e4, true), ('a', "ar", 100.0, true), ('a', "uk_acre", 4_046.856_422_4, false), ('a', "us_acre", 4_046.872_609_874_25, false), ('a', "ft2", 0.092_903_04, false), ('a', "ft^2", 0.092_903_04, false), ('a', "in2", 6.4516e-4, false), ('a', "in^2", 6.4516e-4, false), ('a', "yd2", 0.836_127_36, false), ('a', "yd^2", 0.836_127_36, false), ('a', "mi2", 2_589_988.110_336, false), ('a', "mi^2", 2_589_988.110_336, false),
    ('i', "bit", 1.0, true), ('i', "byte", 8.0, true), ('s', "m/s", 1.0, true), ('s', "m/sec", 1.0, true), ('s', "m/h", 1.0 / 3600.0, true), ('s', "m/hr", 1.0 / 3600.0, true), ('s', "mph", 0.447_04, false), ('s', "kn", 1852.0 / 3600.0, false), ('s', "admkn", 0.514_773_333_333_333, false),
];
const PREFIXES: &[(&str, f64)] = &[("da", 1e1), ("ki", 1024.0), ("Mi", 1_048_576.0), ("Gi", 1_073_741_824.0), ("Ti", 1_099_511_627_776.0), ("Y", 1e24), ("Z", 1e21), ("E", 1e18), ("P", 1e15), ("T", 1e12), ("G", 1e9), ("M", 1e6), ("k", 1e3), ("h", 1e2), ("e", 1e1), ("d", 1e-1), ("c", 1e-2), ("m", 1e-3), ("u", 1e-6), ("n", 1e-9), ("p", 1e-12), ("f", 1e-15), ("a", 1e-18), ("z", 1e-21), ("y", 1e-24)];
fn unit(u: &str) -> R<(char, f64)> {
    if let Some(x) = UNITS.iter().find(|x| x.1 == u) { return Ok((x.0, x.2)); }
    PREFIXES.iter().find_map(|(p, by)| { let rest = u.strip_prefix(p)?; UNITS.iter().find(|x| x.1 == rest && x.3 && (by.fract() == 0.0 && p.ends_with('i')) <= (x.0 == 'i')).map(|x| (x.0, x.2 * by)) }).ok_or(NA)
}
fn degrees(u: &str, x: f64, back: bool) -> Option<f64> {
    // By way of kelvin.
    Some(match (u, back) {
        ("C" | "cel", false) => x + 273.15, ("C" | "cel", true) => x - 273.15, ("K" | "kel", _) => x,
        ("F" | "fah", false) => (x + 459.67) / 1.8, ("F" | "fah", true) => x * 1.8 - 459.67, ("Rank", false) => x / 1.8, ("Rank", true) => x * 1.8, ("Reau", false) => x * 1.25 + 273.15, ("Reau", true) => (x - 273.15) / 1.25, _ => return None,
    })
}
/// Which days are off, Monday first, from a number such as 1 (Saturday and Sunday) or a text such as 0000011.
fn weekend(v: Option<Value>) -> R<[bool; 7]> {
    let mut off = [false; 7];
    match v {
        None | Some(Value::Empty) => (off[5], off[6]) = (true, true),
        Some(Value::Text(s)) if s.len() == 7 && s.bytes().all(|b| b == b'0' || b == b'1') => { if s == "1111111" { return Err(Bad); } for (i, b) in s.bytes().enumerate() { off[i] = b == b'1'; } }
        Some(Value::Text(_)) => return Err(Bad),
        Some(v) => match to_num(&v)?.trunc() as i64 { k @ 1..=7 => { off[(k as usize + 4) % 7] = true; off[(k as usize + 5) % 7] = true; } k @ 11..=17 => off[(k as usize - 11 + 6) % 7] = true, _ => return Err(NumErr) },
    }
    Ok(off)
}
/// Text cut at any of these, longest first where several fit.
fn cut<'a>(s: &'a str, marks: &[String], loose: bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let hit = marks.iter().filter(|m| !m.is_empty()).filter_map(|m| { let part: &'a str = s[i..].char_indices().nth(m.chars().count()).map_or(&s[i..], |(k, _)| &s[i..i + k]); (part == m || loose && part.to_lowercase() == m.to_lowercase()).then_some(part.len()) }).max();
        match hit { Some(l) => { out.push((i, i + l)); i += l; } None => i += s[i..].chars().next().unwrap().len_utf8() }
    }
    out
}
fn from_base(s: &str, base: u32) -> R<i64> {
    let s = s.trim();
    if s.len() > 10 { return Err(NumErr); }
    let x = if s.is_empty() { 0 } else { i64::from_str_radix(s, base).map_err(|_| NumErr)? };
    // Ten digits with a high first one are a negative number.
    let full = i64::from(base).pow(10);
    Ok(if s.len() == 10 && x >= full / 2 { x - full } else { x })
}
fn to_base(x: i64, base: u32, places: Option<f64>) -> R<Val> {
    let full = i64::from(base).pow(10);
    if x < -full / 2 || x >= full / 2 { return Err(NumErr); }
    let mut v = if x < 0 { x + full } else { x };
    let mut s = Vec::new();
    loop { s.push(char::from_digit((v % i64::from(base)) as u32, base).unwrap().to_ascii_uppercase()); v /= i64::from(base); if v == 0 { break; } }
    if let (Some(p), false) = (places, x < 0) { let p = p.trunc(); if p < s.len() as f64 || p > 10.0 { return Err(NumErr); } while s.len() < p as usize { s.push('0'); } }
    t(s.into_iter().rev().collect::<String>())
}

impl Ctx<'_> {
    /// Numbers with texts as 0 and TRUE as 1.
    fn all_nums(&self, a: &[Val]) -> R<Vec<f64>> {
        let mut out = Vec::new();
        for v in a { for x in self.grid(v)?.v { match x { Value::Empty => {} Value::Text(_) if !matches!(v, Val::One(_)) => out.push(0.0), Value::Err(e) => return Err(e), x => out.push(to_num(&x)?) } } }
        Ok(out)
    }
    fn matrix(&self, v: &Val) -> R<Vec<Vec<f64>>> { self.grid(v)?.rows().map(|r| r.iter().map(|x| match x { Value::Num(x) => Ok(*x), Value::Err(e) => Err(*e), _ => Err(Bad) }).collect()).collect() }
    fn two(&self, a: &Val, b: &Val) -> R<Vec<(f64, f64)>> {
        let (a, b) = (self.grid(a)?, self.grid(b)?);
        if a.v.len() != b.v.len() { return Err(NA); }
        let mut out = Vec::new();
        for (x, y) in a.v.iter().zip(&b.v) { match (x, y) { (Value::Err(e), _) | (_, Value::Err(e)) => return Err(*e), (Value::Num(x), Value::Num(y)) => out.push((*x, *y)), _ => {} } }
        Ok(out)
    }
    /// Known y and x for a line, with one list for each x; and new x in the same shape.
    fn line_data(&self, a: &[Val], log: bool) -> R<(Vec<f64>, Vec<Vec<f64>>, bool)> {
        let y = self.matrix(&a[0])?;
        let down = y[0].len() == 1 || y.len() > 1 && y[0].len() > 1;
        let y: Vec<f64> = y.into_iter().flatten().collect();
        if log && y.iter().any(|v| *v <= 0.0) { return Err(NumErr); }
        let given = |v: Option<&Val>| v.filter(|v| !matches!(v, Val::One(Value::Empty))).cloned();
        let x = match given(a.get(1)) { None => vec![(1..=y.len()).map(|i| i as f64).collect()], Some(v) => { let m = self.matrix(&v)?; if m.len() * m[0].len() == y.len() { vec![m.into_iter().flatten().collect()] } else { split_x(m, down) } } };
        if x.iter().any(|v| v.len() != y.len()) { return Err(ErrorKind::Ref); }
        Ok((if log { y.iter().map(|v| v.ln()).collect() } else { y }, x, down))
    }

    pub(crate) fn call_more(&self, name: &str, a: &[Val]) -> R<Val> {
        let num = |i: usize| self.num(&a[i]);
        let opt = |i: usize, d: f64| self.num_or(a.get(i), d);
        let text = |i: usize| self.text(&a[i]);
        let flag = |i: usize, d: bool| match a.get(i) { None | Some(Val::One(Value::Empty)) => Ok(d), Some(v) => self.bool(v) };
        let grid = |h: usize, w: usize, v: Vec<Value>| Ok(Val::Grid(Grid { h: h as u32, w: w as u32, v }));
        match name {
            // ---- Shapes of lists ----
            "EXPAND" => {
                let g = self.grid(&a[0])?;
                let (h, w) = (opt(1, f64::from(g.h))?.trunc(), opt(2, f64::from(g.w))?.trunc());
                if h < f64::from(g.h) || w < f64::from(g.w) { return Err(Bad); }
                if h * w > 1e6 { return Err(NumErr); }
                let pad = a.get(3).map_or(Value::Err(NA), |v| self.one(v).unwrap_or_else(Value::Err));
                let (h, w) = (h as u32, w as u32);
                grid(h as usize, w as usize, (0..h).flat_map(|r| (0..w).map(move |c| (r, c))).map(|(r, c)| if r < g.h && c < g.w { g.at(r, c).clone() } else { pad.clone() }).collect())
            }
            "WRAPROWS" | "WRAPCOLS" => {
                let (g, k) = (self.grid(&a[0])?, num(1)?.trunc());
                if g.h > 1 && g.w > 1 { return Err(Bad); }
                need(k >= 1.0)?;
                let k = (k as usize).min(g.v.len().max(1));
                let pad = a.get(2).map_or(Value::Err(NA), |v| self.one(v).unwrap_or_else(Value::Err));
                let mut v = g.v;
                while v.len() % k != 0 { v.push(pad.clone()); }
                let g = Grid { h: (v.len() / k) as u32, w: k as u32, v };
                Ok(Val::Grid(if name == "WRAPROWS" { g } else { g.flip() }))
            }
            "VALUETOTEXT" | "ARRAYTOTEXT" => {
                let (g, strict) = (self.grid(&a[0])?, opt(1, 0.0)? != 0.0);
                let show = |v: &Value| match v { Value::Text(s) if strict => format!("\"{}\"", s.replace('"', "\"\"")), Value::Err(e) => e.as_str().into(), v => to_text(v).unwrap_or_default() };
                if name == "VALUETOTEXT" { return t(show(&g.v[0])); }
                t(if strict { format!("{{{}}}", g.rows().map(|r| r.iter().map(show).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join(";")) } else { g.v.iter().map(show).collect::<Vec<_>>().join(", ") })
            }
            "TEXTSPLIT" => {
                let marks = |i: usize| -> R<Vec<String>> { match a.get(i) { None | Some(Val::One(Value::Empty)) => Ok(vec![]), Some(v) => self.grid(v)?.v.iter().map(to_text).collect() } };
                let (s, cols, rows, skip, loose) = (text(0)?, marks(1)?, marks(2)?, flag(3, false)?, opt(4, 0.0)? != 0.0);
                if cols.iter().chain(&rows).any(String::is_empty) || cols.is_empty() && rows.is_empty() { return Err(Bad); }
                let pad = a.get(5).map_or(Value::Err(NA), |v| self.one(v).unwrap_or_else(Value::Err));
                let split = |s: &str, m: &[String]| { let mut out = Vec::new(); let mut at = 0; for (x, y) in cut(s, m, loose) { out.push(s[at..x].to_string()); at = y; } out.push(s[at..].to_string()); if skip { out.retain(|p| !p.is_empty()); } out };
                let l: Vec<Vec<String>> = split(&s, &rows).iter().map(|r| split(r, &cols)).collect();
                let w = l.iter().map(Vec::len).max().unwrap_or(0);
                if w == 0 { return Err(Calc); }
                grid(l.len(), w, l.into_iter().flat_map(|r| { let mut r: Vec<Value> = r.into_iter().map(Value::Text).collect(); r.resize(w, pad.clone()); r }).collect())
            }
            "TEXTBEFORE" | "TEXTAFTER" => {
                let (s, k, before) = (text(0)?, opt(2, 1.0)?.trunc() as i64, name == "TEXTBEFORE");
                let marks: Vec<String> = self.grid(&a[1])?.v.iter().map(to_text).collect::<R<_>>()?;
                if k == 0 { return Err(Bad); }
                if marks.iter().any(String::is_empty) { return t(if before == (k > 0) { "" } else { s.as_str() }); }
                let mut all = cut(&s, &marks, opt(3, 0.0)? != 0.0);
                if flag(4, false)? { if k > 0 { all.push((s.len(), s.len())); } else { all.insert(0, (0, 0)); } }
                let i = if k > 0 { Some(k as usize - 1) } else { all.len().checked_sub(k.unsigned_abs() as usize) };
                match i.and_then(|i| all.get(i)) { Some((x, y)) => t(if before { &s[..*x] } else { &s[*y..] }), None => a.get(5).map_or(Err(NA), |v| self.one(v).map(Val::One)) }
            }
            // ---- Dates ----
            "NETWORKDAYS.INTL" | "WORKDAY.INTL" => {
                let (x, y) = (num(0)?.floor() as i64, if name == "WORKDAY.INTL" { num(1)?.trunc() } else { num(1)?.floor() } as i64);
                let off = weekend(a.get(2).map(|v| self.one(v)).transpose()?)?;
                let days = self.holidays(a.get(3).filter(|v| !matches!(v, Val::One(Value::Empty))))?;
                let works = |d: i64| !off[(d - 2).rem_euclid(7) as usize] && days.binary_search(&d).is_err();
                if name == "NETWORKDAYS.INTL" { need((x - y).abs() < 3_000_000)?; let k = (x.min(y)..=x.max(y)).filter(|d| works(*d)).count() as f64; return n(if x > y { -k } else { k }); }
                need(y.abs() < 1_000_000)?;
                let (mut d, mut k) = (x, y);
                while k != 0 { d += y.signum(); if works(d) { k -= y.signum(); } }
                serial_to_date(d as f64).ok_or(NumErr)?;
                n(d as f64)
            }
            // ---- Numbers ----
            "ACOSH" => n(num(0)?.acosh()), "ASINH" => n(num(0)?.asinh()), "ATANH" => n(num(0)?.atanh()),
            "COT" => { let x = num(0)?; if x == 0.0 { Err(Div0) } else { n(1.0 / x.tan()) } } "CSC" => { let x = num(0)?; if x == 0.0 { Err(Div0) } else { n(1.0 / x.sin()) } } "SEC" => n(1.0 / num(0)?.cos()), "ACOT" => n(PI / 2.0 - num(0)?.atan()),
            "COMBINA" => { let (x, k) = (num(0)?.trunc(), num(1)?.trunc()); need(x >= 0.0 && k >= 0.0 && (x > 0.0 || k == 0.0))?; if k == 0.0 { n(1.0) } else { n(choose_ln(x + k - 1.0, k).exp().round()) } }
            "PERMUTATIONA" => { let (x, k) = (num(0)?.trunc(), num(1)?.trunc()); need(x >= 0.0 && k >= 0.0)?; n(x.powf(k)) }
            "FACTDOUBLE" => { let mut x = num(0)?.trunc(); need((-1.0..=300.0).contains(&x))?; let mut p = 1.0; while x > 1.0 { p *= x; x -= 2.0; } n(p) }
            "MULTINOMIAL" => { let v = self.all_nums(a)?; need(v.iter().all(|x| *x >= 0.0))?; let v: Vec<f64> = v.iter().map(|x| x.trunc()).collect(); n((gamma_ln(v.iter().sum::<f64>() + 1.0) - v.iter().map(|x| gamma_ln(x + 1.0)).sum::<f64>()).exp().round()) }
            "SERIESSUM" => { let (x, from, by) = (num(0)?, num(1)?, num(2)?); n(self.all_nums(&a[3..])?.iter().enumerate().map(|(i, c)| c * x.powf(from + by * i as f64)).sum()) }
            "MDETERM" | "MINVERSE" => {
                let mut m = self.matrix(&a[0])?;
                let k = m.len();
                if m[0].len() != k || k > 500 { return Err(Bad); }
                if name == "MDETERM" { return n(eliminate(&mut m, k)); }
                for (i, r) in m.iter_mut().enumerate() { r.extend((0..k).map(|j| f64::from(u8::from(i == j)))); }
                need(eliminate(&mut m, k).abs() > 1e-290)?;
                grid(k, k, m.into_iter().flat_map(|r| r[k..].iter().map(|x| finite(*x).unwrap_or_else(Value::Err)).collect::<Vec<_>>()).collect())
            }
            "MUNIT" => { let k = num(0)?.trunc(); if !(1.0..=1000.0).contains(&k) { return Err(Bad); } let k = k as usize; grid(k, k, (0..k * k).map(|i| Value::Num(f64::from(u8::from(i / k == i % k)))).collect()) }
            "SUMX2MY2" => n(self.two(&a[0], &a[1])?.iter().map(|(x, y)| x * x - y * y).sum()), "SUMX2PY2" => n(self.two(&a[0], &a[1])?.iter().map(|(x, y)| x * x + y * y).sum()), "SUMXMY2" => n(self.two(&a[0], &a[1])?.iter().map(|(x, y)| (x - y).powi(2)).sum()),
            "CEILING.PRECISE" | "ISO.CEILING" | "FLOOR.PRECISE" => { let (x, by) = (num(0)?, opt(1, 1.0)?.abs()); if by == 0.0 { return n(0.0); } let k: f64 = format!("{:.12e}", x / by).parse().unwrap_or(x / by); n(if name == "FLOOR.PRECISE" { k.floor() } else { k.ceil() } * by) }
            // ---- Statistics ----
            "MAXA" => n(self.all_nums(a)?.into_iter().reduce(f64::max).unwrap_or(0.0)), "MINA" => n(self.all_nums(a)?.into_iter().reduce(f64::min).unwrap_or(0.0)),
            "STDEVA" | "STDEVPA" | "VARA" | "VARPA" => { let v = self.all_nums(a)?; let k = v.len() as f64 - f64::from(u8::from(!name.contains('P'))); if v.is_empty() || k <= 0.0 { return Err(Div0); } let x = sums(&v).1 / k; n(if name.starts_with('S') { x.sqrt() } else { x }) }
            "MODE.MULT" => {
                let v = self.nums(a)?;
                let count = |x: &f64| v.iter().filter(|y| *y == x).count();
                let top = v.iter().map(count).max().unwrap_or(0);
                if top < 2 { return Err(NA); }
                let mut out: Vec<f64> = Vec::new();
                for x in &v { if count(x) == top && !out.contains(x) { out.push(*x); } }
                grid(out.len(), 1, out.into_iter().map(Value::Num).collect())
            }
            "SKEW.P" => { let v = self.nums(a)?; if v.len() < 3 { return Err(Div0); } let (m, d) = sums(&v); let s = (d / v.len() as f64).sqrt(); if s == 0.0 { return Err(Div0); } n(v.iter().map(|x| ((x - m) / s).powi(3)).sum::<f64>() / v.len() as f64) }
            "PERCENTRANK.EXC" => {
                let mut v = self.nums(&a[..1])?;
                v.sort_by(f64::total_cmp);
                let (x, digits) = (num(1)?, opt(2, 3.0)?.trunc());
                if v.is_empty() || x < v[0] || x > v[v.len() - 1] { return Err(NA); }
                let low = v.iter().filter(|y| **y < x).count();
                let at = if v.contains(&x) { low as f64 + 1.0 } else { low as f64 + (x - v[low - 1]) / (v[low] - v[low - 1]) };
                let p = 10f64.powf(digits);
                n((at / (v.len() as f64 + 1.0) * p + 1e-9).floor() / p)
            }
            "STEYX" => { let l = self.two(&a[0], &a[1])?; if l.len() < 3 { return Err(Div0); } let (y, x): (Vec<f64>, Vec<f64>) = l.into_iter().unzip(); n(fit(&y, &[x], true)?.se_y) }
            "FISHER" => { let x = num(0)?; need(x.abs() < 1.0)?; n(x.atanh()) } "FISHERINV" => n(num(0)?.tanh()),
            "LINEST" | "LOGEST" => {
                let log = name == "LOGEST";
                let (y, x, _) = self.line_data(a, log)?;
                let (constant, stats) = (flag(2, true)?, flag(3, false)?);
                let f = fit(&y, &x, constant)?;
                let e = |v: f64| Value::Num(if log { v.exp() } else { v });
                let (k, na) = (x.len() + 1, Value::Err(NA));
                let mut out: Vec<Value> = f.b.iter().rev().map(|b| e(*b)).chain([e(f.c)]).collect();
                if stats {
                    out.extend(f.se.iter().rev().map(|x| Value::Num(*x)).chain([if constant { Value::Num(f.se_c) } else { na.clone() }]));
                    for pair in [[f.r2, f.se_y], [f.f, f.df], [f.reg, f.res]] { out.extend(pair.into_iter().map(|v| finite(v).unwrap_or_else(Value::Err)).chain(std::iter::repeat_n(na.clone(), k - 2))); }
                }
                grid(if stats { 5 } else { 1 }, k, out)
            }
            "TREND" | "GROWTH" => {
                let log = name == "GROWTH";
                let (y, x, down) = self.line_data(a, log)?;
                let f = fit(&y, &x, flag(3, true)?)?;
                let given = |i: usize| a.get(i).filter(|v| !matches!(v, Val::One(Value::Empty)));
                let (h, w, new) = match given(2).or(given(1)) {
                    Some(v) => { let m = self.matrix(v)?; let (h, w) = (m.len(), m[0].len()); if x.len() == 1 { (h, w, vec![m.into_iter().flatten().collect()]) } else { let m = split_x(m, down); if down { (h, 1, m) } else { (1, w, m) } } }
                    None => { let g = self.grid(&a[0])?; (g.h as usize, g.w as usize, x) }
                };
                if new.len() != f.b.len() { return Err(ErrorKind::Ref); }
                grid(h, w, (0..new[0].len()).map(|r| { let v = f.c + f.b.iter().zip(&new).map(|(b, x)| b * x[r]).sum::<f64>(); finite(if log { v.exp() } else { v }).unwrap_or_else(Value::Err) }).collect())
            }
            "BINOM.DIST" | "BINOMDIST" => { let (k, m, p) = (num(0)?.trunc(), num(1)?.trunc(), num(2)?); need(k >= 0.0 && k <= m && (0.0..=1.0).contains(&p))?; n(if flag(3, true)? { if k == m { 1.0 } else { beta_i(m - k, k + 1.0, 1.0 - p) } } else { binom(k, m, p) }) }
            "BINOM.INV" | "CRITBINOM" => { let (m, p, goal) = (num(0)?.trunc(), num(1)?, num(2)?); need((0.0..=1e6).contains(&m) && (0.0..=1.0).contains(&p) && goal > 0.0 && goal < 1.0)?; let (mut k, mut sum) = (0.0, binom(0.0, m, p)); while sum < goal && k < m { k += 1.0; sum += binom(k, m, p); } n(k) }
            "NEGBINOM.DIST" => { let (f, s, p) = (num(0)?.trunc(), num(1)?.trunc(), num(2)?); need(f >= 0.0 && s >= 1.0 && p > 0.0 && p < 1.0)?; n(if flag(3, true)? { beta_i(s, f + 1.0, p) } else { (choose_ln(f + s - 1.0, s - 1.0) + s * p.ln() + f * (1.0 - p).ln()).exp() }) }
            "HYPGEOM.DIST" => {
                let (k, m, s, all) = (num(0)?.trunc(), num(1)?.trunc(), num(2)?.trunc(), num(3)?.trunc());
                need(k >= 0.0 && m > 0.0 && m <= all && s > 0.0 && s <= all && k <= m.min(s) && k >= (m - all + s).max(0.0) && m < 1e6)?;
                let p = |k: f64| if k < (m - all + s).max(0.0) || k > m.min(s) { 0.0 } else { (choose_ln(s, k) + choose_ln(all - s, m - k) - choose_ln(all, m)).exp() };
                n(if flag(4, true)? { (0..=k as u32).map(|i| p(f64::from(i))).sum::<f64>().min(1.0) } else { p(k) })
            }
            "POISSON.DIST" | "POISSON" => { let (k, m) = (num(0)?.trunc(), num(1)?); need(k >= 0.0 && m >= 0.0)?; if m == 0.0 { return n(f64::from(u8::from(k == 0.0 || flag(2, true)?))); } n(if flag(2, true)? { 1.0 - gamma_p(k + 1.0, m) } else { (k * m.ln() - m - gamma_ln(k + 1.0)).exp() }) }
            "EXPON.DIST" | "EXPONDIST" => { let (x, l) = (num(0)?, num(1)?); need(x >= 0.0 && l > 0.0)?; n(if flag(2, true)? { -(-l * x).exp_m1() } else { l * (-l * x).exp() }) }
            "WEIBULL.DIST" | "WEIBULL" => { let (x, k, l) = (num(0)?, num(1)?, num(2)?); need(x >= 0.0 && k > 0.0 && l > 0.0)?; let e = (-(x / l).powf(k)).exp(); n(if flag(3, true)? { 1.0 - e } else { k / l * (x / l).powf(k - 1.0) * e }) }
            "LOGNORM.DIST" => { let (x, m, s) = (num(0)?, num(1)?, num(2)?); need(x > 0.0 && s > 0.0)?; let z = (x.ln() - m) / s; n(if flag(3, true)? { normal(z) } else { (-z * z / 2.0).exp() / (x * s * (2.0 * PI).sqrt()) }) }
            "GAMMA.DIST" | "GAMMADIST" => { let (x, k, b) = (num(0)?, num(1)?, num(2)?); need(x >= 0.0 && k > 0.0 && b > 0.0)?; n(if flag(3, true)? { gamma_p(k, x / b) } else { ((k - 1.0) * x.ln() - x / b - k * b.ln() - gamma_ln(k)).exp() }) }
            "BETA.DIST" => { let (x, p, q, lo, hi) = (num(0)?, num(1)?, num(2)?, opt(4, 0.0)?, opt(5, 1.0)?); need(p > 0.0 && q > 0.0 && lo < hi && (lo..=hi).contains(&x))?; let z = (x - lo) / (hi - lo); n(if flag(3, true)? { beta_i(p, q, z) } else { (gamma_ln(p + q) - gamma_ln(p) - gamma_ln(q) + (p - 1.0) * z.ln() + (q - 1.0) * (1.0 - z).ln()).exp() / (hi - lo) }) }
            "T.DIST" => { let (x, d) = (num(0)?, num(1)?.trunc()); need(d >= 1.0)?; n(if flag(2, true)? { t_cdf(x, d) } else { (gamma_ln((d + 1.0) / 2.0) - gamma_ln(d / 2.0)).exp() / (d * PI).sqrt() * (1.0 + x * x / d).powf(-(d + 1.0) / 2.0) }) }
            "T.DIST.2T" | "TDIST" => { let (x, d) = (num(0)?, num(1)?.trunc()); need(x >= 0.0 && d >= 1.0)?; let two = t_two(x, d); let tails = if name == "TDIST" { num(2)?.trunc() } else { 2.0 }; need(tails == 1.0 || tails == 2.0)?; n(two * tails / 2.0) }
            "T.DIST.RT" => { let d = num(1)?.trunc(); need(d >= 1.0)?; n(t_cdf(-num(0)?, d)) }
            "T.INV" => { let (p, d) = (num(0)?, num(1)?.trunc()); need(p > 0.0 && p < 1.0 && d >= 1.0)?; n(if p == 0.5 { 0.0 } else if p < 0.5 { -t_inv_two(2.0 * p, d) } else { t_inv_two(2.0 * (1.0 - p), d) }) }
            "T.INV.2T" | "TINV" => { let (p, d) = (num(0)?, num(1)?.trunc()); need(p > 0.0 && p <= 1.0 && d >= 1.0)?; n(t_inv_two(p, d)) }
            "T.TEST" | "TTEST" => {
                let (tails, kind) = (num(2)?.trunc(), num(3)?.trunc());
                need((tails == 1.0 || tails == 2.0) && (1.0..=3.0).contains(&kind))?;
                let (x, d) = if kind == 1.0 {
                    let v: Vec<f64> = self.two(&a[0], &a[1])?.iter().map(|(x, y)| x - y).collect();
                    if v.len() < 2 { return Err(Div0); }
                    let (m, s) = sums(&v); let k = v.len() as f64;
                    (m / (s / (k - 1.0) / k).sqrt(), k - 1.0)
                } else {
                    let (x, y) = (self.nums(&a[..1])?, self.nums(&a[1..2])?);
                    if x.len() < 2 || y.len() < 2 { return Err(Div0); }
                    let ((mx, sx), (my, sy), p, q) = (sums(&x), sums(&y), x.len() as f64, y.len() as f64);
                    if kind == 2.0 { ((mx - my) / ((sx + sy) / (p + q - 2.0) * (1.0 / p + 1.0 / q)).sqrt(), p + q - 2.0) } else { let (u, v) = (sx / (p - 1.0) / p, sy / (q - 1.0) / q); ((mx - my) / (u + v).sqrt(), (u + v).powi(2) / (u * u / (p - 1.0) + v * v / (q - 1.0))) }
                };
                if !x.is_finite() { return Err(Div0); }
                n(t_two(x, d) * tails / 2.0)
            }
            "Z.TEST" | "ZTEST" => { let v = self.nums(&a[..1])?; if v.len() < 2 { return Err(Div0); } let (m, s) = sums(&v); let k = v.len() as f64; let sd = opt(2, (s / (k - 1.0)).sqrt())?; if sd == 0.0 { return Err(Div0); } n(1.0 - normal((m - num(1)?) / (sd / k.sqrt()))) }
            "CHISQ.DIST" => { let (x, d) = (num(0)?, num(1)?.trunc()); need(x >= 0.0 && d >= 1.0)?; n(if flag(2, true)? { gamma_p(d / 2.0, x / 2.0) } else { ((d / 2.0 - 1.0) * x.ln() - x / 2.0 - d / 2.0 * 2f64.ln() - gamma_ln(d / 2.0)).exp() }) }
            "CHISQ.DIST.RT" | "CHIDIST" => { let (x, d) = (num(0)?, num(1)?.trunc()); need(x >= 0.0 && d >= 1.0)?; n(1.0 - gamma_p(d / 2.0, x / 2.0)) }
            "CHISQ.INV" | "CHISQ.INV.RT" | "CHIINV" => { let (p, d) = (num(0)?, num(1)?.trunc()); need((0.0..=1.0).contains(&p) && d >= 1.0)?; let p = if name == "CHISQ.INV" { p } else { 1.0 - p }; need(p < 1.0)?; n(if p == 0.0 { 0.0 } else { inverse(p, 0.0, d.max(1.0), |x| gamma_p(d / 2.0, x / 2.0)) }) }
            "CHISQ.TEST" | "CHITEST" => { let (x, y) = (self.matrix(&a[0])?, self.matrix(&a[1])?); let (h, w) = (x.len(), x[0].len()); if (h, w) != (y.len(), y[0].len()) || h * w < 2 { return Err(NA); } let s: f64 = x.iter().flatten().zip(y.iter().flatten()).map(|(o, e)| (o - e).powi(2) / e).sum(); let d = if h > 1 && w > 1 { (h - 1) * (w - 1) } else { h * w - 1 } as f64; if !s.is_finite() { return Err(Div0); } n(1.0 - gamma_p(d / 2.0, s / 2.0)) }
            "F.DIST" => { let (x, p, q) = (num(0)?, num(1)?.trunc(), num(2)?.trunc()); need(x >= 0.0 && p >= 1.0 && q >= 1.0)?; n(if flag(3, true)? { f_cdf(x, p, q) } else { ((gamma_ln((p + q) / 2.0) - gamma_ln(p / 2.0) - gamma_ln(q / 2.0)) + p / 2.0 * (p / q).ln() + (p / 2.0 - 1.0) * x.ln() - (p + q) / 2.0 * (1.0 + p * x / q).ln()).exp() }) }
            "F.DIST.RT" | "FDIST" => { let (x, p, q) = (num(0)?, num(1)?.trunc(), num(2)?.trunc()); need(x >= 0.0 && p >= 1.0 && q >= 1.0)?; n(beta_i(q / 2.0, p / 2.0, q / (q + p * x))) }
            "F.INV" | "F.INV.RT" | "FINV" => { let (p, u, v) = (num(0)?, num(1)?.trunc(), num(2)?.trunc()); need((0.0..=1.0).contains(&p) && u >= 1.0 && v >= 1.0)?; let p = if name == "F.INV" { p } else { 1.0 - p }; need(p < 1.0)?; n(if p == 0.0 { 0.0 } else { inverse(p, 0.0, 10.0, |x| f_cdf(x, u, v)) }) }
            "CONFIDENCE.NORM" | "CONFIDENCE" => { let (p, s, k) = (num(0)?, num(1)?, num(2)?.trunc()); need(p > 0.0 && p < 1.0 && s > 0.0 && k >= 1.0)?; n(inverse(1.0 - p / 2.0, 0.0, 10.0, normal) * s / k.sqrt()) }
            "CONFIDENCE.T" => { let (p, s, k) = (num(0)?, num(1)?, num(2)?.trunc()); need(p > 0.0 && p < 1.0 && s > 0.0 && k >= 1.0)?; if k == 1.0 { return Err(Div0); } n(t_inv_two(p, k - 1.0) * s / k.sqrt()) }
            "GAMMA" => { let x = num(0)?; need(x > 0.0 || x.fract() != 0.0)?; let g = if x == x.trunc() && x <= 171.0 { (1..x as u32).map(f64::from).product() } else { gamma_ln(x).exp() }; n(if x < 0.0 && x.floor().rem_euclid(2.0) == 1.0 { -g } else { g }) }
            "GAMMALN" | "GAMMALN.PRECISE" => { let x = num(0)?; need(x > 0.0)?; n(gamma_ln(x)) }
            "GAUSS" => n(normal(num(0)?) - 0.5), "PHI" => { let z = num(0)?; n((-z * z / 2.0).exp() / (2.0 * PI).sqrt()) }
            "ERF" => { let x = erf(num(0)?); n(if a.len() > 1 { erf(num(1)?) - x } else { x }) }
            "ERFC" => { let x = num(0)?; n(1.0 - erf(x)) }
            // ---- Engineering ----
            "BIN2DEC" => n(from_base(&text(0)?, 2)? as f64), "OCT2DEC" => n(from_base(&text(0)?, 8)? as f64), "HEX2DEC" => n(from_base(&text(0)?, 16)? as f64),
            "BIN2HEX" | "BIN2OCT" | "DEC2BIN" | "DEC2HEX" | "DEC2OCT" | "HEX2BIN" | "HEX2OCT" | "OCT2BIN" | "OCT2HEX" => {
                let base = |s: &str| match s { "BIN" => 2, "OCT" => 8, _ => 16 };
                let x = if name.starts_with("DEC") { let x = num(0)?.trunc(); need(x.abs() < 1e13)?; x as i64 } else { from_base(&text(0)?, base(&name[..3]))? };
                to_base(x, base(&name[4..]), a.get(1).filter(|v| !matches!(v, Val::One(Value::Empty))).map(|v| self.num(v)).transpose()?)
            }
            "BITAND" | "BITOR" | "BITXOR" | "BITLSHIFT" | "BITRSHIFT" => {
                let (x, y) = (num(0)?, num(1)?);
                need((0.0..281_474_976_710_656.0).contains(&x) && x.fract() == 0.0)?;
                if name.ends_with("SHIFT") { let by = y.trunc() * if name == "BITLSHIFT" { 1.0 } else { -1.0 }; need(by.abs() <= 53.0)?; let v = (x * 2f64.powf(by)).floor(); need(v < 281_474_976_710_656.0)?; return n(v); }
                need((0.0..281_474_976_710_656.0).contains(&y) && y.fract() == 0.0)?;
                let (x, y) = (x as u64, y as u64);
                n(match name { "BITAND" => x & y, "BITOR" => x | y, _ => x ^ y } as f64)
            }
            "DELTA" => n(f64::from(u8::from(num(0)? == opt(1, 0.0)?))), "GESTEP" => n(f64::from(u8::from(num(0)? >= opt(1, 0.0)?))),
            "CONVERT" => {
                let (x, from, to) = (num(0)?, text(1)?, text(2)?);
                if let Some(k) = degrees(&from, x, false) { return n(degrees(&to, k, true).map(|v| (v * 1e10).round() / 1e10).ok_or(NA)?); }
                let ((a, p), (b, q)) = (unit(&from)?, unit(&to)?);
                if a != b { return Err(NA); }
                n(x * p / q)
            }
            // ---- Information ----
            "AREAS" => { self.area_of(&a[0])?; n(1.0) }
            "CELL" => {
                let (s, r) = if a.len() > 1 { self.area_of(&a[1])? } else { (self.sheet, Rect { r0: self.at.0, c0: self.at.1, r1: self.at.0, c1: self.at.1 }) };
                let k = (s, r.r0, r.c0);
                let wb: &Workbook = self.wb;
                match text(0)?.to_lowercase().as_str() {
                    "address" => { let c = cell_name(r.r0, r.c0); let split = c.find(|x: char| x.is_ascii_digit()).unwrap_or(0); let own = format!("${}${}", &c[..split], &c[split..]); t(if s == self.sheet { own } else { format!("{}!{own}", formula::quote_sheet(&wb.sheet_names()[s])) }) }
                    "row" => n(f64::from(r.r0 + 1)), "col" => n(f64::from(r.c0 + 1)), "contents" => Ok(Val::One(match wb.value(k) { Value::Empty => Value::Num(0.0), v => v.clone() })),
                    "type" => t(match wb.value(k) { Value::Empty => "b", Value::Text(_) => "l", _ => "v" }),
                    "width" => n((wb.sheets[s].widths.get(&r.c0).copied().unwrap_or(wb.sheets[s].col) / 7.0).round()),
                    "sheetname" | "filename" => t(format!("[Book]{}", wb.sheet_names()[s])),
                    "prefix" => t(match wb.format(k).align { Some(crate::value::Align::Right) => "\"", Some(crate::value::Align::Center) => "^", _ if matches!(wb.value(k), Value::Text(_)) => "'", _ => "" }),
                    "color" | "parentheses" => n(0.0), "protect" => n(1.0), _ => Err(Bad),
                }
            }
            // ---- Money ----
            "DB" => {
                let (cost, salvage, life, per, months) = (num(0)?, num(1)?, num(2)?, num(3)?.trunc(), opt(4, 12.0)?.trunc());
                need(cost >= 0.0 && salvage >= 0.0 && life > 0.0 && per >= 1.0 && (1.0..=12.0).contains(&months) && per <= life + if months < 12.0 { 1.0 } else { 0.0 })?;
                if cost == 0.0 { return n(0.0); }
                let rate = ((1.0 - (salvage / cost).powf(1.0 / life)) * 1000.0).round() / 1000.0;
                let mut gone = cost * rate * months / 12.0;
                if per == 1.0 { return n(gone); }
                let mut d = 0.0;
                for i in 2..=per as u32 { d = if f64::from(i) > life { (cost - gone) * rate * (12.0 - months) / 12.0 } else { (cost - gone) * rate }; gone += d; }
                n(d)
            }
            "VDB" => {
                let (cost, salvage, life, from, to, factor, stay) = (num(0)?, num(1)?, num(2)?, num(3)?, num(4)?, opt(5, 2.0)?, flag(6, false)?);
                need(cost >= 0.0 && salvage >= 0.0 && life > 0.0 && from >= 0.0 && to >= from && to <= life && factor >= 0.0 && life < 1e5)?;
                let (mut left, mut sum, mut i) = (cost, 0.0, 0.0);
                while i < to.ceil() {
                    let fast = left * factor / life;
                    let even = (left - salvage) / (life - i);
                    let d = (if stay { fast } else { fast.max(even) }).min(left - salvage).max(0.0);
                    left -= d;
                    sum += d * ((i + 1.0).min(to) - i.max(from)).max(0.0);
                    i += 1.0;
                }
                n(sum)
            }
            "RRI" => { let (k, p, f) = (num(0)?, num(1)?, num(2)?); need(k > 0.0 && p != 0.0)?; n((f / p).powf(1.0 / k) - 1.0) }
            "PDURATION" => { let (r, p, f) = (num(0)?, num(1)?, num(2)?); need(r > 0.0 && p > 0.0 && f > 0.0)?; n((f.ln() - p.ln()) / r.ln_1p()) }
            "FVSCHEDULE" => n(self.all_nums(&a[1..])?.iter().fold(num(0)?, |s, r| s * (1.0 + r))),
            "ISPMT" => { let (r, p, k, v) = (num(0)?, num(1)?, num(2)?, num(3)?); if k == 0.0 { return Err(Div0); } n(-v * r * (1.0 - p / k)) }
            "DOLLARDE" | "DOLLARFR" => { let (x, f) = (num(0)?, num(1)?.trunc()); need(f >= 0.0)?; if f == 0.0 { return Err(Div0); } let p = 10f64.powf(f.log10().ceil()); n(x.trunc() + if name == "DOLLARDE" { x.fract() * p / f } else { x.fract() * f / p }) }
            // ---- Lists with criteria ----
            "DSUM" | "DAVERAGE" | "DCOUNT" | "DCOUNTA" | "DGET" | "DMAX" | "DMIN" | "DPRODUCT" | "DSTDEV" | "DSTDEVP" | "DVAR" | "DVARP" => {
                let ((s, db), (cs, crit)) = (self.area_of(&a[0])?, self.area_of(&a[2])?);
                let col = match self.one(&a[1])? {
                    Value::Empty if matches!(name, "DCOUNT" | "DCOUNTA") => None,
                    Value::Num(k) if k >= 1.0 && k <= f64::from(db.cols()) => Some(db.c0 + k as u32 - 1),
                    Value::Text(h) => Some((db.c0..=db.c1).find(|c| self.wb.display((s, db.r0, *c)).eq_ignore_ascii_case(&h)).ok_or(Bad)?),
                    _ => return Err(Bad),
                };
                let rows = self.wb.criteria_rows(s, self.trim(s, db), cs, crit);
                let Some(col) = col else { return n(rows.len() as f64) };
                let v: Vec<&Value> = rows.iter().map(|r| self.wb.value((s, *r, col))).filter(|v| **v != Value::Empty).collect();
                if name == "DCOUNTA" { return n(v.len() as f64); }
                if name == "DGET" { return match v[..] { [] => Err(Bad), [x] => Ok(Val::One(x.clone())), _ => Err(NumErr) }; }
                let mut x = Vec::new();
                for v in v { match v { Value::Num(k) => x.push(*k), Value::Err(e) => return Err(*e), _ => {} } }
                let spread = |sample: bool| { let k = x.len() as f64 - f64::from(u8::from(sample)); if k <= 0.0 { Err(Div0) } else { Ok(sums(&x).1 / k) } };
                n(match name { "DSUM" => x.iter().sum(), "DCOUNT" => x.len() as f64, "DAVERAGE" => { if x.is_empty() { return Err(Div0); } x.iter().sum::<f64>() / x.len() as f64 } "DMAX" => x.iter().copied().reduce(f64::max).unwrap_or(0.0), "DMIN" => x.iter().copied().reduce(f64::min).unwrap_or(0.0), "DPRODUCT" => if x.is_empty() { 0.0 } else { x.iter().product() }, "DSTDEV" => spread(true)?.sqrt(), "DSTDEVP" => spread(false)?.sqrt(), "DVAR" => spread(true)?, _ => spread(false)? })
            }
            _ => Err(Name),
        }
    }
    fn area_of(&self, v: &Val) -> R<(usize, Rect)> { match v { Val::Area(s, a) => Ok((*s, *a)), Val::One(Value::Err(e)) => Err(*e), _ => Err(Bad) } }
}
fn split_x(m: Vec<Vec<f64>>, down: bool) -> Vec<Vec<f64>> { if down { (0..m[0].len()).map(|c| m.iter().map(|r| r[c]).collect()).collect() } else { m } }

impl Workbook {
    /// The rows of a list that meet a block of criteria: headings above conditions, where one row holds together and several rows are alternatives.
    pub(crate) fn criteria_rows(&self, s: usize, db: Rect, cs: usize, crit: Rect) -> Vec<u32> {
        let heads: Vec<String> = (db.c0..=db.c1).map(|c| self.display((s, db.r0, c)).to_lowercase()).collect();
        enum Test { Column(u32, Criterion), Formula(String) }
        let rows: Vec<Vec<Test>> = (crit.r0 + 1..=crit.r1).map(|r| (crit.c0..=crit.c1).filter_map(|c| {
            let v = self.value((cs, r, c)).clone();
            if v == Value::Empty { return None; }
            let head = self.display((cs, crit.r0, c)).to_lowercase();
            match heads.iter().position(|h| *h == head && !h.is_empty()) {
                Some(i) => {
                    // Text on its own means "begins with".
                    let v = match v { Value::Text(t) if !t.starts_with(['=', '<', '>']) => Value::Text(t + "*"), v => v };
                    Some(Test::Column(db.c0 + i as u32, Criterion::new(v)))
                }
                None => self.input((cs, r, c)).strip_prefix('=').map(|f| Test::Formula(f.into())),
            }
        }).collect()).collect();
        (db.r0 + 1..=db.r1).filter(|r| rows.iter().any(|row| row.iter().all(|t| match t {
            Test::Column(c, x) => x.matches(self.value((s, *r, *c))),
            Test::Formula(f) => formula::parse(&formula::shift(f, i64::from(*r) - i64::from(db.r0) - 1, 0)).is_ok_and(|e| match self.work((cs, crit.r1, crit.c0), &e) { Value::Bool(b) => b, Value::Num(x) => x != 0.0, _ => false }),
        }))).collect()
    }
}