//! Échéances : à quelles dates une opération récurrente revient.
//!
//! Une échéance a une **date prévue** (la date « nominale » : le 31 du mois,
//! le dernier vendredi…) et une **date effective**, qui tient compte du
//! week-end (avancée au vendredi ou reportée au lundi, au choix). La date
//! prévue sert à calculer la suivante, pour que le report d'un week-end ne
//! décale pas les mois suivants.

use chrono::{Datelike, Days, Months, NaiveDate, Weekday};

use crate::model::{RecurrenceUnit, WeekendRule};

/// Rythme d'une échéance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recurrence {
    /// Tous les `every` jours, semaines, mois ou ans (au moins 1).
    pub every: u32,
    pub unit: RecurrenceUnit,
    /// Pour les mois : « le 2e mardi » (2) ou « le dernier vendredi » (-1).
    pub ordinal: Option<i8>,
    /// Jour de la semaine de `ordinal`, 1 = lundi … 7 = dimanche.
    pub weekday: Option<u8>,
    pub weekend: WeekendRule,
}

fn weekday_of(n: u8) -> Option<Weekday> {
    match n {
        1 => Some(Weekday::Mon),
        2 => Some(Weekday::Tue),
        3 => Some(Weekday::Wed),
        4 => Some(Weekday::Thu),
        5 => Some(Weekday::Fri),
        6 => Some(Weekday::Sat),
        7 => Some(Weekday::Sun),
        _ => None,
    }
}

fn last_day_of_month(year: i32, month: u32) -> NaiveDate {
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_default();
    first
        .checked_add_months(Months::new(1))
        .and_then(|d| d.pred_opt())
        .unwrap_or(first)
}

/// Le `ordinal`-ième `weekday` du mois (`-1` : le dernier).
pub fn nth_weekday(year: i32, month: u32, ordinal: i8, weekday: Weekday) -> Option<NaiveDate> {
    if ordinal == -1 {
        let last = last_day_of_month(year, month);
        let back = (7 + last.weekday().num_days_from_monday() - weekday.num_days_from_monday()) % 7;
        return last.checked_sub_days(Days::new(u64::from(back)));
    }
    let n = u8::try_from(ordinal).ok().filter(|n| (1..=5).contains(n))?;
    NaiveDate::from_weekday_of_month_opt(year, month, weekday, n)
}

/// Ajoute des mois en gardant la fin de mois : le 31 janvier donne le
/// 28 février, puis le 31 mars (et pas le 28).
fn add_months(date: NaiveDate, months: u32) -> NaiveDate {
    let end_of_month = date == last_day_of_month(date.year(), date.month());
    let next = date
        .checked_add_months(Months::new(months))
        .unwrap_or(NaiveDate::MAX);
    if end_of_month && date.day() >= 28 {
        last_day_of_month(next.year(), next.month())
    } else {
        next
    }
}

impl Recurrence {
    fn every(&self) -> u32 {
        self.every.max(1)
    }

    fn by_weekday(&self) -> Option<(i8, Weekday)> {
        match (self.unit, self.ordinal, self.weekday.and_then(weekday_of)) {
            (RecurrenceUnit::Month, Some(o), Some(w)) => Some((o, w)),
            _ => None,
        }
    }

    /// Première date prévue à partir de `date` (incluse). Pour « le dernier
    /// vendredi du mois », c'est celui du mois de `date`, ou du suivant s'il
    /// est déjà passé.
    pub fn first_from(&self, date: NaiveDate) -> NaiveDate {
        let Some((ordinal, weekday)) = self.by_weekday() else {
            return date;
        };
        let mut month = NaiveDate::from_ymd_opt(date.year(), date.month(), 1).unwrap_or(date);
        for _ in 0..24 {
            if let Some(d) = nth_weekday(month.year(), month.month(), ordinal, weekday)
                && d >= date
            {
                return d;
            }
            month = add_months(month, 1);
        }
        date
    }

    /// La date prévue suivante.
    pub fn next(&self, date: NaiveDate) -> NaiveDate {
        let n = self.every();
        if let Some((ordinal, weekday)) = self.by_weekday() {
            let month = add_months(
                NaiveDate::from_ymd_opt(date.year(), date.month(), 1).unwrap_or(date),
                n,
            );
            return nth_weekday(month.year(), month.month(), ordinal, weekday)
                .unwrap_or_else(|| add_months(date, n));
        }
        match self.unit {
            RecurrenceUnit::Day => date.checked_add_days(Days::new(u64::from(n))),
            RecurrenceUnit::Week => date.checked_add_days(Days::new(7 * u64::from(n))),
            RecurrenceUnit::Month => Some(add_months(date, n)),
            RecurrenceUnit::Year => Some(add_months(date, 12 * n)),
        }
        .unwrap_or(NaiveDate::MAX)
    }

