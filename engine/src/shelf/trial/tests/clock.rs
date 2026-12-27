#[test]
fn a_read_on_another_edition_survives_undo_even_after_a_clock_jump() {
    super::reads_on(&[(0, 0, 1)], 3, true, &[(1, 0, 1)], &[(0, 0, 1)]);
}

#[test]
fn reading_a_new_edition_after_a_script_reset_and_two_bookmarks_survives_undo() {
    super::reads_on(&[(0, 0, 1)], 1, true, &[(0, 3, 1), (0, 4, 1), (0, 4, 2)], &[(1, 0, 1)]);
}
