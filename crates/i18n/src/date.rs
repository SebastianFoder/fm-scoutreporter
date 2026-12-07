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
        assert_eq!(parse_iso_date("x"), None);
    }
}
