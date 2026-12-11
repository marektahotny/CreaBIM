//! "Použiť nový DSS": a downloaded standard is saved into the DSS folder
//! beside the program and takes effect at once, without a restart.
//! Own test binary: it sets the process-wide DSS folder.

use creabim_core::dss;

#[test]
fn a_newer_standard_is_installed_and_used_at_once() {
    let folder = std::env::temp_dir().join(format!("creabim-dss-install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    assert!(dss::set_dir(Some(folder.clone())));
    let before = dss::edition().to_string();
    let props = (0..5000).filter(|i| dss::prop(*i).is_some()).count();

    let mut std: serde_json::Value =
        serde_json::from_str(include_str!("../src/dss/dss.json")).unwrap();
    std["stazeno"] = "2099-01-01".into();
    std["vlastnosti"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"n": "nová vlastnost", "t": "text"}));
    let text = std.to_string();

    assert!(dss::install("{}").is_err(), "a broken file is refused");
    let path = dss::install(&text).unwrap();
    assert_eq!(path, folder.join("dss.json"));
    assert_eq!(dss::edition(), "2099-01-01");
    assert_ne!(dss::edition(), before);
    assert!(dss::source().contains("z priečinka"), "{}", dss::source());
    assert_eq!(
        (0..5000).filter(|i| dss::prop(*i).is_some()).count(),
        props + 1
    );
    assert!(dss::prop_named("nová vlastnost").is_some());

    // A second update keeps the one before as a backup.
    std["stazeno"] = "2099-02-01".into();
    dss::install(&std.to_string()).unwrap();
    assert_eq!(dss::edition(), "2099-02-01");
    assert!(folder.join("dss-predosly.json").is_file());
    assert!(!folder.join("dss.json.novy").exists());
    let _ = std::fs::remove_dir_all(&folder);
}
