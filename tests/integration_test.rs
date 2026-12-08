use sigmaos_ppp::*;

#[test]
fn crate_links_and_runs() {
    assert!(links().iter().all(|l| l.iface.starts_with("ppp")));
}
