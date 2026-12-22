use super::*;
use crate::theme::contrast_ratio;

const TONES: [(&str, Tone); 3] = [("hot", Tone::Hot), ("cold", Tone::Cold), ("wet", Tone::Wet)];

#[test]
fn every_record_card_is_legible_in_both_themes() {
    for (theme, palette) in [("light", &Palette::LIGHT), ("dark", &Palette::DARK)] {
        for muted in [false, true] {
            for (name, tone) in TONES {
                let (text, background) = tone.colors(palette, muted);
                let ratio = contrast_ratio(text, background);
                assert!(
                    ratio >= 4.5,
                    "{theme} theme: {name} card (muted: {muted}) has contrast {ratio:.1}, below 4.5"
                );
            }
        }
    }
}

#[test]
fn the_quieter_records_sit_closer_to_the_muted_color_than_the_leading_ones() {
    let distance = |a: Color32, b: Color32| -> f32 {
        let channel = |x: u8, y: u8| (f32::from(x) - f32::from(y)).powi(2);
        (channel(a.r(), b.r()) + channel(a.g(), b.g()) + channel(a.b(), b.b())).sqrt()
    };
    for (theme, palette) in [("light", &Palette::LIGHT), ("dark", &Palette::DARK)] {
        for (name, tone) in TONES {
            let leading = distance(tone.colors(palette, false).0, palette.muted);
            let quiet = distance(tone.colors(palette, true).0, palette.muted);
            assert!(
                quiet < leading,
                "{theme} theme: the quiet {name} text isn't more muted than the leading one"
            );
        }
    }
}
