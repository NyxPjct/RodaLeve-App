//! Cada erro chega na tela como um código. Ela tem que ter as palavras dele nas duas línguas.

use smoothvoicer_core::{
    problem::{Code, Problem},
    program::Language,
    voice::{VoiceError, cable::CableError},
};

#[test]
fn every_problem_has_words_in_both_languages() {
    for (language, words) in [
        ("pt", include_str!("../../../app/src/words/pt.ts")),
        ("en", include_str!("../../../app/src/words/en.ts")),
    ] {
        for code in Code::ALL {
            let code = serde_json::to_value(code).unwrap();
            let code = code.as_str().unwrap();
            let has = words.lines().any(|line| {
                let name = line.trim().split(':').next().unwrap();
                name.trim_matches('"') == code
            });
            assert!(has, "falta {code} em {language}.ts");
        }
    }
}

#[test]
fn what_only_the_computer_knows_goes_along() {
    assert_eq!(
        serde_json::to_value(Problem::from(VoiceError::TooMany)).unwrap(),
        serde_json::json!({ "code": "too-many", "detail": "40" }),
    );
    let inside = VoiceError::from(CableError::Denied);
    assert_eq!(Problem::from(inside), Code::CableDenied.into());
}

/// Os números são os que o Windows dá a cada língua.
#[test]
fn any_portuguese_windows_gets_portuguese_and_the_rest_english() {
    for brazil_or_portugal in [0x0416, 0x0816] {
        assert_eq!(Language::of(brazil_or_portugal), Language::Portuguese);
    }
    for other in [0x0409, 0x0809, 0x040a, 0x0407, 0x0411, 0] {
        assert_eq!(Language::of(other), Language::English);
    }
}
