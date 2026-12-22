use ex_panel::{Key, KEYS};

pub const PACKS: &str = include_str!("packs.csv");

/// Pack-sourced CW panels: one row per key, `id,label,code,x,y,w,h`.
pub fn pack_keys(id: &str) -> Vec<Key> {
    PACKS
        .lines()
        .skip(1)
        .filter_map(|row| {
            let (model, fields) = row.split_once(',')?;
            if model != id {
                return None;
            }
            // Labels can contain commas. The five trailing fields are numeric.
            let mut f = fields.rsplitn(6, ',');
            let h: u16 = f.next()?.parse().ok()?;
            let w: u16 = f.next()?.parse().ok()?;
            let y: u16 = f.next()?.parse().ok()?;
            let x: u16 = f.next()?.parse().ok()?;
            let code: u16 = f.next()?.parse().ok()?;
            Some(Key {
                label: f.next()?,
                code,
                rect: [x as f32, y as f32, w as f32, h as f32],
            })
        })
        .collect()
}

pub const P1_MODELS: &[&str] = &["fx-82ex", "fx-85ex", "fx-350ex"];
pub const P2_MODEL: &str = "fx-570ex";
pub const P1_SHA256: [u8; 32] = [
    0x1e, 0x85, 0x1d, 0x5b, 0xf5, 0x05, 0x2a, 0x2e, 0xfe, 0x29, 0x64, 0x3b, 0xca, 0x8a, 0x50, 0xf5,
    0x5c, 0xe1, 0x2a, 0x56, 0xf5, 0x26, 0x85, 0xcf, 0x30, 0xd1, 0x9a, 0x88, 0xdc, 0xdd, 0xf0, 0xcc,
];

pub fn p1_keys() -> [Key; 50] {
    std::array::from_fn(|i| {
        let key = &KEYS[i];
        Key {
            label: match key.code {
                0x4002 => "x^3",
                0x4010 => "Abs",
                0x4020 => "log(a,b)",
                0x2010 => "log",
                _ => key.label,
            },
            rect: key.rect,
            code: key.code,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn p1_labels() {
        let keys = p1_keys();
        assert_eq!(KEYS.len(), keys.len());
        for (i, label) in [(9, "x^3"), (10, "Abs"), (11, "log(a,b)"), (16, "log")] {
            assert_eq!(keys[i].label, label);
        }
    }

    #[test]
    fn pack_rows_are_complete() {
        let ids: std::collections::BTreeSet<_> = PACKS
            .lines()
            .skip(1)
            .map(|row| row.split_once(',').unwrap().0)
            .collect();
        for id in ids {
            let keys = pack_keys(id);
            assert!(
                matches!(keys.len(), 48 | 50) || id == "fx-5800p" && keys.len() == 51,
                "{id}: {}",
                keys.len()
            );
            let codes: std::collections::BTreeSet<_> = keys.iter().map(|k| k.code).collect();
            assert_eq!(codes.len(), keys.len(), "{id}");
        }
    }
}
