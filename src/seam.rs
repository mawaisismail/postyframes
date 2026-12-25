use crate::{
    draw,
    film::{Film, Problem},
    see, sound,
};

const STANDS: f64 = 1.5;
const JUMP: f64 = 9.0;

fn heard(film: &Film) -> Option<(f64, bool)> {
    let s = sound::seam(&film.cues, film.dur).filter(|_| !film.cues.is_empty())?;
    Some((s.close - s.open, s.open.max(s.close) > s.all - 12.0))
}

struct Round {
    beats: f64,
    short: f64,
    long: f64,
}

fn round(film: &Film) -> Option<Result<Round, String>> {
    let song = film.songs.iter().filter(|s| s.start < 0.1 && s.end >= film.dur - 0.05).max_by(|a, b| (a.end - a.start).total_cmp(&(b.end - b.start)))?;
    let p = match sound::pulse(song) {
        Ok(p) => p,
        Err(why) => return Some(Err(why)),
    };
    let (gone, bar) = (film.dur - song.start, 4.0 * p.period);
    let at = song.turn.map_or(gone, |t| gone % t);
    let over = at % bar;
    let rest = song.turn.map_or(bar - over, |t| (bar - over).min(t - at));
    Some(Ok(Round { beats: if over.min(rest) < 0.08 { 0.0 } else { over / p.period }, short: film.dur - over, long: film.dur + rest }))
}

pub fn line(film: &Film) -> Option<String> {
    if film.back <= 0.0 {
        return None;
    }
    let print = |t: f64| draw::fingerprint(&draw::shot(film, t).ops);
    let same = if print(film.last()) == print(0.0) { "its last frame is its first frame" } else { "its last frame is not its first frame" };
    let heard = match heard(film) {
        None => "it has no sound".to_string(),
        Some((_, false)) => "the sound is quiet at the seam".to_string(),
        Some((d, _)) if d.abs() < 1.0 => "the sound is as loud at the end as at the beginning".to_string(),
        Some((d, _)) => format!("the sound ends {:.0} dB {} than it begins", d.abs(), if d < 0.0 { "quieter" } else { "louder" }),
    };
    let music = match round(film) {
        None => String::new(),
        Some(Ok(r)) if r.beats == 0.0 => "; the music comes round on a whole bar".into(),
        Some(Ok(r)) => format!("; the music stops {:.1} beats into a bar", r.beats),
        Some(Err(why)) => format!("; whether the music comes round can't be told: {why}"),
    };
    Some(format!("loop: from {:.2} to {:.2} s the film goes back to its first picture; {same}; {heard}{music}", film.end(), film.dur))
}

pub fn problems(film: &Film) -> Vec<Problem> {
    let mut out = vec![];
    if film.back <= 0.0 {
        return out;
    }
    let place = film.scenes.last().map_or(String::new(), |s| s.id.clone());
    let mut say = |code: &'static str, text: String, time: (f64, f64)| out.push(Problem { error: false, code, text, place: place.clone(), time: Some(time) });
    if film.end() < STANDS {
        say("loop-short", format!("with loop only {:.1} s of the film can be seen before it goes back to its first picture. Make the film at least {:.1} s long", film.end(), STANDS + film.back), (0.0, film.dur));
    } else if let Some((said, long)) = see::closing(film, STANDS).filter(|c| c.1 < STANDS - 0.05) {
        say("loop-close", format!("the closing words \"{}\" stand for only {long:.1} s before the film goes back to its first picture. Make the last scene {:.1} s longer", crate::tree::short(&said, 60), STANDS - long), (film.end() - long, film.end()));
    }
    if let Some((d, true)) = heard(film).filter(|h| h.0.abs() > JUMP) {
        say("loop-sound", format!("the sound jumps where the film starts again: it ends {:.0} dB {} than it begins. Let the sound go on to the last moment, without fade-out, and begin as loud as it ends", d.abs(), if d < 0.0 { "quieter" } else { "louder" }), (film.end(), film.dur));
    }
    if let Some(Ok(r)) = round(film).filter(|r| r.as_ref().is_ok_and(|r| r.beats > 0.0)) {
        let shorter = if r.short > STANDS + film.back { format!("{:.2} s or ", r.short) } else { String::new() };
        say("loop-music", format!("the music stops in mid-phrase at {:.2} s, {:.1} beats into a bar of 4, and begins anew there. Make the film {shorter}{:.2} s long, so that it ends on a whole bar, or take music without a beat", film.dur, r.beats, r.long), (film.dur - 0.5, film.dur));
    }
    out
}
