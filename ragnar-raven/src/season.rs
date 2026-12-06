// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
//! Seasonal greetings — one message per day of a festival tide.
//!
//! A tide is not one day but a span: Jól is the twelve nights from
//! midwinter to the year's turn, Winternights the three nights of
//! the vetrnætr. Each day of the tide carries its own word, drawn
//! from what the sources and the folk tradition actually tell —
//! the wild hunt, the minni toasts, the evergreen in the hall —
//! not invented greeting-card fluff. The first night arrives, the
//! last departs; the nights between tell what the tide is.
//!
//! Texts follow the project's existing pattern: German source
//! strings wrapped in tr() for the translation layer.

use crate::i18n::tr;
use ragnar_shared::calendar::Festival;

/// Greeting (title, body) for a day of a festival tide. `day` is
/// 1-based inside the tide, `days` its full length — the table is
/// written for the full length, and a shorter tide clamps into it.
pub fn greeting(fest: Festival, day: u32, days: u32) -> (String, String) {
    let bodies: Vec<String> = match fest {
        Festival::Jol => vec![
            // 1 — the arrival: midwinter itself.
            tr("Mittwinter: Die dunkelste Nacht des Jahres — doch in ihr wendet sich die Sonne. Die zwölf Nächte der Julzeit beginnen."),
            // 2 — the thinning veil.
            tr("In den Julnächten wird der Schleier zwischen den Welten dünn — die Zeit des Erzählens, der Zeichen und der Weissagung."),
            // 3 — the wild hunt.
            tr("Man sagt, in diesen Nächten zieht die Wilde Jagd durch die Lüfte — Odin selbst, der Jólnir, reitet mit seinem Heer."),
            // 4 — the minni toasts.
            tr("Beim Julgelage trank man das Minni: einen Becher auf Odin, einen auf Njörðr und Freyr — und einen auf die Ahnen."),
            // 5 — evergreen.
            tr("Immergrün kommt in die Hallen — Tanne und Stechpalme als Zeichen, dass das Leben auch im Tod des Jahres nicht weicht."),
            // 6 — the yule fire.
            tr("Der Julklotz brennt im Feuer — ein Licht gegen die lange Dunkelheit, das durch alle Nächte der Festzeit wachen soll."),
            // 7 — the boar and the oaths.
            tr("Auf den Eber, den Sonargöltr, legte man die Hand und sprach die Schwüre des neuen Jahres — bei Freyr, dem Herrn des Ebers."),
            // 8 — guests and gifts.
            tr("Die Hallen stehen offen in der Julzeit — Gäste werden eingeladen, Gaben getauscht, denn Gemeinschaft trägt durch den Winter."),
            // 9 — the time between the years.
            tr("Die Zeit zwischen den Jahren: Das alte Jahr liegt im Sterben, das neue ist noch nicht geboren — die Nächte gehören sich selbst."),
            // 10 — silence and snow.
            tr("Stille liegt über der Welt — die Natur hält den Atem an und wartet mit uns auf die Rückkehr des Lichts."),
            // 11 — the light grows.
            tr("Die Sonne sammelt neue Kraft — die Tage sind schon wieder im Werden, auch wenn der Winter erst begonnen hat."),
            // 12 — the farewell: twelfth night.
            tr("Die zwölfte Nacht: Die Julzeit endet, das neue Jahr tritt aus der Dunkelheit — möge es dir hold sein."),
        ],
        Festival::Winternights => vec![
            tr("Die Winternächte beginnen — im alten Kalender endete hier das Sommerhalbjahr, und der Winter zog in die Hallen ein."),
            tr("In diesen Nächten ehrte man die Elfen im Hof und die Dísir, die weiblichen Schutzmächte der Familie — ein stilles, häusliches Fest."),
            tr("Die dritte Winternacht geht — das Jahr neigt sich der dunklen Zeit zu. Halte die deinen nah."),
        ],
        Festival::Ostara => vec![
            tr("Tagundnachtgleiche: Licht und Dunkel halten die Waage — doch von heute an nimmt das Licht zu, und die Saatzeit beginnt."),
        ],
        Festival::Midsummer => vec![
            tr("Der längste Tag des Jahres — die Sonne steht am höchsten. Die Feuer der Mittsommernacht brennen, bevor das Licht sich wieder neigt."),
        ],
        Festival::HarvestEquinox => vec![
            tr("Tagundnachtgleiche: Die Ernte ist eingebracht, Licht und Dunkel halten ein letztes Mal die Waage — nun nimmt das Dunkel zu."),
        ],
        Festival::Freyfaxi => vec![
            tr("Das Erntefest beginnt — die ersten Früchte des Jahres sind reif, das erste Brot wird gebacken. Freyr schenkt die Fülle der Felder."),
        ],
    };
    let idx = ((day.max(1) - 1) as usize).min(bodies.len() - 1);
    let body = bodies[idx].clone();

    let name = match fest {
        Festival::Jol => tr("Jolfest"),
        Festival::Winternights => tr("Winternächte"),
        Festival::Ostara => tr("Ostara"),
        Festival::Midsummer => tr("Mittsommer"),
        Festival::HarvestEquinox => tr("Herbstfest"),
        Festival::Freyfaxi => tr("Freyfaxi"),
    };
    // "Jolfest — 3. Nacht": the tide counts its own nights.
    // Single-day festivals need no counting.
    let title = if days > 1 {
        format!("{name} — {day}. {}", tr("Nacht"))
    } else {
        name
    };
    (title, body)
}
