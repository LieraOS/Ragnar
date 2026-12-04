// SPDX-License-Identifier: GPL-3.0-or-later
// Parser behaviour contract — every regression the calculator
// ever had is pinned here so it can never come back.

use ragnar_calc::parser::{eval, AngleMode, Base};

fn ev(s: &str) -> f64 {
    eval(s, AngleMode::Degrees, Base::Dec).expect(s)
}

#[test]
fn arithmetic() {
    assert_eq!(ev("2+3*4"), 14.0);
    assert_eq!(ev("(2+3)*4"), 20.0);
    assert_eq!(ev("10/4"), 2.5);
    assert_eq!(ev("2^3^2"), 512.0);
    assert_eq!(ev("7 mod 3"), 1.0);
    assert_eq!(ev("5!"), 120.0);
    assert_eq!(ev("1,5+1,5"), 3.0);
    assert_eq!(ev("-3+5"), 2.0);
}

#[test]
fn precedence_math_convention() {
    assert_eq!(ev("-3^2"), -9.0); // -(3^2), never (-3)^2
    assert_eq!(ev("2^-3"), 0.125);
    assert_eq!(ev("2*3^2"), 18.0);
}

#[test]
fn percent_calculator_semantics() {
    assert_eq!(ev("200+10%"), 220.0);
    assert_eq!(ev("200-10%"), 180.0);
    assert_eq!(ev("50%"), 0.5);
    assert!((ev("200*10%") - 20.0).abs() < 1e-9);
    assert!((ev("10%+5") - 5.1).abs() < 1e-9);
}

#[test]
fn unclosed_parens_are_forgiven() {
    assert!((ev("sin(30") - 0.5).abs() < 1e-9);
    assert_eq!(ev("3*(4+2"), 18.0);
    assert!((ev("sqrt(2") - std::f64::consts::SQRT_2).abs() < 1e-9);
}

#[test]
fn functions() {
    assert!((ev("sqrt(9)") - 3.0).abs() < 1e-9);
    assert!((ev("sin(90)") - 1.0).abs() < 1e-9);
    assert!((ev("ln(e)") - 1.0).abs() < 1e-9);
    assert!((ev("log(1000)") - 3.0).abs() < 1e-9);
    assert!((ev("asin(1)") - 90.0).abs() < 1e-9);
    assert!((ev("abs(-4)") - 4.0).abs() < 1e-9);
}

#[test]
fn bitwise_and_programmer() {
    assert_eq!(ev("12 and 10"), 8.0);
    assert_eq!(ev("12 or 10"), 14.0);
    assert_eq!(ev("12 xor 10"), 6.0);
    assert_eq!(ev("not 0"), -1.0);
    assert_eq!(ev("1 shl 4"), 16.0);
    assert_eq!(ev("256 shr 4"), 16.0);
    assert_eq!(ev("0xff"), 255.0);
    assert_eq!(ev("0b1010"), 10.0);
    assert_eq!(ev("5 and 3 + 1"), 4.0); // + binds tighter: 5 AND 4 = 4
}

#[test]
fn hex_input_mode() {
    assert_eq!(eval("ff+1", AngleMode::Degrees, Base::Hex).unwrap(), 256.0);
    assert_eq!(eval("a*2", AngleMode::Degrees, Base::Hex).unwrap(), 20.0);
    assert_eq!(eval("10", AngleMode::Degrees, Base::Hex).unwrap(), 16.0);
}

#[test]
fn errors() {
    assert!(eval("1/0", AngleMode::Degrees, Base::Dec).is_err());
    assert!(eval("sqrt(-1)", AngleMode::Degrees, Base::Dec).is_err());
    assert!(eval("abc(", AngleMode::Degrees, Base::Dec).is_err());
    assert!(eval("2.5!", AngleMode::Degrees, Base::Dec).is_err());
    assert!(eval("1.5 and 2", AngleMode::Degrees, Base::Dec).is_err());
}

#[test]
fn unit_conversions() {
    assert!((ev("5cm in inch") - 1.968503937).abs() < 1e-6);
    assert!((ev("1km in mi") - 0.621371192).abs() < 1e-6);
    assert!((ev("1kg in lb") - 2.204622621).abs() < 1e-6);
    assert_eq!(ev("100c in f"), 212.0);
    assert_eq!(ev("32f in c"), 0.0);
    assert!((ev("2+3 cm in inch") - 1.968503937).abs() < 1e-6);
    assert!(eval("5cm in kg", AngleMode::Degrees, Base::Dec).is_err());
    assert!(eval("5cm in furlong", AngleMode::Degrees, Base::Dec).is_err());
}
