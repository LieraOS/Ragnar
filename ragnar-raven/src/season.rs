// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
//! Seasonal greetings — one message per day of a festival tide.
//!
//! The frame is fixed because meaning is positional: the first
//! night arrives, the last departs. Everything between is drawn
//! at random from a pool of tradition texts — never repeating
//! within the same tide. Next year the draw is fresh, and the
//! same words may come again; that is the nature of a tide.
//!
//! German source strings wrapped in tr() like everywhere else.

use crate::i18n::tr;
use ragnar_shared::calendar::Festival;

/// First night of the tide — fixed, it IS the arrival.
fn arrival(fest: Festival) -> String {
    match fest {
        Festival::Jol => tr("Mittwinter: Die dunkelste Nacht des Jahres — doch in ihr wendet sich die Sonne. Die zwölf Nächte der Julzeit beginnen."),
        Festival::Winternights => tr("Die Winternächte beginnen — im alten Kalender endete hier das Sommerhalbjahr, und der Winter zog in die Hallen ein."),
        _ => String::new(),
    }
}

/// Last night of the tide — fixed, it IS the farewell.
fn farewell(fest: Festival) -> String {
    match fest {
        Festival::Jol => tr("Die zwölfte Nacht: Die Julzeit endet, das neue Jahr tritt aus der Dunkelheit — möge es dir hold sein."),
        Festival::Winternights => tr("Die dritte Winternacht geht — das Jahr neigt sich der dunklen Zeit zu. Halte die deinen nah."),
        _ => String::new(),
    }
}

/// The tradition pool for the nights between — every entry may
/// come once per tide, order is chance. Written from what the
/// sources and folk custom tell, not greeting-card invention.
fn pool(fest: Festival) -> Vec<String> {
    match fest {
        Festival::Jol => vec![
            tr("In den Julnächten wird der Schleier zwischen den Welten dünn — die Zeit des Erzählens, der Zeichen und der Weissagung."),
            tr("Man sagt, in diesen Nächten zieht die Wilde Jagd durch die Lüfte — Odin selbst, der Jólnir, reitet mit seinem Heer."),
            tr("Beim Julgelage trank man das Minni: einen Becher auf Odin, einen auf Njörðr und Freyr — und einen auf die Ahnen."),
            tr("Immergrün kommt in die Hallen — Tanne und Stechpalme als Zeichen, dass das Leben auch im Tod des Jahres nicht weicht."),
            tr("Der Julklotz brennt im Feuer — ein Licht gegen die lange Dunkelheit, das durch alle Nächte der Festzeit wachen soll."),
            tr("Auf den Eber, den Sonargöltr, legte man die Hand und sprach die Schwüre des neuen Jahres — bei Freyr, dem Herrn des Ebers."),
            tr("Die Hallen stehen offen in der Julzeit — Gäste werden eingeladen, Gaben getauscht, denn Gemeinschaft trägt durch den Winter."),
            tr("Die Zeit zwischen den Jahren: Das alte Jahr liegt im Sterben, das neue ist noch nicht geboren — die Nächte gehören sich selbst."),
            tr("Stille liegt über der Welt — die Natur hält den Atem an und wartet mit uns auf die Rückkehr des Lichts."),
            tr("Die Sonne sammelt neue Kraft — die Tage sind schon wieder im Werden, auch wenn der Winter erst begonnen hat."),
            tr("In den Rauhnächten räucherte man Haus und Stall — der Rauch sollte die unreine Zeit fernhalten und das Neue willkommen heißen."),
            tr("Die Frauen spannen nicht in den Julnächten, so sagt der Brauch — die Spindel ruht, denn selbst die Arbeit hält inne."),
            tr("Wer in den zwölf Nächten geboren wurde, dem sagte man nach, er könne mehr sehen als andere — die Zeit zeichnet ihre Kinder."),
            tr("Brot und Bier stellte man nachts vor die Tür — eine Gabe für die Ahnen und die ziehenden Scharen, damit sie friedlich ziehen."),
        ],
        Festival::Winternights => vec![
            tr("In diesen Nächten ehrte man die Elfen im Hof und die Dísir, die weiblichen Schutzmächte der Familie — ein stilles, häusliches Fest."),
            tr("Das Haustblót zur Winterszeit — man opferte für guten Winterfrieden und dass die Vorräte reichen bis zum Frühjahr."),
            tr("Jetzt zog das Vieh in die Ställe und die Scheunen waren voll — die Arbeit des Jahres war getan, die Zeit des Inneren begann."),
        ],
        _ => vec![],
    }
}

