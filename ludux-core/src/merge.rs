//! Union de un campo a tres bandas: base comun, iPhone (remoto) y Ludux (local).

#[derive(Debug, PartialEq, Eq)]
pub enum Merge<T> {
    Value(T),
    /// Queda el remoto; el local se guarda en «Conflictos».
    Conflict {
        keep: T,
        discarded: T,
    },
}

pub fn field<T: PartialEq>(base: T, remote: T, local: T) -> Merge<T> {
    if local == remote || local == base {
        Merge::Value(remote)
    } else if remote == base {
        Merge::Value(local)
    } else {
        Merge::Conflict {
            keep: remote,
            discarded: local,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_side_changes() {
        assert_eq!(field("a", "a", "b"), Merge::Value("b"));
        assert_eq!(field("a", "c", "a"), Merge::Value("c"));
        assert_eq!(field("a", "b", "b"), Merge::Value("b"));
    }

    #[test]
    fn both_change_keeps_iphone_and_saves_ours() {
        assert_eq!(
            field("a", "iphone", "pc"),
            Merge::Conflict {
                keep: "iphone",
                discarded: "pc"
            }
        );
    }
}
