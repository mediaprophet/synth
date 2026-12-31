// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

use super::*;

#[test]
fn rejects_bare_scientific_hex_and_leading_dot_literals_without_unit() {
    for bare in [
        "1e-3", "2.5E+4", "1e3", "1E-3", "1e+3", "1e", "1E", "1e+", "1e-",
        "0x40", "0Xff", "-0x40", "+0XFF", "0x", "0x1.fp-2", "0x40p+", "0x40p",
        ".8", "-.5", "+.5", ".5e-3", ".5E+4", "0b1010", "0o755", "1_000",
        "1.2.3", "1e-3+4", "1e-3-4", "1e-3_", ".", "-.", "+.", "+-", "-", "+",
    ] {
        let src = format!("select [ basalt ] apply aura {{ bind = mat; roughness = {bare}; }}");
        assert!(
            parse_q42_aura_mutation(&src).is_err(),
            "expected fail-closed reject for bare numeric literal `{bare}`"
        );
    }
}

#[test]
fn accepts_unit_annotated_literals_and_symbolic_tokens() {
    for valid in [
        "1e-3 m",
        "1e-3m",
        "1e-3[1]",
        "2.5E+4 K",
        "0.8 [1]",
        "0.82[1]",
        "550 nm",
        "550nm",
        "2.0 px",
        "4px",
        ".8 [1]",
        "-.5 m",
        ".5e-3 m",
        "0x40 px",
        "0x40px",
        "0Xff [1]",
        "0x1.fp-2 m",
        "1em",
        "1eV",
        "0bar",
        "1_000 m",
        "BK7",
    ] {
        let src = format!("select [ basalt ] apply aura {{ bind = mat; val = {valid}; }}");
        let parsed = parse_q42_aura_mutation(&src)
            .unwrap_or_else(|e| panic!("expected valid value `{valid}` to parse, got: {e}"));
        assert_eq!(parsed.assignments, vec![("val".to_string(), valid.to_string())]);
    }
}

#[test]
fn rejects_braces_and_semicolons_in_aura_selector() {
    for sel in [
        "basalt { x }",
        "a{b",
        "a}b",
        "basalt; drop",
        "a;b",
        "a[b",
        "a]b",
    ] {
        let src = format!("select [ {sel} ] apply aura {{ bind = mat; roughness = 0.2[1]; }}");
        assert!(
            parse_q42_aura_mutation(&src).is_err(),
            "expected fail-closed reject for selector `{sel}`"
        );
    }
}