/// Single-day festivals: one word each, the same every year —
/// a day is not a tide.
fn single(fest: Festival) -> String {
    match fest {
        Festival::Ostara => tr("Tagundnachtgleiche: Licht und Dunkel halten die Waage — doch von heute an nimmt das Licht zu, und die Saatzeit beginnt."),
        Festival::Midsummer => tr("Der längste Tag des Jahres — die Sonne steht am höchsten. Die Feuer der Mittsommernacht brennen, bevor das Licht sich wieder neigt."),
        Festival::HarvestEquinox => tr("Tagundnachtgleiche: Die Ernte ist eingebracht, Licht und Dunkel halten ein letztes Mal die Waage — nun nimmt das Dunkel zu."),
        Festival::Freyfaxi => tr("Das Erntefest beginnt — die ersten Früchte des Jahres sind reif, das erste Brot wird gebacken. Freyr schenkt die Fülle der Felder."),
        Festival::Sigrblot => tr("Der erste Sommertag — im alten Kalender begann hier das Sommerhalbjahr. Man opferte für den Sieg: das Sigrblót."),
        Festival::Thorrablot => tr("Das Þorrablót im tiefsten Winter — die Hallen füllen sich, das Feuer brennt, die Gemeinschaft feiert mitten in der kalten Zeit."),
        Festival::Disting => tr("Der Disting — das Opfer für die Dísir und das Thing zu Uppsala. Die Schutzmächte der Familie werden in der späten Winterzeit geehrt."),
        _ => String::new(),
    }
}

/// xorshift — no crypto needed, only a fair shuffle per boot.
fn rand_below(state: &mut u64, n: usize) -> usize {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    (x % n as u64) as usize
}

/// Greeting (title, body) for a day of the tide. `shown` carries
/// the pool indices already drawn this tide — the caller persists
/// it — so no word repeats before the tide departs.
pub fn greeting(fest: Festival, day: u32, days: u32, shown: &mut Vec<usize>) -> (String, String) {
    let body = if days == 1 {
        single(fest)
    } else if day <= 1 {
        arrival(fest)
    } else if day >= days {
        farewell(fest)
    } else {
        let pool = pool(fest);
        if pool.is_empty() {
            single(fest)
        } else {
            // Available = pool minus what this tide already drew.
            let mut avail: Vec<usize> = (0..pool.len())
                .filter(|i| !shown.contains(i))
                .collect();
            if avail.is_empty() {
                // Tide longer than the pool: start a fresh round —
                // repetition is allowed only once everything came.
                shown.clear();
                avail = (0..pool.len()).collect();
            }
            let mut seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as u64 ^ d.as_secs())
                .unwrap_or(0x9e3779b97f4a7c15)
                | 1;
            let pick = avail[rand_below(&mut seed, avail.len())];
            shown.push(pick);
            pool[pick].clone()
        }
    };
    let name = match fest {
        Festival::Jol => tr("Jolfest"),
        Festival::Winternights => tr("Winternächte"),
        Festival::Ostara => tr("Ostara"),
        Festival::Midsummer => tr("Mittsommer"),
        Festival::HarvestEquinox => tr("Herbstfest"),
        Festival::Freyfaxi => tr("Freyfaxi"),
        Festival::Sigrblot => tr("Sigrblót"),
        Festival::Thorrablot => tr("Þorrablót"),
        Festival::Disting => tr("Disting"),
    };
    let title = if days > 1 {
        format!("{name} — {day}. {}", tr("Nacht"))
    } else {
        name
    };
    (title, body)
}
