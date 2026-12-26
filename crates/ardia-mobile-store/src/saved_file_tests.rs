use super::*;

fn row(id: &str, from_s: i64, to_s: i64) -> DownloadRecord {
    DownloadRecord {
        id: id.to_owned(),
        source_url: String::new(),
        file_name: "report.pdf".to_owned(),
        mime_type: None,
        expected_bytes: None,
        received_bytes: 1,
        state: DownloadState::Finished,
        failure: None,
        started_ms: from_s * 1000,
        finished_ms: Some(to_s * 1000),
    }
}

fn made(seconds: &[i64]) -> Vec<i64> {
    seconds.iter().map(|s| s * 1000).collect()
}

#[test]
fn a_deleted_downloads_row_does_not_open_a_newer_file_with_its_name() {
    let (old, new) = (row("old", 100, 110), row("new", 500, 510));
    let listed = [new.clone(), old.clone()];
    let named = made(&[501]);
    assert_eq!(saved_file(&old, &listed, &named, &[]), SavedFile::Gone);
    let first = SavedFile::Named { index: 0 };
    assert_eq!(saved_file(&new, &listed, &named, &[]), first);
    let moved = made(&[900, 101]);
    let alike = SavedFile::Alike { index: 1 };
    assert_eq!(saved_file(&old, &listed, &named, &moved), alike);
}

#[test]
fn a_file_whose_time_changed_still_opens() {
    let first = SavedFile::Named { index: 0 };
    let (old, new) = (row("old", 100, 110), row("new", 500, 510));
    for listed in [vec![], vec![old.clone()], vec![new.clone(), old.clone()]] {
        assert_eq!(saved_file(&old, &listed, &made(&[9_000]), &[]), first);
    }
    let failed = DownloadRecord {
        state: DownloadState::Failed,
        ..new.clone()
    };
    let other_name = DownloadRecord {
        file_name: "other.pdf".to_owned(),
        ..new
    };
    let listed = [failed, other_name];
    assert_eq!(saved_file(&old, &listed, &made(&[501]), &[]), first);
}

fn lists() -> Vec<Vec<i64>> {
    let mut lists = vec![Vec::new()];
    for a in 0..6 {
        lists.push(made(&[a * 10]));
        lists.extend((0..6).map(|b| made(&[a * 10, b * 10])));
    }
    lists
}

#[test]
fn whatever_the_folder_holds_a_row_never_opens_what_only_another_row_saved() {
    let mut tried = 0;
    for (from, to) in [(5, 15), (5, 25), (25, 35)] {
        for others in [
            vec![],
            vec![(15, 25)],
            vec![(35, 45)],
            vec![(15, 25), (25, 45)],
        ] {
            let mine = row("mine", from, to);
            let others: Vec<_> = others
                .iter()
                .map(|(from, to)| row(&format!("{from}"), *from, *to))
                .collect();
            for named in lists() {
                for alike in lists() {
                    let case = format!("{from}..{to}, {others:?}, {named:?}, {alike:?}");
                    let only_anothers = |made: i64| {
                        !made_during(&mine, made) && others.iter().any(|o| made_during(o, made))
                    };
                    let fits = |files: &[i64]| {
                        files
                            .iter()
                            .filter(|made| made_during(&mine, **made))
                            .count()
                    };
                    match saved_file(&mine, &others, &named, &alike) {
                        SavedFile::Named { index } => {
                            let opened = named[index as usize];
                            assert!(!only_anothers(opened), "{case}");
                            if !made_during(&mine, opened) {
                                assert_eq!(fits(&named), 0, "{case}");
                                assert_ne!(fits(&alike), 1, "{case}");
                            }
                        }
                        SavedFile::Alike { index } => {
                            assert!(made_during(&mine, alike[index as usize]), "{case}");
                            assert_eq!((fits(&named), fits(&alike)), (0, 1), "{case}");
                        }
                        SavedFile::Gone => {
                            assert!(named.iter().all(|made| only_anothers(*made)), "{case}");
                            assert_ne!(fits(&alike), 1, "{case}");
                        }
                    }
                    tried += 1;
                }
            }
        }
    }
    assert_eq!(tried, 3 * 4 * 43 * 43);
}
