//! What the engine wrote is first moved away, then deleted while the engine starts. Nothing may stay, wherever the program
//! stops.

use std::{fs, thread};

use super::{
    super::{erase_gone, set_aside},
    *,
};

#[test]
fn what_was_only_set_aside_is_gone_after_the_next_call_wherever_the_program_stopped() {
    let allowed = ["example.com".to_owned()];
    for is_kept in [false, true] {
        let allowed = if is_kept { &allowed[..] } else { &[] };
        let kept = || {
            if is_kept {
                everything()
            } else {
                Report::default()
            }
        };
        let engine = Engine::new();

        // The engine can start, and the program stops before anything is deleted. Twice in a row.
        for count in 1..=2 {
            let report = set_aside(&engine.dir, allowed, &[], "web").unwrap();
            assert_eq!(report, kept());
            assert_eq!(engine.dir.exists(), is_kept);
            assert_eq!(engine.leftovers().len(), count);
            if count == 1 {
                fill(&engine.dir);
            }
        }
        // It stops again in the middle of the deletion.
        let gone = sibling(&engine.dir, ".gone-0");
        assert!(files(&gone).len() > 2);
        fs::remove_file(&files(&gone)[0]).unwrap();

        // The next start erases it all.
        set_aside(&engine.dir, allowed, &[], "web").unwrap();
        erase_gone(&engine.dir).unwrap();
        engine.assert_clean();

        // So does the end of the program, alone.
        fill(&engine.dir);
        set_aside(&engine.dir, allowed, &[], "web").unwrap();
        assert!(!engine.leftovers().is_empty());
        assert_eq!(prune(&engine.dir, allowed, &[], "web").unwrap(), kept());
        engine.assert_clean();
        assert_eq!(engine.dir.exists(), is_kept);
    }
}

#[test]
fn two_deletions_at_the_same_time_leave_nothing() {
    let engine = Engine::new();
    set_aside(&engine.dir, &[], &[], "web").unwrap();
    let gone = sibling(&engine.dir, ".gone-0");
    for number in 0..500 {
        write(gone.join("Cache").join(number.to_string()), SECRET);
    }
    thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                erase_gone(&engine.dir).unwrap();
                assert_eq!(engine.leftovers(), [""; 0]);
            });
        }
    });
}
