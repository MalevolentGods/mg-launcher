use provider::http::*;
#[test]
fn no_arbitrary_redirects() {
    for url in [
        "http://github.com/",
        "https://github.com.evil/",
        "https://token@github.com/",
        "https://github.com:3001/",
        "https://other.invalid",
    ] {
        assert!(!approved(&url.parse().unwrap(), "catalog.example.com"));
    }
    assert!(approved(
        &"https://release-assets.githubusercontent.com/path?ok=1"
            .parse()
            .unwrap(),
        "catalog.example.com"
    ));
}
