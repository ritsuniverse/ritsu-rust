use super::player::height;

#[test]
fn the_playlist_ends_inside_the_window() {
    // Without the list, everything above its line.
    assert_eq!(height(None, 1000., 10.), 298.);
    assert_eq!(height(Some(5), 1000., 10.), 360. + 190. + 8.);
    // Ten rows at most, or what the window leaves.
    assert_eq!(height(Some(900), 2000., 10.), 360. + 340. + 8.);
    assert_eq!(height(Some(900), 600., 10.), 600.);
}
