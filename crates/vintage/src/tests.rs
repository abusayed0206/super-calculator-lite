use super::*;
use std::path::PathBuf;

fn guest(id: &str) -> Vec<u8> {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../roms/{id}/guest.bin"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Presses panel keys by label and lets the calculation finish.
fn press(machine: &mut Machine, id: &str, labels: &str) -> String {
    for label in labels.split_whitespace() {
        let code = keys(id)
            .find(|k| k.label == label)
            .unwrap_or_else(|| panic!("{id}: no {label}"))
            .code;
        machine.key(code, true);
        machine.key(code, false);
        // LED models lose keys pressed during a calculation, so wait like a person would.
        for _ in 0..40 {
            machine.run(0.05);
        }
    }
    for _ in 0..80 {
        machine.run(0.05);
    }
    machine.text()
}

fn boot(id: &str) -> Machine {
    let mut machine = Machine::new(id, &guest(id)).unwrap();
    for _ in 0..40 {
        machine.run(0.05);
    }
    machine
}

#[test]
fn tables_describe_every_model() {
    for row in MODELS.lines().skip(1) {
        let id = row.split(',').next().unwrap();
        let model = model(id).unwrap();
        assert_eq!(model.digits.len(), 5, "{id}");
        assert!(!glyphs(model.glyphs).is_empty(), "{id}");
        let labels: Vec<_> = keys(id).map(|k| k.label).collect();
        for digit in "0 1 2 3 4 5 6 7 8 9 . + − × ÷".split(' ') {
            // The point of the Sinclair Scientific is fixed.
            if (id, digit) == ("sinclair-scientific", ".") {
                continue;
            }
            assert_eq!(
                labels.iter().filter(|l| **l == digit).count(),
                1,
                "{id} {digit}"
            );
        }
        assert!(Machine::new(id, b"not a ROM").is_err());
    }
}

/// Models that power up with a memory-lost message, cleared by the first key.
fn ready(id: &str) -> Machine {
    let mut machine = boot(id);
    if machine.model.family == "voyager" {
        press(&mut machine, id, "ON");
    }
    if ["Error", "Pr Error", "MEMORY LOST"].contains(&machine.text().as_str()) {
        let clear = ["CLx", "⌫", "BSP"];
        let key = keys(id).find(|k| clear.contains(&k.label)).unwrap();
        press(&mut machine, id, key.label);
    }
    machine
}

include!("cases.rs");

#[test]
fn known_answers() {
    let mut wrong = Vec::new();
    for (ids, labels, want) in CASES {
        for id in ids.split(' ') {
            let got = press(&mut ready(id), id, labels);
            if got != *want {
                wrong.push(format!("{id}: {labels} = [{got}], want [{want}]"));
            }
        }
    }
    for row in MODELS.lines().skip(1) {
        let id = row.split(',').next().unwrap();
        assert!(
            CASES
                .iter()
                .any(|(ids, ..)| ids.split(' ').any(|i| i == id)),
            "{id} has no case"
        );
        assert_eq!(identify(&guest(id), Some(id)), Some(id));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn slide_switches_and_clocks_run_in_real_time() {
    let mut machine = boot("hp-21");
    press(&mut machine, "hp-21", "MODE 1 SIN");
    assert_eq!(machine.text(), "0.84");

    // The HP-55 stopwatch counts hundredths while the switch is at TIMER.
    let mut machine = boot("hp-55");
    press(&mut machine, "hp-55", "MODE R/S");
    let seconds = |text: String| {
        let digits: String = text.chars().filter(char::is_ascii_digit).collect();
        digits[digits.len() - 4..].parse::<f64>().unwrap() / 100.0
    };
    let start = seconds(machine.text());
    (0..100).for_each(|_| machine.run(0.1));
    let elapsed = seconds(machine.text()) - start;
    assert!((elapsed - 10.0).abs() < 0.2, "{elapsed}");

    // The diagnostic program in the Master Library module takes about 15 seconds.
    for id in ["ti-58", "ti-58c", "ti-59"] {
        let mut machine = boot(id);
        press(&mut machine, id, "2nd LRN 0 1 SBR =");
        assert_eq!(machine.text(), "C");
        (0..400).for_each(|_| machine.run(0.05));
        assert_eq!(machine.text(), "1.", "{id}");
    }

    let mut machine = ready("hp-41cx");
    press(&mut machine, "hp-41cx", "XEQ ALPHA √x STO CHS √x XEQ ALPHA");
    let second = |text: String| text[6..8].parse::<i32>().unwrap();
    let start = second(machine.text());
    (0..100).for_each(|_| machine.run(0.1));
    assert_eq!((second(machine.text()) - start).rem_euclid(60), 10);
}

/// Shirriff measured 108 seconds for the arccosine of 0.0005 on a real Sinclair Scientific,
/// and gives about 7.5 seconds for sin 1. http://files.righto.com/calculator/sinclair_scientific_simulator.html
#[test]
fn sinclair_takes_as_long_as_the_hardware() {
    let id = "sinclair-scientific";
    for (labels, result, seconds) in [
        ("0 0 0 0 5 ▼ −", "0.0000 00", 108.0),
        ("1 ▲ +", "8.4184-01", 7.5),
    ] {
        let mut machine = boot(id);
        let (first, last) = labels.rsplit_once(' ').unwrap();
        press(&mut machine, id, first);
        let code = keys(id).find(|k| k.label == last).unwrap().code;
        machine.key(code, true);
        machine.key(code, false);
        let took = (1..3000).find(|_| {
            machine.run(0.05);
            machine.text() == result
        });
        let took = f64::from(took.unwrap()) * 0.05;
        assert!((took / seconds - 1.0).abs() < 0.08, "{labels}: {took}");
    }
}

#[test]
fn frame_draws_only_lit_segments() {
    let mut machine = boot("hp-35");
    let lit = |m: &Machine| m.frame().chunks(4).filter(|p| p[0] > 128).count();
    let zero = lit(&machine);
    assert!(zero > 0);
    press(&mut machine, "hp-35", "8 8 8");
    assert!(lit(&machine) > 2 * zero);
    assert_eq!(
        machine.frame().len(),
        4 * machine.size()[0] * machine.size()[1]
    );
}
