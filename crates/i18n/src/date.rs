//! Long dates ("26 November 2026"), matching `toLocaleDateString(intlTag, { day: "numeric",
//! month: "long", year: "numeric" })` for the 20 locales (CLDR patterns and month names as Node's
//! ICU writes them; Polish, Greek and Russian use the genitive month).

use super::locales::Locale;

fn pattern_and_months(locale: Locale) -> (&'static str, [&'static str; 12]) {
    match locale {
        Locale::En => ("{day} {month} {year}", ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]),
        Locale::Fr => ("{day} {month} {year}", ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"]),
        Locale::De => ("{day}. {month} {year}", ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"]),
        Locale::Es | Locale::Es419 => ("{day} de {month} de {year}", ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"]),
        Locale::Pt => ("{day} de {month} de {year}", ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"]),
        Locale::It => ("{day} {month} {year}", ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"]),
        Locale::Nl => ("{day} {month} {year}", ["januari", "februari", "maart", "april", "mei", "juni", "juli", "augustus", "september", "oktober", "november", "december"]),
        Locale::Da => ("{day}. {month} {year}", ["januar", "februar", "marts", "april", "maj", "juni", "juli", "august", "september", "oktober", "november", "december"]),
        Locale::Sv => ("{day} {month} {year}", ["januari", "februari", "mars", "april", "maj", "juni", "juli", "augusti", "september", "oktober", "november", "december"]),
        Locale::Nb => ("{day}. {month} {year}", ["januar", "februar", "mars", "april", "mai", "juni", "juli", "august", "september", "oktober", "november", "desember"]),
        Locale::Pl => ("{day} {month} {year}", ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"]),
        Locale::Tr => ("{day} {month} {year}", ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"]),
        Locale::El => ("{day} {month} {year}", ["Ιανουαρίου", "Φεβρουαρίου", "Μαρτίου", "Απριλίου", "Μαΐου", "Ιουνίου", "Ιουλίου", "Αυγούστου", "Σεπτεμβρίου", "Οκτωβρίου", "Νοεμβρίου", "Δεκεμβρίου"]),
        Locale::Ru => ("{day} {month} {year} г.", ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"]),
        Locale::Ar => ("{day} {month} {year}", ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"]),
        Locale::Id => ("{day} {month} {year}", ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"]),
        Locale::Ja | Locale::Zh => ("{year}年{month}月{day}日", ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"]),
        Locale::Ko => ("{year}년 {month} {day}일", ["1월", "2월", "3월", "4월", "5월", "6월", "7월", "8월", "9월", "10월", "11월", "12월"]),
    }
}

/// "26 November 2026" in `locale`. `month` is 1 to 12.
pub fn format_long_date(locale: Locale, year: i32, month: u32, day: u32) -> String {
    let (pattern, months) = pattern_and_months(locale);
    let month_name = months[(month.clamp(1, 12) - 1) as usize];
    pattern
        .replace("{day}", &day.to_string())
        .replace("{month}", month_name)
        .replace("{year}", &year.to_string())
}

/// Pattern, short months and the 12-hour clock's day periods (None: 24 hours), as Node's ICU writes
/// `toLocaleString(intlTag, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })`.
type ShortFormat = (&'static str, [&'static str; 12], Option<[&'static str; 2]>);

fn short_format(locale: Locale) -> ShortFormat {
    match locale {
        Locale::En => ("{day} {month}, {hour}:{minute}", ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec"], None),
        Locale::Fr => ("{day} {month}, {hour}:{minute}", ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."], None),
        Locale::De => ("{day}. {month}, {hour}:{minute}", ["Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sept.", "Okt.", "Nov.", "Dez."], None),
        Locale::Es => ("{day} {month}, {hour}:{minute}", ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"], None),
        Locale::Es419 => ("{day} {month}, {hour}:{minute}\u{202f}{dayPeriod}", ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"], Some(["a.m.", "p.m."])),
        Locale::Pt => ("{day}/{month}, {hour}:{minute}", ["01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12"], None),
        Locale::It => ("{day} {month}, {hour}:{minute}", ["gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic"], None),
        Locale::Nl => ("{day} {month}, {hour}:{minute}", ["jan", "feb", "mrt", "apr", "mei", "jun", "jul", "aug", "sep", "okt", "nov", "dec"], None),
        Locale::Da => ("{day}. {month}, {hour}.{minute}", ["jan.", "feb.", "mar.", "apr.", "maj", "jun.", "jul.", "aug.", "sep.", "okt.", "nov.", "dec."], None),
        Locale::Sv => ("{day} {month} {hour}:{minute}", ["jan.", "feb.", "mars", "apr.", "maj", "juni", "juli", "aug.", "sep.", "okt.", "nov.", "dec."], None),
        Locale::Nb => ("{day}. {month}, {hour}:{minute}", ["jan.", "feb.", "mars", "apr.", "mai", "juni", "juli", "aug.", "sep.", "okt.", "nov.", "des."], None),
        Locale::Pl => ("{day} {month}, {hour}:{minute}", ["sty", "lut", "mar", "kwi", "maj", "cze", "lip", "sie", "wrz", "paź", "lis", "gru"], None),
        Locale::Tr => ("{day} {month} {hour}:{minute}", ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"], None),
        Locale::El => ("{day} {month}, {hour}:{minute}\u{202f}{dayPeriod}", ["Ιαν", "Φεβ", "Μαρ", "Απρ", "Μαΐ", "Ιουν", "Ιουλ", "Αυγ", "Σεπ", "Οκτ", "Νοε", "Δεκ"], Some(["π.μ.", "μ.μ."])),
        Locale::Ru => ("{day} {month}, {hour}:{minute}", ["янв.", "февр.", "мар.", "апр.", "мая", "июн.", "июл.", "авг.", "сент.", "окт.", "нояб.", "дек."], None),
        Locale::Ar => ("{day} {month}\u{60c} {hour}:{minute} {dayPeriod}", ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"], Some(["ص", "م"])),
        Locale::Id => ("{day} {month}, {hour}.{minute}", ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"], None),
        Locale::Ja | Locale::Zh => ("{month}月{day}日 {hour}:{minute}", ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"], None),
        Locale::Ko => ("{month} {day}일 {dayPeriod} {hour}:{minute}", ["1월", "2월", "3월", "4월", "5월", "6월", "7월", "8월", "9월", "10월", "11월", "12월"], Some(["오전", "오후"])),
    }
}

/// "7 Dec, 16:19" in `locale` (day, short month and time, no year). `month` is 1 to 12, `hour` 0 to 23.
pub fn format_short_date_time(locale: Locale, month: u32, day: u32, hour: u32, minute: u32) -> String {
    let (pattern, months, periods) = short_format(locale);
    let (hour, period) = match periods {
        Some(p) => (if hour.is_multiple_of(12) { 12 } else { hour % 12 }, p[usize::from(hour >= 12)]),
        None => (hour, ""),
    };
    pattern
        .replace("{day}", &day.to_string())
        .replace("{month}", months[(month.clamp(1, 12) - 1) as usize])
        .replace("{hour}", &format!("{hour:02}"))
        .replace("{minute}", &format!("{minute:02}"))
        .replace("{dayPeriod}", period)
}

/// The date part of an ISO date or date-time ("2026-11-26", "2026-11-26T12:00:00Z") as
/// (year, month, day). The time zone is ignored: release dates are shown as GitHub dates them.
pub fn parse_iso_date(iso: &str) -> Option<(i32, u32, u32)> {
    let date = iso.get(..10)?;
    let mut parts = date.split('-');
    let y = parts.next()?.parse().ok()?;
    let m = parts.next()?.parse().ok()?;
    let d = parts.next()?.parse().ok()?;
    ((1..=12).contains(&m) && (1..=31).contains(&d)).then_some((y, m, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_dates() {
        assert_eq!(format_long_date(Locale::En, 2026, 11, 26), "26 November 2026");
        assert_eq!(format_long_date(Locale::De, 2026, 11, 26), "26. November 2026");
        assert_eq!(format_long_date(Locale::Ru, 2026, 11, 26), "26 ноября 2026 г.");
        assert_eq!(format_long_date(Locale::Ja, 2026, 11, 26), "2026年11月26日");
        assert_eq!(format_long_date(Locale::Ko, 2026, 11, 26), "2026년 11월 26일");
        assert_eq!(parse_iso_date("2026-11-26T12:00:00Z"), Some((2026, 11, 26)));
    }

    #[test]
    fn short_date_times() {
        assert_eq!(format_short_date_time(Locale::En, 12, 7, 16, 19), "7 Dec, 16:19");
        assert_eq!(format_short_date_time(Locale::De, 12, 17, 6, 9), "17. Dez., 06:09");
        assert_eq!(format_short_date_time(Locale::Es419, 12, 17, 0, 9), "17 dic, 12:09\u{202f}a.m.");
        assert_eq!(format_short_date_time(Locale::Ko, 1, 7, 16, 9), "1월 7일 오후 04:09");
        assert_eq!(format_short_date_time(Locale::Zh, 12, 7, 16, 19), "12月7日 16:19");
        assert_eq!(format_short_date_time(Locale::Ar, 12, 7, 12, 5), "7 ديسمبر\u{60c} 12:05 م");
        assert_eq!(parse_iso_date("x"), None);
    }
}
