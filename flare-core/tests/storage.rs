//! The database and the lock codes.

mod common;

use std::sync::Arc;

use common::*;
use flare_core::config::Config;
use flare_core::crypto::codes;
use flare_core::error::CoreError;
use flare_core::node::Node;
use flare_core::storage::Database;

fn open(path: &str, key: &[u8]) -> Result<Node, CoreError> {
    Node::open(path, key, Config::default(), Arc::new(|| 1_798_761_600_000))
}

#[test]
fn a_wrong_key_or_a_damaged_file_is_an_error_and_the_file_stays() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("flare.db");
    let path = path.to_str().unwrap();
    let id = open(path, &[1; 32]).unwrap().my_id().to_string();
    let before = std::fs::read(path).unwrap();

    assert!(matches!(
        open(path, &[2; 32]),
        Err(CoreError::DatabaseLocked(_))
    ));
    assert!(matches!(
        open(path, &[1; 31]),
        Err(CoreError::DatabaseLocked(_))
    ));
    assert_eq!(std::fs::read(path).unwrap(), before);
    assert_eq!(open(path, &[1; 32]).unwrap().my_id(), id);

    std::fs::write(path, vec![7u8; 8192]).unwrap();
    assert!(matches!(
        open(path, &[1; 32]),
        Err(CoreError::DatabaseLocked(_))
    ));
    assert_eq!(std::fs::read(path).unwrap(), vec![7u8; 8192]);
}

#[test]
fn nothing_readable_is_on_the_disk() {
    let mut world = World::new(&["Ana-Maria", "Benjamin"]);
    world.pair(0, 1);
    world.send(0, 1, "the secret meeting point");
    world.meet(0, 1);
    let folder = std::path::Path::new(&world.phones[0].path)
        .parent()
        .unwrap()
        .to_path_buf();
    let mut files = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let data = std::fs::read(entry.unwrap().path()).unwrap();
        files += 1;
        for secret in [b"secret meeting".as_slice(), b"Benjamin", b"SQLite format"] {
            assert!(!contains(&data, secret));
        }
    }
    assert!(files >= 2);
}

#[test]
fn a_failed_change_leaves_nothing_behind() {
    let db = Database::open_in_memory(&[1; 32]).unwrap();
    let result: Result<(), CoreError> = db.atomic(|| {
        db.save_setting("a", b"1")?;
        Err(CoreError::Rejected("stop"))
    });
    assert!(result.is_err());
    assert_eq!(db.setting("a").unwrap(), None);
}

#[test]
fn one_time_keys_are_deleted_after_use() {
    let mut world = World::new(&["Ana", "Ben"]);
    let invite = world.node(1).my_invite().unwrap();
    world.node(0).add_contact(&invite, false).unwrap();
    let count = |world: &World| -> i64 {
        let phone = &world.phones[0];
        let connection = rusqlite::Connection::open(&phone.path).unwrap();
        let key: String = phone.key.iter().map(|b| format!("{b:02x}")).collect();
        connection
            .pragma_update(None, "key", format!("x'{key}'"))
            .unwrap();
        connection
            .query_row("SELECT COUNT(*) FROM one_time_keys", [], |row| row.get(0))
            .unwrap()
    };
    assert_eq!(count(&world), 1);
    world.meet(0, 1);
    assert_eq!(count(&world), 0);
}

#[test]
fn a_code_is_checked_with_a_slow_salted_hash() {
    let stored = codes::hash("482913").unwrap();
    assert!(stored.starts_with("$argon2id$"));
    assert!(!stored.contains("482913"));
    assert_ne!(stored, codes::hash("482913").unwrap(), "random salt");
    assert!(codes::verify("482913", &stored).unwrap());
    assert!(!codes::verify("482914", &stored).unwrap());
    assert!(codes::verify("482913", "damaged").is_err());
}