    /// Date effective : un samedi ou un dimanche est avancé au vendredi ou
    /// reporté au lundi, selon la règle de week-end.
    pub fn effective(&self, nominal: NaiveDate) -> NaiveDate {
        let shift: i64 = match (self.weekend, nominal.weekday()) {
            (WeekendRule::Before, Weekday::Sat) => -1,
            (WeekendRule::Before, Weekday::Sun) => -2,
            (WeekendRule::After, Weekday::Sat) => 2,
            (WeekendRule::After, Weekday::Sun) => 1,
            _ => 0,
        };
        match shift {
            s if s < 0 => nominal.checked_sub_days(Days::new(s.unsigned_abs())),
            s => nominal.checked_add_days(Days::new(s.unsigned_abs())),
        }
        .unwrap_or(nominal)
    }

    /// Les dates prévues à partir de `from` (incluse) dont la date effective
    /// ne dépasse pas `until`, dans la limite de `remaining` (`None` : sans
    /// limite) et de `max`.
    pub fn due(
        &self,
        from: NaiveDate,
        until: NaiveDate,
        remaining: Option<u32>,
        max: usize,
    ) -> Vec<NaiveDate> {
        let limit = remaining.map_or(max, |r| max.min(r as usize));
        let mut out = Vec::new();
        let mut date = from;
        while out.len() < limit && self.effective(date) <= until {
            out.push(date);
            let next = self.next(date);
            if next <= date {
                break;
            }
            date = next;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, j).unwrap()
    }

    fn rec(every: u32, unit: RecurrenceUnit) -> Recurrence {
        Recurrence {
            every,
            unit,
            ordinal: None,
            weekday: None,
            weekend: WeekendRule::Possible,
        }
    }

    #[test]
    fn jours_semaines_mois_ans() {
        assert_eq!(
            rec(10, RecurrenceUnit::Day).next(d(2026, 12, 25)),
            d(2027, 1, 4)
        );
        assert_eq!(
            rec(2, RecurrenceUnit::Week).next(d(2026, 11, 30)),
            d(2026, 12, 14)
        );
        assert_eq!(
            rec(1, RecurrenceUnit::Month).next(d(2026, 11, 5)),
            d(2026, 12, 5)
        );
        assert_eq!(
            rec(3, RecurrenceUnit::Month).next(d(2026, 11, 5)),
            d(2027, 2, 5)
        );
        assert_eq!(
            rec(1, RecurrenceUnit::Year).next(d(2028, 2, 29)),
            d(2029, 2, 28)
        );
        assert_eq!(
            rec(0, RecurrenceUnit::Month).next(d(2026, 1, 5)),
            d(2026, 2, 5),
            "au moins 1"
        );
    }

    #[test]
    fn fin_de_mois_gardee() {
        let r = rec(1, RecurrenceUnit::Month);
        assert_eq!(r.next(d(2027, 1, 31)), d(2027, 2, 28));
        assert_eq!(
            r.next(d(2027, 2, 28)),
            d(2027, 3, 31),
            "le 28 février est une fin de mois"
        );
        assert_eq!(r.next(d(2027, 1, 15)), d(2027, 2, 15));
    }

    #[test]
    fn dernier_vendredi_et_deuxieme_mardi() {
        assert_eq!(
            nth_weekday(2026, 11, -1, Weekday::Fri),
            Some(d(2026, 11, 27))
        );
        assert_eq!(nth_weekday(2026, 12, 2, Weekday::Tue), Some(d(2026, 12, 8)));
        let r = Recurrence {
            ordinal: Some(-1),
            weekday: Some(5),
            ..rec(1, RecurrenceUnit::Month)
        };
        assert_eq!(r.first_from(d(2026, 11, 1)), d(2026, 11, 27));
        assert_eq!(
            r.first_from(d(2026, 11, 28)),
            d(2026, 12, 25),
            "déjà passé ce mois-ci"
        );
        assert_eq!(r.next(d(2026, 11, 27)), d(2026, 12, 25));
        assert_eq!(r.next(d(2026, 12, 25)), d(2027, 1, 29));
    }

    #[test]
    fn report_du_week_end() {
        let samedi = d(2026, 11, 28);
        let r = |weekend| Recurrence {
            weekend,
            ..rec(1, RecurrenceUnit::Month)
        };
        assert_eq!(r(WeekendRule::Possible).effective(samedi), samedi);
        assert_eq!(r(WeekendRule::Before).effective(samedi), d(2026, 11, 27));
        assert_eq!(r(WeekendRule::After).effective(samedi), d(2026, 11, 30));
        assert_eq!(
            r(WeekendRule::After).effective(d(2026, 11, 29)),
            d(2026, 11, 30)
        );
        assert_eq!(
            r(WeekendRule::After).effective(d(2026, 11, 26)),
            d(2026, 11, 26)
        );
    }

    #[test]
    fn echeances_dues() {
        let r = Recurrence {
            weekend: WeekendRule::Before,
            ..rec(1, RecurrenceUnit::Month)
        };
        // Le 28 février 2027 est un dimanche : avancé au vendredi 26, donc dû le 26.
        assert_eq!(
            r.due(d(2027, 1, 28), d(2027, 2, 26), None, 100),
            [d(2027, 1, 28), d(2027, 2, 28)]
        );
        assert_eq!(
            r.due(d(2027, 1, 28), d(2027, 6, 1), Some(2), 100).len(),
            2,
            "limite"
        );
        assert!(r.due(d(2027, 1, 28), d(2027, 1, 27), None, 100).is_empty());
    }
}
