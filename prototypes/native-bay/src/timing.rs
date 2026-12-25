// In soundtrack order: bays 1–10, contracts 1–3, menu. Each row gives
// nominal BPM, beat zero in seconds, then (beat, sky) entrances. Sky indices
// are 0 dusk, 1 moon, 2 eclipse, 3 twins. Every loop starts and ends at dusk.
//
// Measured offline on shipped MP3s. Fold positive spectral flux (12 kHz
// mono, 40 ms Hann, 5 ms hop) around the dominant rhythmic subdivisions.
// Compare band power and flux across 2, 5 and 8 beats either side of a
// boundary, then pick phrase changes. Keep Fire inside's original cues.
#[rustfmt::skip]
pub(super) fn grid(track: usize) -> (f64, f64, &'static [(f64, usize)]) {
    match track {
        0 => (140., 0.147, &[
            (32., 1), (64., 2), (128., 3), (192., 2), (256., 1), (288., 2),
            (336., 1), (344., 3), (400., 0),
        ]),
        1 => (92.4, 0.119, &[
            (16., 1), (32., 2), (64., 3), (98., 2), (160., 3), (192., 1),
            (200., 2), (216., 0),
        ]),
        2 => (92.245, 0., &[
            (12., 1), (32., 2), (64., 3), (96., 2), (128., 1), (160., 3),
            (208., 1), (224., 0),
        ]),
        3 => (126.04, 0.005, &[
            (34., 1), (82., 2), (98., 3), (154., 1), (162., 2), (186., 1),
            (194., 3), (218., 2), (226., 1), (250., 3), (322., 0),
        ]),
        // Level 5 is in 5/4. Keep the five-beat groups through the breakdown.
        4 => (186.335, 0.115, &[
            (20., 1), (40., 2), (80., 3), (110., 2), (200., 3), (360., 1),
            (395., 3), (440., 2), (480., 0),
        ]),
        5 => (153.77, 0.195, &[
            (72., 1), (128., 2), (136., 3), (168., 2), (202., 1), (216., 2),
            (232., 3), (264., 2), (288., 1), (296., 3), (400., 0),
        ]),
        6 => (124., 0.240, &[
            (32., 1), (128., 2), (144., 1), (160., 3), (224., 1), (240., 2),
            (256., 3), (288., 2), (318., 1), (328., 0),
        ]),
        7 => (125.03, 0., &[
            (26., 1), (66., 2), (98., 3), (114., 1), (128., 2), (144., 3),
            (202., 1), (210., 2), (256., 3), (298., 1), (306., 2), (330., 0),
        ]),
        8 => (134.3, 0.024, &[
            (14., 1), (30., 2), (64., 1), (96., 2), (128., 3), (176., 1),
            (184., 3), (256., 1), (278., 2), (312., 1), (320., 3), (376., 0),
        ]),
        9 => (124.95, 0.248, &[
            (16., 1), (48., 2), (64., 1), (80., 3), (144., 2), (160., 3),
            (188., 1), (204., 0),
        ]),
        10 => (97., 0.005, &[
            (16., 1), (32., 2), (48., 1), (78., 2), (112., 3), (144., 1),
            (160., 3), (174., 2), (199., 0),
        ]),
        11 => (133.04, 0.240, &[
            (10., 1), (70., 2), (104., 3), (202., 1), (220., 2), (252., 3),
            (276., 1), (286., 2), (308., 3), (320., 0),
        ]),
        12 => (124.94, 0.294, &[
            (20., 1), (30., 2), (70., 3), (144., 1), (152., 2), (160., 3),
            (192., 1), (200., 2), (225., 1), (254., 3), (284., 2), (307., 0),
        ]),
        13 => (90., 0.325, &[
            (22., 1), (36., 2), (68., 3), (132., 2), (148., 3), (196., 1),
            (216., 2), (228., 3), (260., 1), (284., 0),
        ]),
        _ => unreachable!("unknown soundtrack index"),
    }
}

// A fixed tempo loses over three beats by the end of Neon Static. Unwrap
// the phase of the flux peaks in overlapping eight-second windows and
// interpolate the resulting drift (seconds, extra beats) from the start.
pub(super) fn beat(track: usize, seconds: f64) -> f64 {
    let (bpm, offset, _) = grid(track);
    let nominal = (seconds - offset) * (bpm / 60.);
    let drift: &[(f64, f64)] = match track {
        1 => &[(30., 0.04), (70., 0.23), (104., 0.52), (140., 0.95)],
        8 => &[
            (45., 0.),
            (75., 0.18),
            (98., 0.64),
            (120., 1.32),
            (180., 3.48),
        ],
        9 => &[(8., 0.), (36., -0.17), (58., -0.18), (100., -0.06)],
        11 => &[(122., 0.), (128., -0.30), (140., -0.50), (147., -0.75)],
        12 => &[
            (40., 0.05),
            (68., 0.05),
            (92., -0.04),
            (108., -0.33),
            (136., -1.45),
        ],
        13 => &[
            (25., -0.25),
            (60., -0.30),
            (85., -0.15),
            (110., 0.30),
            (150., 1.44),
            (193., 3.),
        ],
        _ => &[],
    };
    let (mut start, mut from) = (0., 0.);
    for &(end, to) in drift {
        if seconds < end {
            return nominal + from + (to - from) * (seconds - start) / (end - start);
        }
        (start, from) = (end, to);
    }
    nominal + from
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_bed_has_separated_transitions_and_returns_to_dusk_before_looping() {
        // Seconds decoded from the shipped MP3s, rounded down to 10 ms.
        let lengths = [
            193.60, 154.72, 162.36, 164.45, 165.89, 162.05, 165.01, 164.33, 179.73, 104.73, 126.49,
            153.73, 154.61, 193.08,
        ];
        for (track, seconds) in lengths.into_iter().enumerate() {
            let (bpm, offset, cues) = grid(track);
            assert!(bpm > 0. && (0.0..60. / bpm).contains(&offset));
            let mut previous = (0., 0);
            for &(entrance, palette) in cues {
                assert!(entrance - previous.0 >= 8., "track {track}");
                assert!(palette <= 3 && palette != previous.1);
                previous = (entrance, palette);
            }
            assert!(previous.0 > 0. && previous.0 + 1. < beat(track, seconds));
            assert_eq!(previous.1, 0);
        }
    }

    #[test]
    fn tempo_changes_preserve_phase_at_late_section_entrances() {
        // Neon Static speeds up. Threes slows down.
        assert!((beat(8, 166.68) - 376.).abs() < 0.2);
        assert!((beat(12, 137.40) - 284.).abs() < 0.2);
    }
}
