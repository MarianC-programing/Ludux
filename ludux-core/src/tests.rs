use super::*;

fn setup() -> (Store, i64, i64) {
    let mut s = Store::memory().unwrap();
    let list = s.create_list("Prueba").unwrap();
    let id = s.create_reminder(list, "uno").unwrap();
    (s, list, id)
}

#[test]
fn create_edit_complete_delete_are_queued() {
    let (mut s, _, id) = setup();
    s.rename_reminder(id, "dos").unwrap();
    s.set_completed(id, true).unwrap();
    assert_eq!(s.smart(Smart::Completed).unwrap()[0].title, "dos");
    s.delete_reminder(id).unwrap();
    assert!(s.smart(Smart::Completed).unwrap().is_empty());
    let ops: Vec<String> = s.pending().unwrap().into_iter().map(|(_, op)| op).collect();
    assert_eq!(ops, ["create", "create", "update", "update", "delete"]);
}

#[test]
fn deleting_a_section_keeps_its_reminders() {
    let (mut s, list, id) = setup();
    let sec = s.create_section(list, "A").unwrap();
    s.move_to_section(id, Some(sec)).unwrap();
    s.delete_section(sec).unwrap();
    assert_eq!(s.smart(Smart::All).unwrap()[0].section_id, None);
}

#[test]
fn cannot_move_to_a_section_of_another_list() {
    let (mut s, _, id) = setup();
    let other = s.create_list("Otra").unwrap();
    let sec = s.create_section(other, "B").unwrap();
    let before = s.pending().unwrap().len();
    assert!(s.move_to_section(id, Some(sec)).is_err());
    assert_eq!(s.pending().unwrap().len(), before);
}

#[test]
fn today_includes_overdue_and_flagged_filters() {
    let (mut s, list, id) = setup();
    let later = s.create_reminder(list, "luego").unwrap();
    s.set_due_date(id, Some("2026-12-20")).unwrap();
    s.set_due_time(later, 2_000_000_000, "America/Panama")
        .unwrap();
    let today = s
        .smart(Smart::Today {
            date: "2026-12-25",
            end_utc: 1_798_261_200,
        })
        .unwrap();
    assert_eq!(today.iter().map(|r| r.id).collect::<Vec<_>>(), [id]);
    assert_eq!(s.smart(Smart::Scheduled).unwrap().len(), 2);
    s.set_flagged(later, true).unwrap();
    assert_eq!(s.smart(Smart::Flagged).unwrap()[0].id, later);
}

#[test]
fn survives_reopen_with_1000_reminders() {
    let path = std::env::temp_dir().join(format!("ludux-test-{}.db", std::process::id()));
    {
        let mut s = Store::open(&path).unwrap();
        let list = s.create_list("Carga").unwrap();
        for i in 0..1000 {
            s.create_reminder(list, &format!("r{i}")).unwrap();
        }
    }
    let s = Store::open(&path).unwrap();
    assert_eq!(s.smart(Smart::All).unwrap().len(), 1000);
    assert_eq!(s.pending().unwrap().len(), 1001);
    drop(s);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn import_keeps_view_and_refuses_with_pending_changes() {
    use view::{RemoteItem, Snapshot};
    let item = |id: &str, parent: Option<&str>| RemoteItem {
        id: id.into(),
        list: "L".into(),
        section: Some("S".into()),
        parent: parent.map(Into::into),
        title: id.into(),
        ..Default::default()
    };
    let snap = Snapshot {
        lists: vec![("L".into(), "Lista".into())],
        sections: vec![("S".into(), "L".into(), "A".into())],
        items: vec![item("hijo", Some("padre")), item("padre", None)],
        styles: vec![("L".into(), Some("#FF2D55".into()), Some("work4".into()))],
    };
    let mut s = Store::memory().unwrap();
    s.import(&snap).unwrap();
    let list = s.lists().unwrap()[0].id;
    s.set_board_view(list, true).unwrap();
    s.import(&snap).unwrap();
    assert!(s.lists().unwrap()[0].board);
    assert_eq!(s.lists().unwrap()[0].color.as_deref(), Some("#FF2D55"));
    assert_eq!(s.lists().unwrap()[0].emblem.as_deref(), Some("work4"));
    let items = s.items().unwrap();
    assert_eq!(items[0].parent_id, Some(items[1].id));
    s.create_list("local").unwrap();
    assert!(s.import(&snap).is_err());
}
